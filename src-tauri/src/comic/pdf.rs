use crate::comic::types::{BinaryPagePayload, CachedArchiveIndex, PageMeta};
use dashmap::DashMap;
use image::codecs::jpeg::JpegEncoder;
use image::ColorType;
use once_cell::sync::OnceCell;
use pdfium_render::prelude::{PdfDocument, PdfRenderConfig, Pdfium};
use std::path::Path;
#[cfg(not(target_os = "android"))]
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

#[cfg(target_os = "android")]
const PDF_RENDER_TARGET_WIDTH: i32 = 1200;
#[cfg(not(target_os = "android"))]
const PDF_RENDER_TARGET_WIDTH: i32 = 1920;

#[cfg(target_os = "android")]
const PDF_JPEG_QUALITY: u8 = 82;
#[cfg(not(target_os = "android"))]
const PDF_JPEG_QUALITY: u8 = 90;

#[cfg(not(target_os = "android"))]
fn platform_pdfium_subdir() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "win-x64"
    } else if cfg!(all(target_os = "windows", target_arch = "x86")) {
        "win-x86"
    } else if cfg!(all(target_os = "android", target_arch = "aarch64")) {
        "android-arm64"
    } else if cfg!(all(target_os = "android", target_arch = "x86_64")) {
        "android-x64"
    } else {
        ""
    }
}

fn platform_pdfium_filename() -> String {
    Pdfium::pdfium_platform_library_name()
        .to_string_lossy()
        .into_owned()
}

#[cfg(not(target_os = "android"))]
fn resolve_pdfium_library_path() -> Result<PathBuf, String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let library_name = platform_pdfium_filename();

    let platform_dir = platform_pdfium_subdir();
    if !platform_dir.is_empty() {
        candidates.push(PathBuf::from(format!(
            "libs/pdfium/{}/{}",
            platform_dir, library_name
        )));
        candidates.push(PathBuf::from(format!(
            "src-tauri/libs/pdfium/{}/{}",
            platform_dir, library_name
        )));
    }

    candidates.push(PathBuf::from(format!("libs/pdfium/{}", library_name)));
    candidates.push(PathBuf::from(format!(
        "src-tauri/libs/pdfium/{}",
        library_name
    )));

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join(&library_name));
            candidates.push(exe_dir.join(format!("libs/pdfium/{}", library_name)));
            if !platform_dir.is_empty() {
                candidates
                    .push(exe_dir.join(format!("libs/pdfium/{}/{}", platform_dir, library_name)));
            }
            candidates.push(exe_dir.join(format!("../libs/pdfium/{}", library_name)));
            if !platform_dir.is_empty() {
                candidates.push(
                    exe_dir.join(format!("../libs/pdfium/{}/{}", platform_dir, library_name)),
                );
            }
            candidates.push(exe_dir.join(format!("../../libs/pdfium/{}", library_name)));
            if !platform_dir.is_empty() {
                candidates.push(exe_dir.join(format!(
                    "../../libs/pdfium/{}/{}",
                    platform_dir, library_name
                )));
            }
        }
    }

    let mut attempts = Vec::new();
    for candidate in candidates {
        let resolved = candidate
            .canonicalize()
            .unwrap_or_else(|_| candidate.to_path_buf());

        if !resolved.exists() {
            attempts.push(format!("未找到: {}", resolved.display()));
            continue;
        }

        return Ok(resolved);
    }

    Err(format!(
        "未找到可用 PDF 动态库路径。已尝试路径: {}",
        attempts.join(" | ")
    ))
}

// ---------------------------------------------------------------------------
// Newtype 包装器——绕过孤儿规则，为 Pdfium / PdfDocument 实现 Send+Sync。
//
// Safety:
//   • pdfium-render 的 `thread_safe` feature 通过内部锁保证所有 FPDF 调用的线程安全。
//   • Pdfium 实例存放在 OnceCell (static) 中，生命周期为 'static，永不 drop。
//   • PdfDocument 的生命周期参数 'a 绑定 Pdfium，'static 保证文档句柄全局有效。
//   • 因此 unsafe impl Send/Sync 是安全的。
// ---------------------------------------------------------------------------

struct PdfiumSendSync(Pdfium);
unsafe impl Send for PdfiumSendSync {}
unsafe impl Sync for PdfiumSendSync {}

pub struct PdfDocumentSendSync<'a>(pub PdfDocument<'a>);
unsafe impl<'a> Send for PdfDocumentSendSync<'a> {}
unsafe impl<'a> Sync for PdfDocumentSendSync<'a> {}

/// PDF 文档句柄全局缓存——DashMap 分段锁，并发读完全无锁。
///
/// Key: 文件绝对路径 (String)
/// Value: Arc<PdfDocument<'static>> ——克隆 Arc 仅一次原子操作，零 I/O 翻页！
///
/// 生命周期说明：
///   Pdfium 存在于 `static PDFIUM: OnceCell<PdfiumSendSync>` 中，永不 drop。
///   因此从中创建的 PdfDocument<'static> 在整个进程生命周期内有效。
pub struct PdfDocumentCacheState(pub DashMap<String, Arc<PdfDocumentSendSync<'static>>>);

/// 进程级 Pdfium 单例——不用 Mutex！
/// thread_safe feature 提供内部细粒度锁，比外层 Mutex 更高效（不同文档可并行加载）。
/// OnceCell 保证初始化仅执行一次，后续调用零开销。
static PDFIUM: OnceCell<PdfiumSendSync> = OnceCell::new();

fn get_pdfium() -> Result<&'static PdfiumSendSync, String> {
    PDFIUM.get_or_try_init(|| {
        #[cfg(target_os = "android")]
        {
            let library_name = platform_pdfium_filename();
            let bindings = Pdfium::bind_to_library(&library_name).map_err(|e| {
                format!(
                    "Android 绑定 PDF 引擎失败: {}。请确认 APK 中包含对应 ABI 的 {}（模拟器: jniLibs/x86_64，真机: jniLibs/arm64-v8a）",
                    e, library_name
                )
            })?;
            Ok(PdfiumSendSync(Pdfium::new(bindings)))
        }

        #[cfg(not(target_os = "android"))]
        {
            let path = resolve_pdfium_library_path()?;
            let path_display = path.display().to_string();
            let bindings = Pdfium::bind_to_library(&path)
                .map_err(|e| format!("绑定 PDF 引擎失败 {}: {}", path_display, e))?;
            Ok(PdfiumSendSync(Pdfium::new(bindings)))
        }
    })
}

