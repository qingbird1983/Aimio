//! 缩略图缩放机制（Phase-7 重构）：所有缩略专用比例计算只在这里，
//! 正文渲染只接收缩放后的 `ReadingStyle`（含 `Typography` 与只读静态模式）。

use cpui::Rect;

use crate::preview::document_theme::ReadingStyle;

/// 每帧由宫格从当前阅读偏好与主题推导的缩略渲染参数。
#[derive(Clone, Copy)]
pub(crate) struct ThumbParams {
    pub(crate) style: ReadingStyle,
    /// 当前正文列宽（全宽档按标准 820；`body_width::column_width`）。
    pub(crate) column: f32,
    /// 内部回退开关（Phase-12 W3）：false = 旧预览缩略渲染；W5 删除。
    pub(crate) base_enabled: bool,
}

impl ThumbParams {
    pub(crate) fn page_width(&self) -> f32 {
        self.column + 2. * self.style.typo.page.margin_x
    }

    /// 卡片缩略区 `area` 对应的渲染缩放与派生布局参数。
    ///
    /// `ratio = area.w / page_width`；字号、行高、间距、页框同乘比例。
    pub(crate) fn at(&self, area: Rect) -> ThumbScale {
        let page_w = self.page_width().max(1.);
        let ratio = (area.w / page_w).max(0.01);
        let typo = self.style.typo.scaled(ratio);
        let margin = typo.page.margin_x;
        let content_w = (area.w - margin * 2.).max(1.);
        let style = ReadingStyle {
            typo,
            still: true,
            content_width: content_w,
            ..self.style
        };
        ThumbScale {
            style,
            margin,
            top: typo.page.top,
            content_w,
            view_h: area.h.max(1.),
        }
    }
}

/// 单个缩略区的最终渲染参数（缩略专用缩放的唯一产物）。
pub(crate) struct ThumbScale {
    /// 已缩放排版 + 只读静态模式的阅读样式。
    pub(crate) style: ReadingStyle,
    pub(crate) margin: f32,
    pub(crate) top: f32,
    pub(crate) content_w: f32,
    pub(crate) view_h: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_applies_one_ratio_to_all_typography_tokens() {
        let style = ReadingStyle::new(false, 16, 1.625);
        assert_eq!(style.typo.list.marker_size, 16.);
        let params = ThumbParams {
            style,
            column: 820.,
            base_enabled: true,
        };
        let area = Rect::new(0., 0., 868., 240.);
        let scale = params.at(area);
        assert!(scale.style.still, "thumbnails render in static mode");
        assert!((scale.style.typo.body.size - 16.).abs() < 0.01);
        assert!((scale.style.typo.list.marker_size - 16.).abs() < 0.01);
        assert!((scale.content_w - 820.).abs() < 0.01);
    }
}
