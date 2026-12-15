//! 脚注环节：W0 渲染脚注定义行（与拆分前等价）；W4 接上标编号 / 回链 / 跳转。

use aimio_md::{Document, Node, NodeKind};

use crate::preview::document_theme::DocumentColors;
use crate::preview::md_view::render_runs_paragraph;

/// 渲染 `FootnoteDefinition` 块。
pub(crate) fn render_definition(
    ui: &mut cpui::Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    links: &mut Option<String>,
) {
    let label = match node.kind() {
        NodeKind::FootnoteDefinition { label, .. } => label.clone().unwrap_or_default(),
        _ => String::new(),
    };
    ui.row().w_fill().gap(6).children(|ui| {
        ui.text(label).muted();
        ui.column().w_fill().children(|ui| {
            render_runs_paragraph(ui, doc, node, colors, links);
        });
    });
}
