//! 源样本截断（错误/无障碍文案引用）：只保留开头 200 字符。

pub fn quoted_head(source: &str) -> std::borrow::Cow<'_, str> {
    if source.chars().count() <= 200 {
        std::borrow::Cow::Borrowed(source)
    } else {
        std::borrow::Cow::Owned(format!("{}…", source.chars().take(200).collect::<String>()))
    }
}
