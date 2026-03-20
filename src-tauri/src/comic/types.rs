use dashmap::DashMap;
use lru::LruCache;
use serde::Serialize;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use zip::ZipArchive;

// 这个模块定义了漫画归档索引、页面元信息和命令响应等相关的数据结构

// CachedArchiveIndex 包含了扫描归档后得到的页面列表，供后续命令使用
#[derive(Clone)]
pub struct CachedArchiveIndex {
    pub pages: Vec<PageMeta>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArchiveCacheKey {
    pub canonical_path: PathBuf,
    pub modified_unix_nanos: u128,
    pub len: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PdfPageCacheKey {
    pub canonical_path: PathBuf,
    pub modified_unix_nanos: u128,
    pub len: u64,
    pub page_index: usize,
}

#[derive(Clone, Debug)]
pub struct ArchiveSourceIdentity {
    pub canonical_path: PathBuf,
    pub modified_unix_nanos: u128,
    pub len: u64,
}

impl ArchiveSourceIdentity {
    pub fn archive_cache_key(&self) -> ArchiveCacheKey {
        ArchiveCacheKey {
            canonical_path: self.canonical_path.clone(),
            modified_unix_nanos: self.modified_unix_nanos,
            len: self.len,
        }
    }

    pub fn pdf_page_cache_key(&self, page_index: usize) -> PdfPageCacheKey {
        PdfPageCacheKey {
            canonical_path: self.canonical_path.clone(),
            modified_unix_nanos: self.modified_unix_nanos,
            len: self.len,
            page_index,
        }
    }

    pub fn etag_for_page(&self, page_index: usize) -> String {
        format!(
            "\"yuhaku-{}-{}-{}-page_{}\"",
            self.canonical_path.to_string_lossy(),
            self.modified_unix_nanos,
            self.len,
            page_index
        )
    }

    #[allow(dead_code)]
    pub fn matches_path(&self, path: &Path) -> bool {
        self.canonical_path == path
    }
}

pub struct ArchiveIndexCacheState(pub Mutex<LruCache<ArchiveCacheKey, CachedArchiveIndex>>);

pub struct PdfCacheState(pub Mutex<LruCache<PdfPageCacheKey, Arc<[u8]>>>);

/// ZIP 归档句柄缓存——DashMap 分段锁，并发读完全无锁，写入仅锁定对应分片。
/// 注意：PdfDocument 因生命周期绑定无法缓存，PDF 性能优化依赖光栅化结果缓存 (PdfCacheState)。
pub struct ZipHandleCacheState(pub DashMap<ArchiveCacheKey, Arc<Mutex<ZipArchive<File>>>>);

// PageMeta 包含了归档内页面的原始路径和用于显示的名称
#[derive(Clone)]
pub struct PageMeta {
    pub archive_entry_name: String,
    pub display_name: String,
}

// ArchiveIndexResponse 是 build_archive_index 命令的响应结构，包含了归档路径、页面数量、页面列表及版本指纹
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveIndexResponse {
    pub archive_path: String,
    pub page_count: usize,
    pub pages: Vec<PageDescriptor>,
    pub modified_unix_nanos: u128,
    pub len: u64,
}

// BinaryPagePayload 是 read_archive_page_binary 命令的响应结构，包含了页面的 MIME 类型和二进制数据
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageDescriptor {
    pub index: usize,
    pub file_name: String,
}

// BinaryPagePayload 包含了页面的 MIME 类型和二进制数据
pub struct BinaryPagePayload {
    pub mime_type: String,
    pub bytes: Vec<u8>,
}
