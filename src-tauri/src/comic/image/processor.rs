use crate::comic::image::format::ImageFormat;
use crate::comic::image::{jpeg, png, webp};

pub trait ImageProcessor {
    fn mime_type(&self) -> &'static str;
    fn prepare_for_render(&self, bytes: Vec<u8>) -> Vec<u8>;
}

struct JpegProcessor;
struct PngProcessor;
struct WebpProcessor;
struct PassthroughProcessor {
    mime: &'static str,
}

impl ImageProcessor for JpegProcessor {
    fn mime_type(&self) -> &'static str {
        jpeg::MIME_TYPE
    }

    fn prepare_for_render(&self, bytes: Vec<u8>) -> Vec<u8> {
        jpeg::prepare_for_render(bytes)
    }
}

impl ImageProcessor for PngProcessor {
    fn mime_type(&self) -> &'static str {
        png::MIME_TYPE
    }

    fn prepare_for_render(&self, bytes: Vec<u8>) -> Vec<u8> {
        png::prepare_for_render(bytes)
    }
}

impl ImageProcessor for WebpProcessor {
    fn mime_type(&self) -> &'static str {
        webp::MIME_TYPE
    }

    fn prepare_for_render(&self, bytes: Vec<u8>) -> Vec<u8> {
        webp::prepare_for_render(bytes)
    }
}

impl ImageProcessor for PassthroughProcessor {
    fn mime_type(&self) -> &'static str {
        self.mime
    }

    fn prepare_for_render(&self, bytes: Vec<u8>) -> Vec<u8> {
        bytes
    }
}

static JPEG_PROCESSOR: JpegProcessor = JpegProcessor;
static PNG_PROCESSOR: PngProcessor = PngProcessor;
static WEBP_PROCESSOR: WebpProcessor = WebpProcessor;

static GIF_PROCESSOR: PassthroughProcessor = PassthroughProcessor { mime: "image/gif" };
static BMP_PROCESSOR: PassthroughProcessor = PassthroughProcessor { mime: "image/bmp" };
static AVIF_PROCESSOR: PassthroughProcessor = PassthroughProcessor { mime: "image/avif" };
static JXL_PROCESSOR: PassthroughProcessor = PassthroughProcessor { mime: "image/jxl" };
static UNKNOWN_PROCESSOR: PassthroughProcessor = PassthroughProcessor {
    mime: "application/octet-stream",
};

pub fn processor_for_path(path: &str) -> &'static dyn ImageProcessor {
    match ImageFormat::from_path(path) {
        ImageFormat::Jpeg => &JPEG_PROCESSOR,
        ImageFormat::Png => &PNG_PROCESSOR,
        ImageFormat::Webp => &WEBP_PROCESSOR,
        ImageFormat::Gif => &GIF_PROCESSOR,
        ImageFormat::Bmp => &BMP_PROCESSOR,
        ImageFormat::Avif => &AVIF_PROCESSOR,
        ImageFormat::Jxl => &JXL_PROCESSOR,
        ImageFormat::Unknown => &UNKNOWN_PROCESSOR,
    }
}

pub fn dispatch_prepare_for_render(path: &str, bytes: Vec<u8>) -> Vec<u8> {
    processor_for_path(path).prepare_for_render(bytes)
}

pub fn infer_mime_type(path: &str) -> String {
    processor_for_path(path).mime_type().to_string()
}
