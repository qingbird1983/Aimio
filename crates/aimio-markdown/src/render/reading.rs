//! 阅读区偏好（字号 / 行距）范围收敛（Phase-12 M2a 从 `aimio-config` 迁入 L2 单一真源）。
//!
//! `aimio-config` 重导出本模块常量与函数，保持配置入口与排版推导同一口径。

/// 阅读区正文字号（DIP）：默认 16，范围 12–28，步进 1。
pub const READING_FONT_SIZE_MIN: u8 = 12;
pub const READING_FONT_SIZE_MAX: u8 = 28;
pub const READING_FONT_SIZE_DEFAULT: u8 = 16;

/// 阅读区正文行高比（行高 / 字号）：默认 26/16 = 1.625，范围 1.2–2.2，设置步进 0.1。
pub const READING_LINE_HEIGHT_MIN: f32 = 1.2;
pub const READING_LINE_HEIGHT_MAX: f32 = 2.2;
pub const READING_LINE_HEIGHT_DEFAULT: f32 = 26.0 / 16.0;

/// 阅读字号收敛到 12–28（手改越界值不落盘滞留）。
pub fn clamp_reading_font_size(size: u8) -> u8 {
    size.clamp(READING_FONT_SIZE_MIN, READING_FONT_SIZE_MAX)
}

/// 阅读行高比收敛到 1.2–2.2；非有限值回默认。
pub fn clamp_reading_line_height(line_height: f32) -> f32 {
    if line_height.is_finite() {
        line_height.clamp(READING_LINE_HEIGHT_MIN, READING_LINE_HEIGHT_MAX)
    } else {
        READING_LINE_HEIGHT_DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_preference_bounds_clamp() {
        assert_eq!(clamp_reading_font_size(1), READING_FONT_SIZE_MIN);
        assert_eq!(clamp_reading_font_size(99), READING_FONT_SIZE_MAX);
        assert_eq!(clamp_reading_font_size(16), 16);
        assert_eq!(clamp_reading_line_height(0.1), READING_LINE_HEIGHT_MIN);
        assert_eq!(clamp_reading_line_height(9.0), READING_LINE_HEIGHT_MAX);
        assert_eq!(
            clamp_reading_line_height(f32::NAN),
            READING_LINE_HEIGHT_DEFAULT
        );
    }
}

/// 单栏正文列宽档（原 app `preview::body_width` 迁入；配置枚举映射见 `aimio-config`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnWidth {
    Narrow,
    Standard,
    Wide,
    Full,
}

/// 窄档列宽（ArcMD narrow）。
pub const NARROW: f32 = 680.;
/// 标准档列宽（Quiet.md / ArcMD 主题默认 `page.width`）。
pub const STANDARD: f32 = 820.;
/// 较宽档列宽。
pub const WIDE: f32 = 1040.;

/// 单栏视图的正文列宽；`None` = 铺满可用宽度（全宽档）。
pub fn column_width(width: ColumnWidth) -> Option<f32> {
    match width {
        ColumnWidth::Narrow => Some(NARROW),
        ColumnWidth::Standard => Some(STANDARD),
        ColumnWidth::Wide => Some(WIDE),
        ColumnWidth::Full => None,
    }
}

/// 阅读区几何：正文列宽与页边空白（单一真源；原 app `workspace/reading_geometry.rs` 迁入）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReadingGeometry {
    /// 阅读 pane 的可用宽（已扣侧栏；分栏时是右栏宽）。
    pub pane: f32,
    /// 正文列宽。
    pub column: f32,
    /// 左右最小页边。
    pub margin: f32,
}

impl ReadingGeometry {
    /// 正文列两侧实际留白（左右对称；全宽/窄窗时正好为最小页边 24）：列宽上限生效时大于最小页边。
    /// 不为滚动条让位（滚动条 overlay 在容器右缘，不参与列居中）。
    pub fn side_space(self) -> f32 {
        ((self.pane - self.column) / 2.).max(self.margin)
    }
}

/// `capped` 为真时套正文列宽上限（单栏）；分栏不设上限，只保留最小页边。
/// `pane` 为可用宽；列与左右页边在整块 pane 内对称分配，不扣滚动条（owner 口径：左右数值一样）。
pub fn geometry(
    pane: f32,
    width: ColumnWidth,
    capped: bool,
    typo: &crate::render::typography::Typography,
) -> ReadingGeometry {
    let margin = typo.page.margin_x;
    let available = (pane - margin * 2.).max(1.);
    let column = match (capped, column_width(width)) {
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
mod geometry_tests {
    use super::*;
    use crate::render::typography::Typography;

    fn typo() -> Typography {
        Typography::from_reading(16, 1.625)
    }

    #[test]
    fn standard_column_is_capped_and_centered() {
        let geo = geometry(1400., ColumnWidth::Standard, true, &typo());
        assert_eq!(geo.column, STANDARD);
        // 左右对称：列在整块 pane 内居中，不扣滚动条（1400 - 820）/ 2 = 290。
        assert!((geo.side_space() - 290.).abs() < 0.01);
        assert!((2. * geo.side_space() + geo.column - geo.pane).abs() < 0.01);
    }

    #[test]
    fn narrow_wide_and_full_columns_follow_the_setting() {
        assert_eq!(
            geometry(1400., ColumnWidth::Narrow, true, &typo()).column,
            NARROW
        );
        assert_eq!(
            geometry(1400., ColumnWidth::Wide, true, &typo()).column,
            WIDE
        );
        // 全宽：左右各 24 页边相等，不为滚动条让位。
        let full = geometry(1400., ColumnWidth::Full, true, &typo());
        assert_eq!(full.column, 1352.);
        assert_eq!(full.side_space(), 24.);
        assert!((2. * full.side_space() + full.column - full.pane).abs() < 0.01);
    }

    #[test]
    fn narrow_pane_keeps_minimal_margins() {
        let geo = geometry(600., ColumnWidth::Standard, true, &typo());
        assert_eq!(geo.column, 552.);
        assert_eq!(geo.side_space(), 24.);
        assert!((2. * geo.side_space() + geo.column - geo.pane).abs() < 0.01);
    }

    #[test]
    fn split_pane_has_no_column_cap() {
        let geo = geometry(700., ColumnWidth::Standard, false, &typo());
        assert_eq!(geo.column, 652.);
        assert_eq!(geo.side_space(), 24.);
        assert!((2. * geo.side_space() + geo.column - geo.pane).abs() < 0.01);
    }

    #[test]
    fn pane_smaller_than_margins_clamps_to_one_pixel() {
        let geo = geometry(30., ColumnWidth::Standard, true, &typo());
        assert_eq!(geo.column, 1.);
        assert_eq!(geo.side_space(), 24.);
    }
}
