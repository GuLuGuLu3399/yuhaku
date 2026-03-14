mod comic;

use crate::comic::archive::normalize_archive_path;
use crate::comic::commands::{
    build_archive_index, clear_archive_cache, probe_archive_page, read_archive_page_binary,
};
use std::collections::HashMap;
use std::fs;
use std::time::UNIX_EPOCH;
use tauri::http::{Request, Response, StatusCode};
use tauri::Manager;

#[tauri::command]
fn allocate_import_path(app: tauri::AppHandle, file_name: String) -> Result<String, String> {
    let app_cache = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("获取应用缓存目录失败: {}", e))?;

    let import_dir = app_cache.join("imports");
    fs::create_dir_all(&import_dir).map_err(|e| format!("创建导入目录失败: {}", e))?;

    Ok(import_dir.join(file_name).to_string_lossy().to_string())
}

fn build_etag(archive_path: &str, page_index: usize) -> Result<String, String> {
    let normalized_path = normalize_archive_path(archive_path)?;
    let metadata =
        fs::metadata(&normalized_path).map_err(|e| format!("无法读取文件信息: {}", e))?;
    let modified_secs = metadata
        .modified()
        .ok()
        .and_then(|ts| ts.duration_since(UNIX_EPOCH).ok())
        .map(|dur| dur.as_secs())
        .unwrap_or(0);

    Ok(format!(
        "\"yuhaku-{}-{}-{}\"",
        normalized_path.to_string_lossy(),
        modified_secs,
        page_index
    ))
}

fn text_response(status: StatusCode, message: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .header("Access-Control-Allow-Origin", "*")
        .body(message.as_bytes().to_vec())
        .expect("构建文本响应失败")
}

fn handle_yuhaku_protocol(request: Request<Vec<u8>>) -> Response<Vec<u8>> {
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

    let etag = match build_etag(archive_path, page_index) {
        Ok(value) => value,
        Err(err) => return text_response(StatusCode::BAD_REQUEST, &err),
    };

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

    match read_archive_page_binary(archive_path, page_index) {
        Ok(page) => Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", page.mime_type)
            .header("Access-Control-Allow-Origin", "*")
            .header("Cache-Control", "public, max-age=86400")
            .header("ETag", etag)
            .body(page.bytes)
            .expect("构建图片响应失败"),
        Err(err) => text_response(StatusCode::BAD_REQUEST, &err),
    }
}

// 这个文件是 Tauri 应用的入口点，负责设置和运行应用
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .register_uri_scheme_protocol("yuhaku", |_ctx, request| handle_yuhaku_protocol(request))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            build_archive_index,
            probe_archive_page,
            allocate_import_path,
            clear_archive_cache
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
