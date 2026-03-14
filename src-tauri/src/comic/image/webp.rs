pub const MIME_TYPE: &str = "image/webp";

pub fn is_webp_extension(ext: &str) -> bool {
    ext == "webp"
}

pub fn prepare_for_render(bytes: Vec<u8>) -> Vec<u8> {
    bytes
}
