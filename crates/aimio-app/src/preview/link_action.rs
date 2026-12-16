//! 链接点击语义（自 `md_view.rs` 拆出，源文件 600 行上限，standards/08 §4）：
//! 翻译入口 / 脚注跳转 / 文档内链接（锚点、相对 `.md`）记进 [`LinkClick`] 由场景消费，
//! 普通外链直接开浏览器。

use crate::preview::footnote::{FOOTNOTE_DEF_PREFIX, FOOTNOTE_REF_PREFIX};
use crate::preview::md_extra::open_in_browser;
use crate::preview::md_view::LinkClick;

pub(crate) fn click_link(url: &str, links: &mut Option<LinkClick>) {
    if let Some(key) = url.strip_prefix(aimio_translate::TRANSLATE_LINK_PREFIX) {
        *links = Some(LinkClick::Translate(key.to_owned()));
        return;
    }
    if let Some(number) = url
        .strip_prefix(FOOTNOTE_DEF_PREFIX)
        .and_then(|rest| rest.parse::<u32>().ok())
    {
        *links = Some(LinkClick::FootnoteDef(number));
        return;
    }
    if let Some(rest) = url.strip_prefix(FOOTNOTE_REF_PREFIX)
        && let Some((number, index)) = rest.split_once('/')
        && let (Ok(number), Ok(index)) = (number.parse::<u32>(), index.parse::<usize>())
    {
        *links = Some(LinkClick::FootnoteRef { number, index });
        return;
    }
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return;
    }
    if trimmed.starts_with('#') || !has_scheme(trimmed) {
        *links = Some(LinkClick::Link(trimmed.to_owned()));
        return;
    }
    open_in_browser(trimmed);
}

/// 是否带 URL 协议（`scheme:` 在首个 `/` `?` `#` 之前）。
fn has_scheme(url: &str) -> bool {
    let Some(colon) = url.find(':') else {
        return false;
    };
    if url
        .find(['/', '?', '#'])
        .is_some_and(|delimiter| delimiter < colon)
    {
        return false;
    }
    let scheme = &url[..colon];
    !scheme.is_empty()
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}
