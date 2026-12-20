//! 统一 Markdown 排版基座（Phase-12 M2b：薄门面）。
//!
//! 唯一排版核心（InlineFlow/BlockFlow/各块族/缓存/查询数据）已迁 `aimio_markdown::typeset`；
//! 本模块只保留 app 适配层：`LayoutCache` 端口适配（cpui 文本测量 / 媒体缓存解码 / 文案）、
//! cpui 画布绘制映射与查询（M2c 收口为 Scene/核心查询）；W2/W3 覆盖层调用面不变。

#![allow(dead_code, unused_imports)]

mod cache;
mod paint;
pub(crate) mod query;
#[cfg(test)]
mod shadow_tests;
#[cfg(test)]
mod tests;
pub(crate) mod types;

pub(crate) use aimio_markdown::typeset::inline_html;
pub(crate) use aimio_markdown::typeset::{
    ActionKind, DisplayKey, DisplayOptions, Item, LaidDoc, UiState, row_spacing,
};

pub(crate) use cache::LayoutCache;
pub(crate) use paint::paint_doc;

use crate::preview::document_theme::ReadingStyle;

/// 整篇排版（一次性创建缓存；测试/一次性场景用）。
pub(crate) fn layout_doc(
    doc: &aimio_richtext::RichDoc,
    style: &ReadingStyle,
    fonts: &cpui::FontSystem,
    width: f32,
    options: DisplayOptions,
) -> LaidDoc {
    LayoutCache::default().layout(doc, style, fonts, width, options)
}

/// 阅读偏好键（`DisplayKey`）：app `ReadingStyle` → 核心 `RenderStyle`。
pub(crate) fn display_key(width: f32, style: &ReadingStyle, options: DisplayOptions) -> DisplayKey {
    let style = cache::render_style(style);
    DisplayKey::new(width, &style, options)
}

/// cpui 颜色 → 核心颜色（覆盖层/测试比较 Item 颜色用）。
pub(crate) fn core_color(color: cpui::Color) -> aimio_markdown::scene::Color {
    cache::to_core_color(color)
}