/// 获取或创建缓存的 PDF 文档句柄——核心优化入口。
///
/// 利用 DashMap 的 `entry().or_try_insert_with()` 实现"有就直接拿，没有才读硬盘"，
/// 天然防止并发重复加载（同一 key 只有一个线程进入闭包）。
///
/// 返回 `Arc<PdfDocumentSendSync<'static>>`，调用方 clone Arc 后即可释放 DashMap 分片锁，
/// 后续所有页面渲染都是纯内存操作，无需任何锁。
fn get_cached_document(
    path: &Path,
    doc_cache: &PdfDocumentCacheState,
) -> Result<Arc<PdfDocumentSendSync<'static>>, String> {
    let path_str = path.to_string_lossy().to_string();

    let doc_ref = doc_cache.0.entry(path_str).or_try_insert_with(|| {
        let pdfium = get_pdfium()?;
        let doc = pdfium
            .0
            .load_pdf_from_file(path, None)
            .map_err(|e| format!("打开 PDF 失败: {}", e))?;
        Ok::<Arc<PdfDocumentSendSync<'static>>, String>(Arc::new(PdfDocumentSendSync(doc)))
    })?;

    // Clone Arc（一次原子加法），立即释放 DashMap 分片锁
    let arc_doc = doc_ref.value().clone();
    drop(doc_ref);

    Ok(arc_doc)
}

pub fn scan_pdf_index(
    path: &Path,
    doc_cache: &PdfDocumentCacheState,
) -> Result<CachedArchiveIndex, String> {
    let arc_doc = get_cached_document(path, doc_cache)?;
    let document = &arc_doc.0;

    let total = document.pages().len() as usize;
    if total == 0 {
        return Err("PDF 中未找到可读取页面".to_string());
    }

    let pages = (0..total)
        .map(|idx| PageMeta {
            archive_entry_name: idx.to_string(),
            display_name: format!("page-{idx:04}.pdf"),
        })
        .collect::<Vec<_>>();

    Ok(CachedArchiveIndex { pages })
}

pub fn read_pdf_page_binary(
    path: &Path,
    page_index: usize,
    doc_cache: &PdfDocumentCacheState,
) -> Result<BinaryPagePayload, String> {
    log::debug!(
        "[pdf] process file={:?} page={}",
        path.file_name(),
        page_index
    );

    let total_start = Instant::now();

    // 🚀 零 I/O：文档句柄从 DashMap 缓存获取，跳过 load_pdf_from_file！
    let t1 = Instant::now();
    let arc_doc = get_cached_document(path, doc_cache)?;
    let document = &arc_doc.0;
    log::debug!(
        "[pdf] 1. get document handle: {:?} (cached=zero-I/O)",
        t1.elapsed()
    );

    let total = document.pages().len() as usize;
    if page_index >= total {
        return Err(format!("页码越界: {}", page_index));
    }

    let t2 = Instant::now();
    let page = document
        .pages()
        .get(page_index as u16)
        .map_err(|e| format!("读取 PDF 页面失败: {}", e))?;
    log::debug!("[pdf] 2. get page object: {:?}", t2.elapsed());

    let t3 = Instant::now();
    let original_width_points = page.width().value;
    let original_width_est_px = original_width_points.max(1.0).round() as i32;
    let target_w = if original_width_est_px > PDF_RENDER_TARGET_WIDTH {
        PDF_RENDER_TARGET_WIDTH
    } else {
        original_width_est_px.max(1)
    };
    let config = PdfRenderConfig::new().set_target_width(target_w);

    let bitmap = page
        .render_with_config(&config)
        .map_err(|e| format!("PDF 渲染 Bitmap 失败: {}", e))?;
    log::debug!("[pdf] 3. rasterize: {:?}", t3.elapsed());

    let t4 = Instant::now();
    let dynamic_image = bitmap.as_image();
    let rgb_image = dynamic_image.into_rgb8();

    let mut bytes: Vec<u8> = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, PDF_JPEG_QUALITY);
    encoder
        .encode(
            rgb_image.as_raw(),
            rgb_image.width(),
            rgb_image.height(),
            ColorType::Rgb8.into(),
        )
        .map_err(|e| format!("图片压缩 JPEG 失败: {}", e))?;
    log::debug!(
        "[pdf] 4. jpeg encode: {:?} | total: {:?}, output: {}x{}, bytes={}",
        t4.elapsed(),
        total_start.elapsed(),
        rgb_image.width(),
        rgb_image.height(),
        bytes.len()
    );

    Ok(BinaryPagePayload {
        mime_type: "image/jpeg".to_string(),
        bytes,
    })
}
