//! 展示项元信息（Phase-12 W1 起委托 `aimio-richtext::meta` 唯一口径）：
//! 脚注编号/回链、引用定义 URL、图片元信息、callout 显示标题与 frontmatter 摘要。

pub(crate) use aimio_richtext::meta::{
    DocMeta, ImageMeta, doc_meta, frontmatter_summary, image_meta, image_source_meta,
};

use crate::preview::callout::{default_title, parse_callout_head};
use crate::preview::document_theme::CalloutKind;

/// callout 头行（`[!NOTE] 可选标题`）→ 类型与显示标题（缺省类型名走 i18n）。
pub(crate) fn callout_meta(raw: &str) -> (CalloutKind, String) {
    match parse_callout_head(raw) {
        Some((kind, title)) => (
            kind,
            title.unwrap_or_else(|| default_title(kind).to_owned()),
        ),
        None => (CalloutKind::Note, raw.trim().to_owned()),
    }
}
