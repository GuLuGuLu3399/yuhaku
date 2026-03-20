mod comic;

use crate::comic::archive::resolve_archive_source_identity;
use crate::comic::commands::{
    build_archive_index, clear_archive_cache, import_archive_from_uri, probe_archive_page,
    read_archive_page_binary_for_identity,
};
use crate::comic::history::{
    get_reading_progress, init_history_state, save_reading_progress, HistoryState,
};
use crate::comic::pdf::PdfDocumentCacheState;
use crate::comic::types::{ArchiveIndexCacheState, PdfCacheState, ZipHandleCacheState};
use crate::comic::utils::is_pdf_source;
use dashmap::DashMap;
use lru::LruCache;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use tauri::http::{Request, Response, StatusCode};
use tauri::Manager;

#[cfg(target_os = "android")]
const ARCHIVE_INDEX_CACHE_CAPACITY: usize = 20;
#[cfg(not(target_os = "android"))]
const ARCHIVE_INDEX_CACHE_CAPACITY: usize = 50;

#[cfg(target_os = "android")]
const PDF_CACHE_CAPACITY: usize = 3;
#[cfg(not(target_os = "android"))]
const PDF_CACHE_CAPACITY: usize = 20;

#[cfg(target_os = "android")]
const MAX_PROTOCOL_BODY_BYTES: usize = 16 * 1024 * 1024;
#[cfg(not(target_os = "android"))]
const MAX_PROTOCOL_BODY_BYTES: usize = 64 * 1024 * 1024;

fn text_response(status: StatusCode, message: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .header("Access-Control-Allow-Origin", "*")
        .body(message.as_bytes().to_vec())
        .expect("构建文本响应失败")
}

fn classify_protocol_error_status(err: &str) -> StatusCode {
    let lower = err.to_ascii_lowercase();

    if err.contains("缺少")
        || err.contains("无效")
        || err.contains("仅支持")
        || err.contains("当前不支持")
        || err.contains("归档路径解析失败")
        || err.contains("file URI 无法转换为本地路径")
    {
        return StatusCode::BAD_REQUEST;
    }

    if err.contains("页码越界")
        || err.contains("未找到")
        || err.contains("找不到")
        || lower.contains("not found")
        || lower.contains("no such file")
    {
        return StatusCode::NOT_FOUND;
    }

    StatusCode::INTERNAL_SERVER_ERROR
}

fn protocol_error_response(err: &str) -> Response<Vec<u8>> {
    text_response(classify_protocol_error_status(err), err)
}

fn oversized_payload_response(actual_len: usize) -> Response<Vec<u8>> {
    let message = format!(
        "响应体过大: {} bytes，超过上限 {} bytes",
        actual_len, MAX_PROTOCOL_BODY_BYTES
    );
    text_response(StatusCode::PAYLOAD_TOO_LARGE, &message)
}

fn page_image_response(mime_type: &str, etag: &str, bytes: &[u8]) -> Response<Vec<u8>> {
    if bytes.len() > MAX_PROTOCOL_BODY_BYTES {
        log::warn!(
            "[protocol] blocked oversized response: mime={} bytes={} limit={}",
            mime_type,
            bytes.len(),
            MAX_PROTOCOL_BODY_BYTES
        );
        return oversized_payload_response(bytes.len());
    }

    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", mime_type)
        .header("Access-Control-Allow-Origin", "*")
        .header("Cache-Control", "public, max-age=86400")
        .header("ETag", etag)
        .body(bytes.to_vec())
        .expect("构建图片响应失败")
}

