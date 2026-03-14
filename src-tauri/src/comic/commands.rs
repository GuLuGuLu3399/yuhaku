// 这个模块实现了与漫画归档相关的 Tauri 命令，包括构建归档索引、读取页面二进制数据和清除缓存等功能
use crate::comic::archive::{normalize_archive_path, scan_archive_index};
use crate::comic::image::processor::{dispatch_prepare_for_render, infer_mime_type};
use crate::comic::pdf::{read_pdf_page_binary, scan_pdf_index};
use crate::comic::types::{
    ArchiveIndexResponse, BinaryPagePayload, CachedArchiveIndex, PageDescriptor, PageMeta,
};
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zip::ZipArchive;

static ARCHIVE_INDEX_CACHE: Lazy<Mutex<HashMap<PathBuf, CachedArchiveIndex>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

fn ensure_cached_index(path: &Path) -> Result<CachedArchiveIndex, String> {
    let mut cache = ARCHIVE_INDEX_CACHE
        .lock()
        .map_err(|_| "无法获取归档索引缓存锁".to_string())?;

    if let Some(existing) = cache.get(path) {
        return Ok(existing.clone());
    }

    let fresh = if is_pdf_source(path) {
        scan_pdf_index(path)?
    } else {
        scan_archive_index(path)?
    };
    cache.insert(path.to_path_buf(), fresh.clone());
    Ok(fresh)
}

fn is_pdf_source(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

fn get_page_meta(path: &Path, page_index: usize) -> Result<PageMeta, String> {
    let cached = ensure_cached_index(path)?;
    cached
        .pages
        .get(page_index)
        .cloned()
        .ok_or_else(|| format!("页码越界: {}", page_index))
}

#[tauri::command]
pub fn build_archive_index(archive_path: String) -> Result<ArchiveIndexResponse, String> {
    let normalized_path = normalize_archive_path(&archive_path)?;
    let cached = ensure_cached_index(&normalized_path)?;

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
        archive_path: normalized_path.to_string_lossy().to_string(),
        page_count: pages.len(),
        pages,
    })
}

pub fn read_archive_page_binary(
    archive_path: &str,
    page_index: usize,
) -> Result<BinaryPagePayload, String> {
    let normalized_path = normalize_archive_path(archive_path)?;

    if is_pdf_source(&normalized_path) {
        return read_pdf_page_binary(&normalized_path, page_index);
    }

    let page_meta = get_page_meta(&normalized_path, page_index)?;
    let file = File::open(&normalized_path).map_err(|e| format!("打开归档失败: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("读取归档失败: {}", e))?;
    let mut page_entry = archive
        .by_name(&page_meta.archive_entry_name)
        .map_err(|e| format!("读取页面失败: {}", e))?;

    let mut bytes = Vec::new();
    page_entry
        .read_to_end(&mut bytes)
        .map_err(|e| format!("解压页面失败: {}", e))?;

    let bytes = dispatch_prepare_for_render(&page_meta.display_name, bytes);
    let mime_type = infer_mime_type(&page_meta.display_name);

    Ok(BinaryPagePayload { mime_type, bytes })
}

#[tauri::command]
pub fn probe_archive_page(archive_path: String, page_index: usize) -> Result<String, String> {
    let payload = read_archive_page_binary(&archive_path, page_index)?;
    Ok(format!(
        "ok: mime={} bytes={}",
        payload.mime_type,
        payload.bytes.len()
    ))
}

#[tauri::command]
pub fn clear_archive_cache() -> Result<(), String> {
    let mut cache = ARCHIVE_INDEX_CACHE
        .lock()
        .map_err(|_| "无法获取归档索引缓存锁".to_string())?;
    cache.clear();
    Ok(())
}
