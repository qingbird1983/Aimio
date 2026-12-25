//! 统一 Markdown 排版基座门面（Phase-12 M2c）：核心负责 L3 排版与 L4 `Scene`/查询；
//! 本模块只保留 app 适配层：`LayoutCache` 端口适配、`PaintBackend`（cpui 画布/媒体元素）、
//! 本地化端口与类型重导出；覆盖层消费核心 `Scene`/`query`。

mod adapters;
mod cache;
pub(crate) mod local;
mod paint;
pub(crate) mod remote;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_remote_images;
pub(crate) mod types;

// `Item` 仅 reading_base 测试按 `crate::md_base::Item` 消费（门禁 all-targets 下计入）。
#[cfg_attr(not(test), allow(unused_imports))]
pub(crate) use aimio_markdown::typeset::{
    ActionKind, DisplayKey, DisplayOptions, Item, LaidDoc, UiState, row_spacing,
};

pub(crate) use adapters::{CpuiCodec, CpuiText, build_scene as scene, cpui_bitmap};
pub(crate) use cache::{LayoutCache, LocalImageWant};
pub(crate) use paint::{
    CpuiPaint, PaintConfig, a11y_role, open_image_lightbox, paint_math_box, paint_media, paint_ops,
    paint_vector_asset,
};

use crate::preview::document_theme::ReadingStyle;

/// 整篇排版（一次性创建缓存；测试/一次性场景用）。
#[cfg(test)]
pub(crate) fn layout_doc(
    doc: &aimio_markdown::document::RichDoc,
    style: &ReadingStyle,
    fonts: &cpui::FontSystem,
    width: f32,
    options: DisplayOptions,
) -> LaidDoc {
    LayoutCache::default().layout(doc, style, fonts, width, options)
}

/// 阅读偏好键（`DisplayKey`）：app `ReadingStyle` → 核心 `RenderStyle`。
pub(crate) fn display_key(width: f32, style: &ReadingStyle, options: DisplayOptions) -> DisplayKey {
    let style = adapters::render_style(style);
    DisplayKey::new(width, &style, options)
}

/// cpui 颜色 → 核心颜色（覆盖层/测试比较 Item 颜色用）。
#[cfg(test)]
pub(crate) fn core_color(color: cpui::Color) -> aimio_markdown::scene::Color {
    adapters::to_core_color(color)
}
