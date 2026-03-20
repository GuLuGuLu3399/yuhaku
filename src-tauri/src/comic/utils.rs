use std::cmp::Ordering;
use std::fs::File;
use std::io::Read;
use std::path::Path;

// 这个模块包含了归档扫描、路径规范化和自然排序的实用函数

/// 判断给定路径是否指向 PDF 文件
pub fn is_pdf_source(path: &Path) -> bool {
    let is_pdf_ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false);

    if is_pdf_ext {
        return true;
    }

    // Android content:// 导入后可能没有正确后缀，这里用文件头兜底识别 PDF。
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };

    let mut header = [0u8; 5];
    match file.read_exact(&mut header) {
        Ok(()) => header == [0x25, 0x50, 0x44, 0x46, 0x2D], // %PDF-
        Err(_) => false,
    }
}
pub fn natural_path_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();

    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ac), Some(bc)) => {
                if ac.is_ascii_digit() && bc.is_ascii_digit() {
                    let mut a_num = String::new();
                    let mut b_num = String::new();

                    while let Some(c) = ai.peek() {
                        if c.is_ascii_digit() {
                            a_num.push(*c);
                            ai.next();
                        } else {
                            break;
                        }
                    }

                    while let Some(c) = bi.peek() {
                        if c.is_ascii_digit() {
                            b_num.push(*c);
                            bi.next();
                        } else {
                            break;
                        }
                    }

                    let a_trim = a_num.trim_start_matches('0');
                    let b_trim = b_num.trim_start_matches('0');

                    let len_cmp = a_trim.len().cmp(&b_trim.len());
                    if len_cmp != Ordering::Equal {
                        return len_cmp;
                    }

                    let val_cmp = a_trim.cmp(b_trim);
                    if val_cmp != Ordering::Equal {
                        return val_cmp;
                    }

                    let raw_len_cmp = a_num.len().cmp(&b_num.len());
                    if raw_len_cmp != Ordering::Equal {
                        return raw_len_cmp;
                    }

                    continue;
                }

                let a_lower = ac.to_ascii_lowercase();
                let b_lower = bc.to_ascii_lowercase();
                let char_cmp = a_lower.cmp(&b_lower);
                ai.next();
                bi.next();
                if char_cmp != Ordering::Equal {
                    return char_cmp;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_pdf_source;
    use std::fs;

    #[test]
    fn detects_pdf_by_extension() {
        let dir = tempfile::tempdir().expect("创建临时目录失败");
        let path = dir.path().join("sample.pdf");
        fs::write(&path, b"not-a-real-pdf").expect("写入测试文件失败");

        assert!(is_pdf_source(&path));
    }

    #[test]
    fn detects_pdf_by_magic_header_without_pdf_extension() {
        let dir = tempfile::tempdir().expect("创建临时目录失败");
        let path = dir.path().join("import_123.bin");
        fs::write(&path, b"%PDF-1.7\n%").expect("写入测试文件失败");

        assert!(is_pdf_source(&path));
    }

    #[test]
    fn returns_false_for_non_pdf_content() {
        let dir = tempfile::tempdir().expect("创建临时目录失败");
        let path = dir.path().join("import_123.bin");
        fs::write(&path, b"PK\x03\x04").expect("写入测试文件失败");

        assert!(!is_pdf_source(&path));
    }
}
