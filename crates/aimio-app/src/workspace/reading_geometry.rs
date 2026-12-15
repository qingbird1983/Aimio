//! 阅读区几何：正文列宽与页边空白（单一真源）。
//!
//! 滚动容器必须铺满阅读 pane，正文列在滚动内容内部限宽居中（cpui `layout.md` §9）。
//! 本模块只做纯计算，便于单测锁定「单栏/分栏/窄窗/全宽」四种口径。

use aimio_config::BodyWidth;

use crate::preview::body_width;
use crate::preview::document_theme::Typography;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ReadingGeometry {
    /// 阅读 pane 的可用宽（已扣侧栏；分栏时是右栏宽）。
    pub(crate) pane: f32,
    /// 正文列宽。
    pub(crate) column: f32,
    /// 左右最小页边。
    pub(crate) margin: f32,
}

impl ReadingGeometry {
    /// 正文列两侧实际留白：列宽上限生效时大于最小页边。
    pub(crate) fn side_space(self) -> f32 {
        ((self.pane - self.column) / 2.).max(self.margin)
    }
}

/// `capped` 为真时套正文列宽上限（单栏）；分栏不设上限，只保留最小页边。
pub(crate) fn geometry(
    pane: f32,
    width: BodyWidth,
    capped: bool,
    typo: &Typography,
) -> ReadingGeometry {
    let margin = typo.page.margin_x;
    let available = (pane - margin * 2.).max(1.);
    let column = match (capped, body_width::column_width(width)) {
        (true, Some(cap)) => cap.min(available),
        _ => available,
    };
    ReadingGeometry {
        pane,
        column,
        margin,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typo() -> Typography {
        Typography::from_reading(16, 1.625)
    }

    #[test]
    fn standard_column_is_capped_and_centered() {
        let geo = geometry(1400., BodyWidth::Standard, true, &typo());
        assert_eq!(geo.column, body_width::STANDARD);
        assert!((geo.side_space() - 290.).abs() < 0.01);
    }

    #[test]
    fn narrow_wide_and_full_columns_follow_the_setting() {
        assert_eq!(
            geometry(1400., BodyWidth::Narrow, true, &typo()).column,
            body_width::NARROW
        );
        assert_eq!(
            geometry(1400., BodyWidth::Wide, true, &typo()).column,
            body_width::WIDE
        );
        assert_eq!(
            geometry(1400., BodyWidth::Full, true, &typo()).column,
            1352.
        );
    }

    #[test]
    fn narrow_pane_keeps_minimal_margins() {
        let geo = geometry(600., BodyWidth::Standard, true, &typo());
        assert_eq!(geo.column, 552.);
        assert_eq!(geo.side_space(), 24.);
    }

    #[test]
    fn split_pane_has_no_column_cap() {
        let geo = geometry(700., BodyWidth::Standard, false, &typo());
        assert_eq!(geo.column, 652.);
        assert_eq!(geo.side_space(), 24.);
    }

    #[test]
    fn pane_smaller_than_margins_clamps_to_one_pixel() {
        let geo = geometry(30., BodyWidth::Standard, true, &typo());
        assert_eq!(geo.column, 1.);
        assert_eq!(geo.side_space(), 24.);
    }
}
