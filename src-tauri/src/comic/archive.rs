// 这个模块实现了与漫画归档相关的功能，包括扫描归档索引和规范化归档路径等
use crate::comic::image::format::is_supported_image_file;
use crate::comic::types::{CachedArchiveIndex, PageMeta};
use crate::comic::utils::natural_path_cmp;
use std::fs::File;
use std::path::{Path, PathBuf};
use url::Url;
use zip::ZipArchive;

// 扫描归档索引，返回包含页面列表的 CachedArchiveIndex
pub fn scan_archive_index(path: &Path) -> Result<CachedArchiveIndex, String> {
    let file = File::open(path).map_err(|e| format!("打开归档失败: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("读取归档失败: {}", e))?;

    let mut pages = Vec::new();

    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("读取归档目录失败: {}", e))?;
        if entry.is_dir() {
            continue;
        }

        let raw_name = entry.name().to_string();
        if !is_supported_image_file(&raw_name) {
            continue;
        }

        let display_name = Path::new(&raw_name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&raw_name)
            .to_string();

        pages.push(PageMeta {
            archive_entry_name: raw_name,
            display_name,
        });
    }

    if pages.is_empty() {
        return Err("归档中未找到可读取的图片页面".to_string());
    }

    pages.sort_by(|a, b| natural_path_cmp(&a.archive_entry_name, &b.archive_entry_name));

    Ok(CachedArchiveIndex { pages })
}

pub fn normalize_archive_path(raw: &str) -> Result<PathBuf, String> {
    let path = if raw.starts_with("file://") {
        let uri = Url::parse(raw).map_err(|e| format!("归档路径解析失败: {}", e))?;
        uri.to_file_path()
            .map_err(|_| "file URI 无法转换为本地路径".to_string())?
    } else if raw.starts_with("content://") {
        return Err("当前不支持 content:// URI，请先将文件复制到应用可访问的本地路径".to_string());
    } else {
        PathBuf::from(raw)
    };

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| "归档文件缺少扩展名".to_string())?;

    if ext != "zip" && ext != "cbz" && ext != "pdf" {
        return Err("仅支持 .zip / .cbz / .pdf 文件".to_string());
    }

    match path.canonicalize() {
        Ok(canonical) => Ok(canonical),
        Err(_) => Ok(path),
    }
}
