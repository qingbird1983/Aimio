//! Mermaid 环节：W0 回退为源码卡片；W3 接自研图表子集。

use crate::preview::code;
use crate::preview::document_theme::DocumentColors;

/// 渲染 `mermaid` 代码块（W0 与拆分前一致：等宽源码卡片）。
pub(crate) fn render_block(ui: &mut cpui::Ui<'_>, value: &str, colors: &DocumentColors) {
    code::render_block(ui, Some("mermaid"), value, colors);
}
