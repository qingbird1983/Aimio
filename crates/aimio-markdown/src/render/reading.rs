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
/// 竖向滚动条预留槽宽（cpui `GUTTER` = 条最宽 10 + 两侧 inset 2×2）；
/// 文档页滚动容器用 `scrollbar_gutter()` 始终预留，版面居中区与页边按 `pane - SCROLLBAR_GUTTER` 计算。
pub const SCROLLBAR_GUTTER: f32 = 14.;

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
    /// 正文列左侧留白（全宽/窄窗时正好为最小页边 24）：列宽上限生效时大于最小页边。
    /// 滚动槽在 `pane` 最右侧，不含在 `side_space` 内（列右到槽左也是此值）。
    pub fn side_space(self) -> f32 {
        ((self.pane - SCROLLBAR_GUTTER - self.column) / 2.).max(self.margin)
    }
}

/// `capped` 为真时套正文列宽上限（单栏）；分栏不设上限，只保留最小页边。
/// `pane` 为不带滚动条的可用宽；右侧先扣 [`SCROLLBAR_GUTTER`] 再分页边与列宽。
pub fn geometry(
    pane: f32,
    width: ColumnWidth,
    capped: bool,
    typo: &crate::render::typography::Typography,
) -> ReadingGeometry {
    let margin = typo.page.margin_x;
    let usable = (pane - SCROLLBAR_GUTTER).max(1.);
    let available = (usable - margin * 2.).max(1.);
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
        // 1400 - 14 滚动槽 = 1386；列居中后两侧各 283。
        assert!((geo.side_space() - 283.).abs() < 0.01);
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
        let full = geometry(1400., ColumnWidth::Full, true, &typo());
        assert_eq!(full.column, 1338.);
        assert_eq!(full.side_space(), 24.);
    }

    #[test]
    fn narrow_pane_keeps_minimal_margins() {
        let geo = geometry(600., ColumnWidth::Standard, true, &typo());
        assert_eq!(geo.column, 538.);
        assert_eq!(geo.side_space(), 24.);
    }

    #[test]
    fn split_pane_has_no_column_cap() {
        let geo = geometry(700., ColumnWidth::Standard, false, &typo());
        assert_eq!(geo.column, 638.);
        assert_eq!(geo.side_space(), 24.);
    }

    #[test]
    fn pane_smaller_than_margins_clamps_to_one_pixel() {
        let geo = geometry(30., ColumnWidth::Standard, true, &typo());
        assert_eq!(geo.column, 1.);
        assert_eq!(geo.side_space(), 24.);
    }
}
