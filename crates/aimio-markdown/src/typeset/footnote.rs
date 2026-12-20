//! 脚注内部链接前缀与上标编号（原 app `preview/footnote.rs` 纯函数）。

/// 正文引用点击 → 跳脚注定义的内部 URL 前缀。
pub const FOOTNOTE_DEF_PREFIX: &str = "aimio://footnote/def/";
/// 脚注 `↩` 回链点击 → 跳对应引用处的内部 URL 前缀；后接 `<number>/<index>`，index 从 0 起。
pub const FOOTNOTE_REF_PREFIX: &str = "aimio://footnote/ref/";

/// 上标数字（Unicode 上标字符拼接，支持多位数；行内公式源码层沿用）。
pub fn superscript(number: u32) -> String {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    number
        .to_string()
        .chars()
        .map(|ch| DIGITS[ch.to_digit(10).unwrap_or(0) as usize])
        .collect()
}
