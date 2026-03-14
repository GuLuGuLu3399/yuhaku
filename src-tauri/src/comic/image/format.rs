use crate::comic::image::{jpeg, png, webp};
use std::path::Path;

#[derive(Clone, Copy)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Webp,
    Gif,
    Bmp,
    Avif,
    Jxl,
    Unknown,
}

impl ImageFormat {
    pub fn from_path(path: &str) -> Self {
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        match ext.as_str() {
            ext if jpeg::is_jpeg_extension(ext) => Self::Jpeg,
            ext if png::is_png_extension(ext) => Self::Png,
            ext if webp::is_webp_extension(ext) => Self::Webp,
            "gif" => Self::Gif,
            "bmp" => Self::Bmp,
            "avif" => Self::Avif,
            "jxl" => Self::Jxl,
            _ => Self::Unknown,
        }
    }

    pub fn is_supported(self) -> bool {
        !matches!(self, Self::Unknown)
    }
}

pub fn is_supported_image_file(path: &str) -> bool {
    ImageFormat::from_path(path).is_supported()
}
