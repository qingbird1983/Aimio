//! 单栏正文列宽（Q-019 / Phase-6 W0）：四档像素的唯一真源。
//!
//! 口径对齐 ArcMD `columnWidth`：窄 680 / 标准 820 / 较宽 1040 / 全宽不设上限。像素只在这里出现——
//! 配置 crate 存枚举（零 UI），由本层换算，避免把界面尺寸塞进配置库。
//!
//! 只在**单栏视图**（预览 / 仅译文 / 仅原文）生效：分栏与逐段对照已经是两栏，
//! 各占半窗，再套列宽上限会在超宽屏上留大片空白并挤窄正文。

use aimio_config::BodyWidth;

/// 窄档列宽（ArcMD narrow）。
pub(crate) const NARROW: f32 = 680.;
/// 标准档列宽（Quiet.md / ArcMD 主题默认 `page.width`）。
pub(crate) const STANDARD: f32 = 820.;
/// 较宽档列宽。
pub(crate) const WIDE: f32 = 1040.;

/// 单栏视图的正文列宽；`None` = 铺满可用宽度（全宽档）。
pub(crate) fn column_width(width: BodyWidth) -> Option<f32> {
    match width {
        BodyWidth::Narrow => Some(NARROW),
        BodyWidth::Standard => Some(STANDARD),
        BodyWidth::Wide => Some(WIDE),
        BodyWidth::Full => None,
    }
}
