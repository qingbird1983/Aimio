//! 图表主题适配层（Phase-12 M2a）：规格/调色板单一真源在 `aimio-markdown::render::diagram`，
//! 本模块把核心自有 Color 映射为 cpui 颜色，供基座绘制/测试调用方使用。

use cpui::Color;

pub(crate) use aimio_markdown::render::diagram::DiagramSpec;

/// 图表（Mermaid）配色（cpui 适配副本，来源 `aimio-markdown::render::diagram::DiagramColors`）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct DiagramColors {
    pub(crate) node_fill: Color,
    pub(crate) node_border: Color,
    pub(crate) edge: Color,
    pub(crate) cluster_fill: Color,
    pub(crate) cluster_border: Color,
    pub(crate) note_fill: Color,
    pub(crate) note_border: Color,
    pub(crate) frame: Color,
    pub(crate) palette: [Color; 6],
}

pub(crate) fn diagram_colors(is_dark: bool) -> DiagramColors {
    let core = aimio_markdown::render::diagram::diagram_colors(is_dark);
    let c = crate::preview::document_theme::to_cpui;
    DiagramColors {
        node_fill: c(core.node_fill),
        node_border: c(core.node_border),
        edge: c(core.edge),
        cluster_fill: c(core.cluster_fill),
        cluster_border: c(core.cluster_border),
        note_fill: c(core.note_fill),
        note_border: c(core.note_border),
        frame: c(core.frame),
        palette: core.palette.map(c),
    }
}
