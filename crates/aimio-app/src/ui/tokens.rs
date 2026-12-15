//! 界面 design token:唯一视觉真源(standards/10 §2)。
//!
//! 颜色 / 圆角 / 行高继承 cpui 主题(shadcn-zinc 同源,与 gpui-kit 默认主题一致),
//! 这里只写原版 Aimio 的差异项与间距刻度。页面与组件**只许**从这里取裸值;
//! 文档阅读区配色仍由 [`crate::preview::document_theme`] 负责(飞书主题)。

use cpui::{Color, Theme};

/// 间距刻度:4 / 8 / 12 / 16(页面 24 见设置页常量,卡片行 12~16,控件间 4~8)。
pub(crate) const SPACE_1: f32 = 4.;
pub(crate) const SPACE_2: f32 = 8.;
pub(crate) const SPACE_3: f32 = 12.;
pub(crate) const SPACE_4: f32 = 16.;

/// 侧栏工作区行 / 树高亮选中胶囊圆角(原版 9;卡片走 `theme.radius_lg` = 12)。
pub(crate) const RADIUS_ITEM: f32 = 9.;

/// 图标尺寸两档(界面图标标准,见 `docs/design/ui/icon-system.md`):
/// 12 行内指示 / 16 按钮与行图标。
pub(crate) const ICON_SM: f32 = 12.;
pub(crate) const ICON_MD: f32 = 16.;

/// 设置页左导航列宽(原版与文档侧栏同构:SIDEBAR_WIDTH = 280)。
pub(crate) const SETTINGS_NAV_WIDTH: f32 = 280.;

/// 设置内容列(原版 settings_widgets:最大宽 720,水平居中,内边距 24/40/60)。
pub(crate) const SETTINGS_CONTENT_WIDTH: f32 = 720.;
pub(crate) const SETTINGS_PAD_X: f32 = 24.;
pub(crate) const SETTINGS_PAD_TOP: f32 = 40.;
pub(crate) const SETTINGS_PAD_BOTTOM: f32 = 60.;

/// 设置卡片 / 行(原版:圆角 16,行内边距 18/17,行最小高 62)。
pub(crate) const SETTINGS_CARD_RADIUS: f32 = 16.;
pub(crate) const SETTINGS_ROW_PAD_X: f32 = 18.;
pub(crate) const SETTINGS_ROW_PAD_Y: f32 = 17.;
pub(crate) const SETTINGS_ROW_MIN_H: f32 = 62.;

/// 配置主题 → cpui 外观；System 跟随系统并在系统切换时自动重选两套主题。
pub(crate) fn appearance(theme: aimio_config::Theme) -> cpui::Appearance {
    match theme {
        aimio_config::Theme::System => cpui::Appearance::System,
        aimio_config::Theme::Light => cpui::Appearance::Light,
        aimio_config::Theme::Dark => cpui::Appearance::Dark,
    }
}

/// 应用主题:cpui 亮 / 暗基底 + 原版差异项。
///
/// 差异:次按钮与胶囊底色浅一档(zinc-100)、控件 8 / 小控件 6 / 卡片 12 圆角、
/// 列表与侧栏行高 30。主色沿用 cpui(shadcn blue-600 亮 / blue-500 暗)。
pub(crate) fn app_theme(dark: bool, reduce_motion: bool) -> Theme {
    let base = if dark { Theme::dark() } else { Theme::light() };
    // 界面字号统一到 13(plinth 的 UI 基准;cpui 在 Windows 默认 14)。系统字号缩放仍保留,
    // 小字/标题/控制高度按比例跟着走。文档正文用 document_theme,不受这里影响。
    let base = base.with_font_size(13.0);
    // reduce_motion 走 theme.motion = 0：cpui 内建动画与本仓时长类预设都直接到终态
    // （弹簧 / Presence / 转场另由配置显式判断）。
    let motion = if reduce_motion { 0.0 } else { base.motion };
    Theme {
        secondary: Color::hex(if dark { 0x2a2a2e } else { 0xf4f4f5 }),
        // 原版:控件 8、卡片 12、小控件与行内码 4(飞书行内码圆角 4)。
        radius_sm: 4.,
        radius: 8.,
        radius_lg: 12.,
        row_height: 30.,
        motion,
        ..base
    }
}

/// 侧栏 / 设置导航行的悬停与选中底色(原版 `hover_fills` 口径)。
///
/// 用前景色低透明度叠加:侧栏底板本身就是 `muted`,再叠 `secondary` 或 `muted`
/// 与背景同色,行高亮会看不见——这是 `Style::item` 与自绘行共用的唯一取色处。
/// 页面主标题：比正文前景再深一档（亮色更黑、暗色更亮）。
///
/// 正文与说明文字仍用 `foreground` / `muted_foreground`；只有页面级主标题（设置页标题、
/// 空态标题、面包屑当前项）取这一档。
pub(crate) fn heading_color(theme: &Theme) -> Color {
    let toward = if theme.is_dark() {
        Color::hex(0xffffff)
    } else {
        Color::hex(0x000000)
    };
    theme.foreground.mix(toward, 0.75)
}

pub(crate) fn row_fills(theme: &Theme) -> (Color, Color) {
    let ink = theme.foreground;
    if theme.is_dark() {
        (ink.alpha(0.06), ink.alpha(0.10))
    } else {
        (ink.alpha(0.045), ink.alpha(0.072))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_theme_maps_to_cpui_appearance() {
        assert_eq!(
            appearance(aimio_config::Theme::System),
            cpui::Appearance::System
        );
        assert_eq!(
            appearance(aimio_config::Theme::Light),
            cpui::Appearance::Light
        );
        assert_eq!(
            appearance(aimio_config::Theme::Dark),
            cpui::Appearance::Dark
        );
    }

    #[test]
    fn heading_is_one_step_deeper_than_body_text() {
        let light = app_theme(false, false);
        assert!(heading_color(&light).r < light.foreground.r);
        let dark = app_theme(true, false);
        assert!(heading_color(&dark).r > dark.foreground.r);
    }

    #[test]
    fn reduce_motion_disables_theme_transitions() {
        assert_eq!(app_theme(false, true).motion, 0.);
        assert_eq!(app_theme(true, true).motion, 0.);
        assert!(app_theme(false, false).motion > 0.);
        assert!(app_theme(true, false).motion > 0.);
    }
}
