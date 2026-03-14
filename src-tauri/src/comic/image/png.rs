pub const MIME_TYPE: &str = "image/png";

pub fn is_png_extension(ext: &str) -> bool {
    ext == "png"
}

pub fn prepare_for_render(bytes: Vec<u8>) -> Vec<u8> {
    bytes
}
