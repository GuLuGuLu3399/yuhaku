// 这个模块实现了与漫画归档相关的 Tauri 命令，包括构建归档索引、读取页面二进制数据和清除缓存等功能
use crate::comic::android_import::import_from_content_uri;
use crate::comic::archive::{
    normalize_archive_path, resolve_archive_source_identity, scan_archive_index,
};
use crate::comic::image::processor::{dispatch_prepare_for_render, infer_mime_type};
use crate::comic::pdf::{read_pdf_page_binary, scan_pdf_index, PdfDocumentCacheState};
use crate::comic::types::{
    ArchiveCacheKey, ArchiveIndexCacheState, ArchiveIndexResponse, ArchiveSourceIdentity,
    BinaryPagePayload, CachedArchiveIndex, PageDescriptor, PageMeta, PdfCacheState,
    ZipHandleCacheState,
};
use crate::comic::utils::is_pdf_source;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};
use zip::ZipArchive;

fn ensure_cached_index(
    source: &ArchiveSourceIdentity,
    archive_cache_state: &ArchiveIndexCacheState,
    doc_cache: &PdfDocumentCacheState,
) -> Result<CachedArchiveIndex, String> {
    let cache_key = source.archive_cache_key();

    // Fast path: hold the lock briefly to check whether the index is already cached.
    if let Some(existing) = archive_cache_state
        .0
        .lock()
        .map_err(|_| "无法获取归档索引缓存锁".to_string())?
        .get(&cache_key)
        .cloned()
    {
        return Ok(existing);
    }

    let fresh = if is_pdf_source(&source.canonical_path) {
        scan_pdf_index(&source.canonical_path, doc_cache)?
    } else {
        scan_archive_index(&source.canonical_path)?
    };

    // Double-check under lock in case another thread filled the cache while scanning.
    let mut cache = archive_cache_state
        .0
        .lock()
        .map_err(|_| "无法获取归档索引缓存锁".to_string())?;
    if let Some(existing) = cache.get(&cache_key) {
        return Ok(existing.clone());
    }

    cache.put(cache_key, fresh.clone());
    Ok(fresh)
}

fn get_page_meta(
    source: &ArchiveSourceIdentity,
    page_index: usize,
    archive_cache_state: &ArchiveIndexCacheState,
    doc_cache: &PdfDocumentCacheState,
) -> Result<PageMeta, String> {
    let cached = ensure_cached_index(source, archive_cache_state, doc_cache)?;
    cached
        .pages
        .get(page_index)
        .cloned()
        .ok_or_else(|| format!("页码越界: {}", page_index))
}

/// 获取缓存的 ZIP 归档句柄；未命中时从磁盘打开并缓存。
fn get_cached_zip(
    zip_cache: &ZipHandleCacheState,
    key: &ArchiveCacheKey,
) -> Result<Arc<Mutex<ZipArchive<File>>>, String> {
    if let Some(handle) = zip_cache.0.get(key) {
        return Ok(handle.clone());
    }

    let file = File::open(&key.canonical_path).map_err(|e| format!("打开归档失败: {}", e))?;
    let archive = ZipArchive::new(file).map_err(|e| format!("读取归档失败: {}", e))?;
    let handle = Arc::new(Mutex::new(archive));
    zip_cache.0.insert(key.clone(), handle.clone());
    Ok(handle)
}

#[tauri::command]
pub fn build_archive_index(
    archive_path: String,
    archive_cache_state: State<'_, ArchiveIndexCacheState>,
    doc_cache: State<'_, PdfDocumentCacheState>,
) -> Result<ArchiveIndexResponse, String> {
    let source = resolve_archive_source_identity(&archive_path)?;
    let cached = ensure_cached_index(&source, archive_cache_state.inner(), doc_cache.inner())?;

    let pages = cached
        .pages
        .iter()
        .enumerate()
        .map(|(idx, page)| PageDescriptor {
            index: idx,
            file_name: page.display_name.clone(),
        })
        .collect::<Vec<_>>();

    Ok(ArchiveIndexResponse {
        archive_path: source.canonical_path.to_string_lossy().to_string(),
        page_count: pages.len(),
        pages,
        modified_unix_nanos: source.modified_unix_nanos,
        len: source.len,
    })
}

pub fn read_archive_page_binary_for_identity(
    source: &ArchiveSourceIdentity,
    page_index: usize,
    archive_cache_state: &ArchiveIndexCacheState,
    zip_cache: &ZipHandleCacheState,
    doc_cache: &PdfDocumentCacheState,
) -> Result<BinaryPagePayload, String> {
    if is_pdf_source(&source.canonical_path) {
        return read_pdf_page_binary(&source.canonical_path, page_index, doc_cache);
    }

    let page_meta = get_page_meta(source, page_index, archive_cache_state, doc_cache)?;
    let cache_key = source.archive_cache_key();
    let handle = get_cached_zip(zip_cache, &cache_key)?;

    let mut archive = handle.lock().map_err(|_| "ZIP 归档锁已损坏".to_string())?;
    let mut page_entry = archive
        .by_name(&page_meta.archive_entry_name)
        .map_err(|e| format!("读取页面失败: {}", e))?;

    let mut bytes = Vec::new();
    page_entry
        .read_to_end(&mut bytes)
        .map_err(|e| format!("解压页面失败: {}", e))?;

    // page_entry 借用了 archive，必须在 drop 后才能释放 archive
    drop(page_entry);
    drop(archive);

    let bytes = dispatch_prepare_for_render(&page_meta.display_name, bytes);
    let mime_type = infer_mime_type(&page_meta.display_name);

    Ok(BinaryPagePayload { mime_type, bytes })
}

