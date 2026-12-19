//! 对齐预览所需的块级几何盒：表格网格、callout 卡片、普通引用竖线（内容坐标）。

use crate::preview::document_theme::CalloutKind;

/// 一张 GFM 表格的绘制几何（列宽按内容权重；`y` 为表格顶内容坐标）。
pub(crate) struct TableBox {
    /// 表格左缘相对正文列左（含引用/列表/callout 缩进）。
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) widths: Vec<f32>,
    pub(crate) total: f32,
    pub(crate) row_tops: Vec<f32>,
    pub(crate) row_heights: Vec<f32>,
    pub(crate) border: f32,
    pub(crate) radius: f32,
    pub(crate) cols: usize,
    /// 表格可用视口宽（正文列去缩进，横向滚动裁剪范围）。
    pub(crate) viewport_w: f32,
    /// 列总宽超过视口 → 可横向滚动（offset_x 已按最大偏移 clamp）。
    pub(crate) scrollable: bool,
    pub(crate) offset_x: f32,
}

/// Callout 卡片范围（内容坐标：`y` 含上下 16z 卡片内边距）。
pub(crate) struct CalloutBox {
    pub(crate) kind: CalloutKind,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

/// 普通引用竖线：每个引用容器一条，贯穿其全部子块（预览 `items_stretch` 口径）。
pub(crate) struct QuoteBar {
    pub(crate) depth: usize,
    pub(crate) y: f32,
    pub(crate) h: f32,
}
