// 这个模块实现了与漫画归档相关的功能，包括扫描归档索引和规范化归档路径等
use crate::comic::image::format::is_supported_image_file;
use crate::comic::types::{ArchiveSourceIdentity, CachedArchiveIndex, PageMeta};
use crate::comic::utils::natural_path_cmp;
use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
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
        .map(|e| e.to_ascii_lowercase());

    let ext_ok = matches!(ext.as_deref(), Some("zip" | "cbz" | "pdf"));
    if !ext_ok && !looks_like_supported_archive(&path) {
        return Err("仅支持 .zip / .cbz / .pdf 文件".to_string());
    }

    match path.canonicalize() {
        Ok(canonical) => Ok(canonical),
        Err(_) => Ok(path),
    }
}

pub fn resolve_archive_source_identity(raw: &str) -> Result<ArchiveSourceIdentity, String> {
    let normalized_path = normalize_archive_path(raw)?;
    resolve_archive_source_identity_from_path(&normalized_path)
}

pub fn resolve_archive_source_identity_from_path(
    path: &Path,
) -> Result<ArchiveSourceIdentity, String> {
    let canonical_path = match path.canonicalize() {
        Ok(canonical) => canonical,
        Err(_) => path.to_path_buf(),
    };

    let metadata = fs::metadata(&canonical_path).map_err(|e| format!("无法读取文件信息: {}", e))?;
    let modified_unix_nanos = metadata
        .modified()
        .ok()
        .and_then(|ts| ts.duration_since(UNIX_EPOCH).ok())
        .map(|dur| dur.as_nanos())
        .unwrap_or(0);

    Ok(ArchiveSourceIdentity {
        canonical_path,
        modified_unix_nanos,
        len: metadata.len(),
    })
}

fn looks_like_supported_archive(path: &Path) -> bool {
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };

    let mut header = [0u8; 8];
    let read_bytes = match file.read(&mut header) {
        Ok(n) => n,
        Err(_) => return false,
    };

    if read_bytes >= 5
        && header[0] == 0x25
        && header[1] == 0x50
        && header[2] == 0x44
        && header[3] == 0x46
        && header[4] == 0x2D
    {
        return true;
    }

    if read_bytes >= 4 && header[0] == 0x50 && header[1] == 0x4B {
        let a = header[2];
        let b = header[3];
        return (a == 0x03 && b == 0x04) || (a == 0x05 && b == 0x06) || (a == 0x07 && b == 0x08);
    }

    false
}
