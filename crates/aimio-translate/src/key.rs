//! 块内容哈希键。

use sha2::{Digest, Sha256};

/// 单元原文的稳定内容键：归一化后的 SHA-256 hex（64 字符）。
///
/// 归一化 = CRLF / CR → LF + 去首尾空白：换行风格与块尾空行不改语义，
/// 不该让译文缓存失效；块内的 Markdown 标记保留在键里——译文保留标记，标记变了译文就可能该重译。
pub fn content_key(source: &str) -> String {
    let normalized = normalize(source);
    to_hex(&Sha256::digest(normalized.as_bytes()))
}

fn normalize(source: &str) -> String {
    source
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_owned()
}

fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_stable_and_hex() {
        let key = content_key("段落 **粗体**");
        assert_eq!(key, content_key("段落 **粗体**"));
        assert_eq!(key.len(), 64);
        assert!(key.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn line_endings_and_surrounding_blank_space_do_not_change_key() {
        let key = content_key("标题\n正文");
        assert_eq!(key, content_key("标题\r\n正文"));
        assert_eq!(key, content_key("标题\r正文"));
        assert_eq!(key, content_key("\n\n标题\n正文\n\n"));
    }

    #[test]
    fn content_and_markup_changes_change_key() {
        assert_ne!(content_key("**粗体**"), content_key("__粗体__"));
        assert_ne!(content_key("**粗体**"), content_key("粗体"));
        // 内部空白是内容的一部分，不归一化。
        assert_ne!(content_key("a b"), content_key("a  b"));
    }

    #[test]
    fn normalize_keeps_inner_structure() {
        assert_eq!(normalize("  a\r\nb  "), "a\nb");
    }
}