pub fn read_archive_page_binary(
    archive_path: &str,
    page_index: usize,
    archive_cache_state: &ArchiveIndexCacheState,
    zip_cache: &ZipHandleCacheState,
    doc_cache: &PdfDocumentCacheState,
) -> Result<BinaryPagePayload, String> {
    let source = resolve_archive_source_identity(archive_path)?;
    read_archive_page_binary_for_identity(
        &source,
        page_index,
        archive_cache_state,
        zip_cache,
        doc_cache,
    )
}

#[tauri::command]
pub fn probe_archive_page(
    archive_path: String,
    page_index: usize,
    archive_cache_state: State<'_, ArchiveIndexCacheState>,
    zip_cache: State<'_, ZipHandleCacheState>,
    doc_cache: State<'_, PdfDocumentCacheState>,
) -> Result<String, String> {
    let payload = read_archive_page_binary(
        &archive_path,
        page_index,
        archive_cache_state.inner(),
        zip_cache.inner(),
        doc_cache.inner(),
    )?;
    Ok(format!(
        "ok: mime={} bytes={}",
        payload.mime_type,
        payload.bytes.len()
    ))
}

fn clear_matching_archive_index_entries(
    archive_cache_state: &ArchiveIndexCacheState,
    path: &Path,
) -> Result<(), String> {
    let mut cache = archive_cache_state
        .0
        .lock()
        .map_err(|_| "无法获取归档索引缓存锁".to_string())?;
    let keys_to_remove = cache
        .iter()
        .filter(|(key, _)| key.canonical_path == path)
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();

    for key in keys_to_remove {
        cache.pop(&key);
    }

    Ok(())
}

fn clear_matching_pdf_entries(pdf_cache_state: &PdfCacheState, path: &Path) -> Result<(), String> {
    let mut cache = pdf_cache_state
        .0
        .lock()
        .map_err(|_| "无法获取 PDF 页面缓存锁".to_string())?;
    let keys_to_remove = cache
        .iter()
        .filter(|(key, _)| key.canonical_path == path)
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();

    for key in keys_to_remove {
        cache.pop(&key);
    }

    Ok(())
}

#[tauri::command]
pub fn clear_archive_cache(
    archive_path: Option<String>,
    archive_cache_state: State<'_, ArchiveIndexCacheState>,
    pdf_cache_state: State<'_, PdfCacheState>,
    zip_cache: State<'_, ZipHandleCacheState>,
    doc_cache: State<'_, PdfDocumentCacheState>,
) -> Result<(), String> {
    if let Some(archive_path) = archive_path {
        let normalized_path = normalize_archive_path(&archive_path)?;
        clear_matching_archive_index_entries(archive_cache_state.inner(), &normalized_path)?;
        clear_matching_pdf_entries(pdf_cache_state.inner(), &normalized_path)?;

        // 清除对应路径的 ZIP 句柄缓存
        zip_cache
            .0
            .retain(|key, _| key.canonical_path != normalized_path);

        // 清除对应路径的 PDF 文档句柄缓存
        let path_str = normalized_path.to_string_lossy().to_string();
        doc_cache.0.remove(&path_str);

        return Ok(());
    }

    let mut archive_cache = archive_cache_state
        .0
        .lock()
        .map_err(|_| "无法获取归档索引缓存锁".to_string())?;
    archive_cache.clear();

    let mut pdf_cache = pdf_cache_state
        .0
        .lock()
        .map_err(|_| "无法获取 PDF 页面缓存锁".to_string())?;
    pdf_cache.clear();

    zip_cache.0.clear();

    // 清除所有 PDF 文档句柄缓存
    doc_cache.0.clear();

    Ok(())
}

/// 将 content:// URI（Android）或本地文件路径（桌面端）导入为应用可访问的本地路径。
///
/// Android: 通过 JNI 调用 ContentResolver 流式拷贝到 app_cache_dir/imports/，
/// 内存开销恒定约 8 KB，无论源文件多大都不会 OOM。
///
/// 桌面端: 直接校验并返回路径。
#[tauri::command]
pub fn import_archive_from_uri(app: tauri::AppHandle, uri: String) -> Result<String, String> {
    if !uri.starts_with("content://") {
        // 非 content:// 路径直接返回（桌面端绝对路径等）
        return Ok(uri);
    }

    let app_cache = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("获取应用缓存目录失败: {}", e))?;

    import_from_content_uri(&app_cache, &uri)
}
