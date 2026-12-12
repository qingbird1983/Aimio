//! 单栏正文列宽（Q-019）：三档像素的唯一真源。
//!
//! 口径照参考项目 quiet-md 的 `PageWidth::max()`（`crates/core/src/store.rs:210-233`）：
//! 标准 820 / 较宽 1020 / 全宽不设上限。像素只在这里出现——配置 crate 存枚举（零 UI），
//! 由本层换算，避免把界面尺寸塞进配置库。
//!
//! 只在**单栏视图**（预览 / 仅译文 / 仅原文）生效：分栏与逐段对照已经是两栏，
//! 各占半窗，再套 820 会在超宽屏上留大片空白并挤窄正文。

use aimio_config::BodyWidth;

/// 标准档列宽（quiet-md 主题默认 `page.width`）。
pub(crate) const STANDARD: f32 = 820.;
/// 较宽档列宽。
pub(crate) const WIDE: f32 = 1020.;

/// 单栏视图的正文列宽；`None` = 铺满可用宽度（全宽档）。
pub(crate) fn column_width(width: BodyWidth) -> Option<f32> {
    match width {
        BodyWidth::Standard => Some(STANDARD),
        BodyWidth::Wide => Some(WIDE),
        BodyWidth::Full => None,
    }
}