fn handle_yuhaku_protocol(
    app_handle: tauri::AppHandle,
    request: Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    log::debug!("[protocol] {} {}", request.method(), request.uri());

    if request.uri().path() != "/read" {
        return text_response(StatusCode::NOT_FOUND, "未知协议路径");
    }

    let query = request.uri().query().unwrap_or_default();
    let params: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();

    let archive_path = match params.get("path") {
        Some(path) if !path.is_empty() => path,
        _ => return text_response(StatusCode::BAD_REQUEST, "缺少 path 参数"),
    };

    let page_index = match params
        .get("page")
        .and_then(|value| value.parse::<usize>().ok())
    {
        Some(page) => page,
        None => return text_response(StatusCode::BAD_REQUEST, "page 参数无效"),
    };

    let archive_cache_state = app_handle.state::<ArchiveIndexCacheState>();
    let zip_cache = app_handle.state::<ZipHandleCacheState>();
    let doc_cache = app_handle.state::<PdfDocumentCacheState>();
    let source = match resolve_archive_source_identity(archive_path) {
        Ok(value) => value,
        Err(err) => return protocol_error_response(&err),
    };
    let etag = source.etag_for_page(page_index);

    let client_etag = request
        .headers()
        .get("If-None-Match")
        .and_then(|value| value.to_str().ok());

    if let Some(current) = client_etag {
        if current == etag {
            return Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .header("Access-Control-Allow-Origin", "*")
                .header("ETag", etag)
                .body(Vec::new())
                .expect("构建 304 响应失败");
        }
    }

    // PDF 走后端 LRU，避免重复光栅化
    if is_pdf_source(&source.canonical_path) {
        let pdf_cache_state = app_handle.state::<PdfCacheState>();
        let cache_key = source.pdf_page_cache_key(page_index);

        let cached: Option<Arc<[u8]>> = {
            let cache = match pdf_cache_state.0.lock() {
                Ok(guard) => guard,
                Err(_) => {
                    return text_response(StatusCode::INTERNAL_SERVER_ERROR, "PDF 缓存锁已损坏")
                }
            };
            cache.peek(&cache_key).cloned()
        };
        if let Some(ref cached) = cached {
            return page_image_response("image/jpeg", &etag, cached);
        }

        return match read_archive_page_binary_for_identity(
            &source,
            page_index,
            archive_cache_state.inner(),
            zip_cache.inner(),
            doc_cache.inner(),
        ) {
            Ok(page) => {
                let arc_bytes: Arc<[u8]> = page.bytes.into();
                {
                    let mut cache = match pdf_cache_state.0.lock() {
                        Ok(guard) => guard,
                        Err(_) => {
                            return text_response(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                "PDF 缓存锁已损坏",
                            )
                        }
                    };
                    cache.put(cache_key.clone(), arc_bytes.clone());
                }

                page_image_response("image/jpeg", &etag, &arc_bytes)
            }
            Err(err) => protocol_error_response(&err),
        };
    }

    match read_archive_page_binary_for_identity(
        &source,
        page_index,
        archive_cache_state.inner(),
        zip_cache.inner(),
        doc_cache.inner(),
    ) {
        Ok(page) => page_image_response(&page.mime_type, &etag, &page.bytes),
        Err(err) => protocol_error_response(&err),
    }
}

// 这个文件是 Tauri 应用的入口点，负责设置和运行应用
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // 初始化历史状态（启动时从磁盘加载）
            let history_state = init_history_state(&app.handle());
            app.manage(history_state.clone());

            // 🌟 启动后台守护线程：每 10 秒检查一次脏数据并静默刷盘
            let bg_state = history_state.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(10));
                if let Err(e) = bg_state.flush_to_disk() {
                    log::error!("[History] 后台刷盘失败: {}", e);
                }
            });

            Ok(())
        })
        // 🌟 终极防线：应用关闭前，强制最后一次刷盘！
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let state: tauri::State<Arc<HistoryState>> = window.state();
                if let Err(e) = state.flush_to_disk() {
                    log::error!("[History] 关闭前刷盘失败: {}", e);
                }
            }
        })
        .manage(ArchiveIndexCacheState(Mutex::new(LruCache::new(
            NonZeroUsize::new(ARCHIVE_INDEX_CACHE_CAPACITY).expect("缓存容量必须大于 0"),
        ))))
        .manage(PdfCacheState(Mutex::new(LruCache::new(
            NonZeroUsize::new(PDF_CACHE_CAPACITY).expect("缓存容量必须大于 0"),
        ))))
        .manage(PdfDocumentCacheState(DashMap::new()))
        .manage(ZipHandleCacheState(DashMap::new()))
        .register_uri_scheme_protocol("yuhaku", |context, request| {
            handle_yuhaku_protocol(context.app_handle().clone(), request)
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            build_archive_index,
            probe_archive_page,
            import_archive_from_uri,
            clear_archive_cache,
            save_reading_progress,
            get_reading_progress
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
