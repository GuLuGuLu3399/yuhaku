pub const MIME_TYPE: &str = "image/jpeg";

pub fn is_jpeg_extension(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg")
}

pub fn prepare_for_render(bytes: Vec<u8>) -> Vec<u8> {
    bytes
}
