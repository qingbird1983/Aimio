//! 图表主题（Phase-3 W3）：Mermaid 规格与亮/暗配色，从 `document_theme` 拆出守单文件行数。

use crate::render::colors::DocumentColors;
use crate::render::typography::Typography;
use crate::scene::Color;

/// 图表排版样式（核心真源）：文字/题注色、亮暗、图表配色/规格与排版规格。
/// 字段沿用旧 app `ReadingStyle` 访问方式（`colors.text`/`colors.diagram`/`colors.typo`）。
#[derive(Clone, Copy, Debug)]
pub struct DiagramStyle {
    pub text: Color,
    pub caption: Color,
    pub is_dark: bool,
    pub diagram: DiagramColors,
    pub typo: Typography,
}

impl DiagramStyle {
    pub fn new(colors: DocumentColors, typo: Typography) -> Self {
        Self {
            text: colors.text,
            caption: colors.caption,
            is_dark: colors.is_dark,
            diagram: diagram_colors(colors.is_dark),
            typo,
        }
    }
}

/// 图表规格（Phase-3 W3：Mermaid 三图的字号、间距与几何常量）。
#[derive(Debug, Clone, Copy)]
pub struct DiagramSpec {
    pub font_size: f32,
    pub edge_label_size: f32,
    pub node_pad_x: f32,
    pub node_pad_y: f32,
    pub radius: f32,
    pub node_gap: f32,
    pub layer_gap: f32,
    pub margin: f32,
    pub edge_width: f32,
    /// 流程图连线正交折线的圆角转弯半径（逻辑像素，随字号/缩略缩放）。
    pub edge_corner_radius: f32,
    /// 流程图竖向层间距基线（TD/BT）。
    pub flow_rank_gap_v: f32,
    /// 流程图横向层间距基线（LR/RL）。
    pub flow_rank_gap_h: f32,
    pub cluster_pad: f32,
    /// 流程图节点标签折行最大宽。
    pub node_label_max: f32,
    /// 时序图消息/注释文本折行最大宽。
    pub message_label_max: f32,
    pub actor_box_height: f32,
    pub message_row: f32,
    pub note_row: f32,
    pub activation_width: f32,
    pub pie_radius: f32,
    pub legend_swatch: f32,
}

/// 图表（Mermaid）配色（W3；亮/暗各一套）。
#[derive(Debug, Clone, Copy)]
pub struct DiagramColors {
    pub node_fill: Color,
    pub node_border: Color,
    pub edge: Color,
    pub cluster_fill: Color,
    pub cluster_border: Color,
    pub note_fill: Color,
    pub note_border: Color,
    pub frame: Color,
    pub palette: [Color; 6],
}

struct DiagramPalette {
    node_fill: u32,
    node_border: u32,
    edge: u32,
    cluster_fill: u32,
    cluster_border: u32,
    note_fill: u32,
    note_border: u32,
    frame: u32,
    palette: [u32; 6],
}

const LIGHT_DIAGRAM: DiagramPalette = DiagramPalette {
    node_fill: 0xeef4ff,
    node_border: 0x9db9f0,
    edge: 0x8a919b,
    cluster_fill: 0xf7f9fc,
    cluster_border: 0xc9d3e0,
    note_fill: 0xfff8e1,
    note_border: 0xe6d08a,
    frame: 0xbdbfc4,
    palette: [0x4e83fd, 0x34c724, 0xff8800, 0x7f3bf5, 0x14c9c9, 0xf54a45],
};

const DARK_DIAGRAM: DiagramPalette = DiagramPalette {
    node_fill: 0x2a3342,
    node_border: 0x5b79b8,
    edge: 0x8b9099,
    cluster_fill: 0x22262c,
    cluster_border: 0x454b54,
    note_fill: 0x3d3524,
    note_border: 0x8a7742,
    frame: 0x9aa0a8,
    palette: [0x4e83fd, 0x3fbf67, 0xff9f40, 0x9b7bff, 0x2dd4bf, 0xff6b66],
};

impl DiagramPalette {
    fn colors(&self) -> DiagramColors {
        DiagramColors {
            node_fill: Color::hex(self.node_fill),
            node_border: Color::hex(self.node_border),
            edge: Color::hex(self.edge),
            cluster_fill: Color::hex(self.cluster_fill),
            cluster_border: Color::hex(self.cluster_border),
            note_fill: Color::hex(self.note_fill),
            note_border: Color::hex(self.note_border),
            frame: Color::hex(self.frame),
            palette: self.palette.map(Color::hex),
        }
    }
}

pub fn diagram_colors(is_dark: bool) -> DiagramColors {
    if is_dark {
        DARK_DIAGRAM.colors()
    } else {
        LIGHT_DIAGRAM.colors()
    }
}
