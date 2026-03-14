use crate::comic::types::{BinaryPagePayload, CachedArchiveIndex, PageMeta};
use image::codecs::jpeg::JpegEncoder;
use image::ColorType;
use pdfium_render::prelude::{PdfRenderConfig, Pdfium};
use std::env;
use std::path::{Path, PathBuf};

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

fn bind_pdfium() -> Result<Pdfium, String> {
    #[cfg(target_os = "android")]
    {
        let library_name = platform_pdfium_filename();
        let bindings = Pdfium::bind_to_library(&library_name).map_err(|e| {
            format!(
                "Android 绑定 PDF 引擎失败: {}。请确认 APK 中包含对应 ABI 的 {}（模拟器: jniLibs/x86_64，真机: jniLibs/arm64-v8a）",
                e, library_name
            )
        })?;
        return Ok(Pdfium::new(bindings));
    }

    #[cfg(not(target_os = "android"))]
    {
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

        if let Ok(exe_path) = env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                candidates.push(exe_dir.join(&library_name));
                candidates.push(exe_dir.join(format!("libs/pdfium/{}", library_name)));
                if !platform_dir.is_empty() {
                    candidates.push(
                        exe_dir.join(format!("libs/pdfium/{}/{}", platform_dir, library_name)),
                    );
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

            match Pdfium::bind_to_library(&resolved) {
                Ok(bindings) => return Ok(Pdfium::new(bindings)),
                Err(err) => attempts.push(format!("加载失败 {}: {}", resolved.display(), err)),
            }
        }

        Err(format!(
            "绑定 PDF 引擎失败，请确认本地动态库可用。已尝试路径: {}",
            attempts.join(" | ")
        ))
    }
}

pub fn scan_pdf_index(path: &Path) -> Result<CachedArchiveIndex, String> {
    let pdfium = bind_pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("打开 PDF 失败: {}", e))?;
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

pub fn read_pdf_page_binary(path: &Path, page_index: usize) -> Result<BinaryPagePayload, String> {
    let pdfium = bind_pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| format!("打开 PDF 失败: {}", e))?;
    let total = document.pages().len() as usize;
    if page_index >= total {
        return Err(format!("页码越界: {}", page_index));
    }

    let page = document
        .pages()
        .get(page_index as u16)
        .map_err(|e| format!("读取 PDF 页面失败: {}", e))?;

    let render = page
        .render_with_config(&PdfRenderConfig::new().set_target_width(1920))
        .map_err(|e| format!("渲染 PDF 页面失败: {}", e))?;

    let bitmap = render.as_image();
    let rgb = bitmap.to_rgb8();

    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 90);
    encoder
        .encode(&rgb, rgb.width(), rgb.height(), ColorType::Rgb8.into())
        .map_err(|e| format!("编码 PDF 页面失败: {}", e))?;

    Ok(BinaryPagePayload {
        mime_type: "image/jpeg".to_string(),
        bytes,
    })
}
