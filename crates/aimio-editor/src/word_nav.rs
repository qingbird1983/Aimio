//! 词级光标移动(Ctrl+Left/Right 与词边界;自 model.rs 外移守 600 行门禁;审计 33.8):
//! 跳过空白、按词类(空白/词字符/符号)整类跨越。

use crate::model::clamp_pos;

pub fn next_boundary(text: &str, pos: usize) -> usize {
    let pos = clamp_pos(text, pos);
    if pos >= text.len() {
        return text.len();
    }
    let bytes = text.as_bytes();
    let mut next = pos + 1;
    while next < text.len() && !text.is_char_boundary(next) {
        next += 1;
    }
    // CRLF 视作一个换行单元（审计 45·6）：从 `\r` 前进直接越过 `\n`。
    if bytes[pos] == b'\r' && bytes.get(next) == Some(&b'\n') {
        next += 1;
    }
    next
}

fn word_class(ch: char) -> u8 {
    if ch.is_whitespace() {
        0
    } else if ch.is_alphanumeric() || ch == '_' {
        1
    } else {
        2
    }
}

/// 词左（Ctrl+Left）：跳过空白，再越过一类词字符。
pub fn word_left(text: &str, pos: usize) -> usize {
    let mut pos = clamp_pos(text, pos);
    let before = |pos: usize| text[..pos].chars().next_back();
    while let Some(ch) = before(pos) {
        if !ch.is_whitespace() {
            break;
        }
        pos -= ch.len_utf8();
    }
    let Some(class) = before(pos).map(word_class).filter(|&c| c != 0) else {
        return pos;
    };
    while let Some(ch) = before(pos) {
        if word_class(ch) != class {
            break;
        }
        pos -= ch.len_utf8();
    }
    pos
}

pub fn word_right(text: &str, pos: usize) -> usize {
    let mut pos = clamp_pos(text, pos);
    for ch in text[pos..].chars() {
        pos += ch.len_utf8();
        if !ch.is_whitespace() {
            break;
        }
    }
    let rest = &text[pos..];
    let Some(class) = rest.chars().next().map(word_class).filter(|&c| c != 0) else {
        return pos;
    };
    for ch in rest.chars() {
        if word_class(ch) != class {
            break;
        }
        pos += ch.len_utf8();
    }
    pos
}
