use serde::Serialize;

// 这个模块定义了漫画归档索引、页面元信息和命令响应等相关的数据结构

// CachedArchiveIndex 包含了扫描归档后得到的页面列表，供后续命令使用
#[derive(Clone)]
pub struct CachedArchiveIndex {
    pub pages: Vec<PageMeta>,
}

// PageMeta 包含了归档内页面的原始路径和用于显示的名称
#[derive(Clone)]
pub struct PageMeta {
    pub archive_entry_name: String,
    pub display_name: String,
}

// ArchiveIndexResponse 是 build_archive_index 命令的响应结构，包含了归档路径、页面数量和页面列表
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveIndexResponse {
    pub archive_path: String,
    pub page_count: usize,
    pub pages: Vec<PageDescriptor>,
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
