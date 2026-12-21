//! 编辑页块级几何盒：表格网格、callout 卡片、普通引用竖线（内容坐标）。

use crate::document::callout::CalloutKind;
use crate::scene::Rect;

/// 一张表格的绘制几何（列宽按内容权重；`y` 为表格顶内容坐标）。
#[derive(Clone)]
pub struct TableBox {
    /// 表格左缘相对正文列左（含引用/列表/callout 缩进）。
    pub x: f32,
    pub y: f32,
    pub widths: Vec<f32>,
    pub total: f32,
    pub row_tops: Vec<f32>,
    pub row_heights: Vec<f32>,
    pub border: f32,
    pub radius: f32,
    pub cols: usize,
    /// 表格可用视口宽（正文列去缩进，横向滚动裁剪范围）。
    pub viewport_w: f32,
    /// 列总宽超过视口 → 可横向滚动（offset_x 已按最大偏移 clamp）。
    pub scrollable: bool,
    pub offset_x: f32,
}

impl TableBox {
    /// 表格总高（含最后一行）。
    pub fn total_height(&self) -> f32 {
        let Some(&last_top) = self.row_tops.last() else {
            return 0.0;
        };
        let last_h = self.row_heights.last().copied().unwrap_or(0.0);
        last_top + last_h - self.y
    }

    /// 可滚动最大偏移。
    pub fn max_offset(&self) -> f32 {
        if self.scrollable {
            (self.total - self.viewport_w).max(0.0)
        } else {
            0.0
        }
    }

    /// 滚动条（轨道, 滑块）内容坐标；不可横向滚动/视口不足返回 `None`。
    pub fn scroll_bar(
        &self,
        col_x: f32,
        bar_h: f32,
        gap: f32,
        min_thumb: f32,
    ) -> Option<(Rect, Rect)> {
        let max_off = self.max_offset();
        if max_off <= 0.5 || self.viewport_w <= 1.0 {
            return None;
        }
        let x = col_x + self.x;
        let y = self.y + self.total_height() + gap;
        let track = Rect::new(x, y, self.viewport_w, bar_h);
        let thumb_w = (self.viewport_w * self.viewport_w / self.total)
            .clamp(min_thumb.min(self.viewport_w), self.viewport_w);
        let ratio = (self.offset_x / max_off).clamp(0.0, 1.0);
        let thumb = Rect::new(x + ratio * (self.viewport_w - thumb_w), y, thumb_w, bar_h);
        Some((track, thumb))
    }
}

/// Callout 卡片范围（内容坐标：`y` 含上下 16z 卡片内边距）。
#[derive(Clone)]
pub struct CalloutBox {
    pub kind: CalloutKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// 普通引用竖线：每个引用容器一条，贯穿其全部子块。
#[derive(Clone)]
pub struct QuoteBar {
    pub depth: usize,
    pub y: f32,
    pub h: f32,
}
