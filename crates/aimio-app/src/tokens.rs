//! 界面 design token:唯一视觉真源(standards/10 §2)。
//!
//! 颜色 / 圆角 / 行高继承 cpui 主题(shadcn-zinc 同源,与 gpui-kit 默认主题一致),
//! 这里只写原版 Aimio 的差异项与间距刻度。页面与组件**只许**从这里取裸值;
//! 文档阅读区配色仍由 [`crate::document_theme`] 负责(飞书主题)。

use cpui::{Color, Theme};

/// 间距刻度:4 / 8 / 12 / 16 / 24(页面 24,卡片行 12~16,控件间 4~8)。
pub(crate) const SPACE_1: f32 = 4.;
pub(crate) const SPACE_2: f32 = 8.;
pub(crate) const SPACE_3: f32 = 12.;
pub(crate) const SPACE_4: f32 = 16.;
pub(crate) const SPACE_6: f32 = 24.;

/// 侧栏工作区行 / 树高亮选中胶囊圆角(原版 9;卡片走 `theme.radius_lg` = 12)。
pub(crate) const RADIUS_ITEM: f32 = 9.;

/// 设置页左导航列宽(原版约 200)。
pub(crate) const SETTINGS_NAV_WIDTH: f32 = 200.;

/// 应用主题:cpui 亮 / 暗基底 + 原版差异项。
///
/// 差异:次按钮与胶囊底色浅一档(zinc-100)、控件 8 / 小控件 6 / 卡片 12 圆角、
/// 列表与侧栏行高 30。主色沿用 cpui(shadcn blue-600 亮 / blue-500 暗)。
pub(crate) fn app_theme(dark: bool) -> Theme {
    let base = if dark { Theme::dark() } else { Theme::light() };
    Theme {
        secondary: Color::hex(if dark { 0x2a2a2e } else { 0xf4f4f5 }),
        // 原版:控件 8、卡片 12、小控件与行内码 4(飞书行内码圆角 4)。
        radius_sm: 4.,
        radius: 8.,
        radius_lg: 12.,
        row_height: 30.,
        ..base
    }
}
