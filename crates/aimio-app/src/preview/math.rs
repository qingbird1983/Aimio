//! 公式环节：W0 回退为源码卡片；W2 接自研 TeX 子集与 KaTeX 字体。

use crate::preview::code;
use crate::preview::document_theme::DocumentColors;

/// 块级公式（W0 与拆分前一致：等宽源码卡片）。
pub(crate) fn render_block(ui: &mut cpui::Ui<'_>, value: &str, colors: &DocumentColors) {
    code::render_block(ui, Some("math"), value, colors);
}
