//! 全局字号 / 字重规范（Q-017 返工）。
//!
//! 依据参考项目 quiet-md `src/theme.rs::{ui_font, ui_font_small}`（正文 13 / 次要 12）、
//! `src/settings.rs`（页面标题 22、分组标题 13）与 `src/sidebar.rs`（行文字常规）：
//! 正文一律 13、次要 12、页面标题 22；正文用 MEDIUM，只有分组与页面标题 SEMIBOLD。
//! 主页侧栏与设置页共用这套真源，避免各页各自给字号。

use gpui_kit::gpui::{FontWeight, Pixels, px};

/// 正文 / 导航行 / 控件文字。
pub(crate) const TEXT: f32 = 13.;
/// 说明 / 计数 / 辅助文字。
pub(crate) const TEXT_SMALL: f32 = 12.;
/// 分组标题（左栏分区、卡片分组）。
pub(crate) const SECTION: f32 = 13.;
/// 页面标题。
pub(crate) const TITLE: f32 = 22.;

/// 行标题：只比正文重一档，避免中文字体在 SEMIBOLD 下发虚发黑。
pub(crate) const ROW_WEIGHT: FontWeight = FontWeight::MEDIUM;
/// 分组 / 页面标题：与文档标题一致 500，不用 600/700。
pub(crate) const HEADING_WEIGHT: FontWeight = FontWeight::MEDIUM;

pub(crate) fn text() -> Pixels {
    px(TEXT)
}

pub(crate) fn small() -> Pixels {
    px(TEXT_SMALL)
}

pub(crate) fn section() -> Pixels {
    px(SECTION)
}

pub(crate) fn title() -> Pixels {
    px(TITLE)
}
