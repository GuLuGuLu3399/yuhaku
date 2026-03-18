use std::cmp::Ordering;
use std::path::Path;

// 这个模块包含了归档扫描、路径规范化和自然排序的实用函数

/// 判断给定路径是否指向 PDF 文件
pub fn is_pdf_source(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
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
