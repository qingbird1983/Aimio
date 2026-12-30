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

/// 侧栏导航行统一标准（自研侧栏树、设置页左导航与底部入口共用）：
/// 高亮左右各留 14、行高 30 内高亮 28(上下各 1)、内边距 8、圆角 `theme.radius_sm`;
/// 图标槽 = 字号 + 5(当前 18,可见墨迹约 13.5)、与文字间隔 4。
/// 主侧栏树行、底部设置入口与设置页返回共用。
pub(crate) const NAV_PAD_X: f32 = 14.;
pub(crate) const NAV_PAD_INNER: f32 = 8.;
pub(crate) const NAV_GAP: f32 = 4.;

/// 行类悬停 / 选中底色（唯一标准，见 `component-standards.md` §悬停）：
/// lit 0 = 透明，0<lit<0.75 = 悬停，≥0.75 = 选中（同时对齐 `row_fills`）。
/// 亮暗同口径；列表行、导航行、菜单行、弹层行共用这一套，不再按模块另定数值。
pub(crate) fn nav_fill(theme: &Theme, lit: f32) -> Color {
    let (hover, selected) = row_fills(theme);
    if lit <= 0.0 {
        theme.foreground.alpha(0.0)
    } else if lit < 0.75 {
        hover
    } else {
        selected
    }
}

/// 导航行图标外框边长 = 字号 + 5(当前 18,随系统字号缩放)。
///
/// cpui 图标在 24 网格里字形约占 18 格:外框 18 时可见墨迹约 13.5px、描边 1.5,
/// 观感对齐 Winc 导航图标(可见 12~15)。
pub(crate) fn nav_icon_slot(theme: &Theme) -> f32 {
    theme.font_size + 5.
}

/// 下拉/浮层小行圆角（6；介于 `theme.radius_sm` 4 与 `theme.radius` 8 之间，视觉精修口径）。
pub(crate) const RADIUS_ROW: f32 = 6.;

/// 图标尺寸两档(界面图标标准,见 `docs/design/ui/icon-system.md`):
/// 12 行内指示 / 16 按钮与行图标。
pub(crate) const ICON_SM: f32 = 12.;
pub(crate) const ICON_MD: f32 = 16.;

/// 解析配置中的工作区标识色（`#rrggbb`）；格式非法回退中性灰（未知色）。
pub(crate) fn workspace_color(hex: &str) -> Color {
    let rgb = hex
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6)
        .and_then(|digits| u32::from_str_radix(digits, 16).ok());
    Color::hex(rgb.unwrap_or(0x0073_7373))
}

/// 彩色首字母徽标上的墨色（白字；与 provider 品牌字块同口径）。
pub(crate) fn badge_ink() -> Color {
    Color::hex(0xffffff)
}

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
    // （弹簧 / 转场另由配置显式判断）。
    let motion = if reduce_motion { 0.0 } else { base.motion };
    let accent = base.accent;
    Theme {
        secondary: Color::hex(if dark { 0x2a2a2e } else { 0xf4f4f5 }),
        // 原版:控件 8、卡片 12、小控件与行内码 4(飞书行内码圆角 4)。
        radius_sm: 4.,
        radius: 8.,
        radius_lg: 12.,
        row_height: 30.,
        // 全局焦点环：所有原生/自绘 focusable 统一为 1px accent 蓝色发丝线（ADR-0022）。
        ring: accent,
        focus_ring_width: 1.0,
        motion,
        ..base
    }
}

/// 行类悬停与选中底色的唯一真源（列表/导航/菜单/弹层行/主页行共用）：
/// 悬停 = 前景低透明、选中 = 再深一档；亮暗各一档。
pub(crate) fn row_fills(theme: &Theme) -> (Color, Color) {
    let ink = theme.foreground;
    if theme.is_dark() {
        (ink.alpha(0.06), ink.alpha(0.10))
    } else {
        (ink.alpha(0.045), ink.alpha(0.072))
    }
}

/// 图片 lightbox 遮罩（比模态 scrim 更深，突出图片；亮暗同色）。
pub(crate) fn lightbox_scrim() -> Color {
    Color::hex(0x000000).alpha(0.78)
}

/// 图片 lightbox 覆盖层前景（关闭图标/缩放条/说明文字；亮暗同色）。
pub(crate) fn lightbox_fg() -> Color {
    Color::hex(0xffffff)
}

/// 查看器里 Mermaid 图表白底（亮暗主题一致，深色遮罩下清晰可读）。
pub(crate) fn lightbox_diagram_bg() -> Color {
    Color::hex(0xffffff)
}

/// 查看器顶部胶囊/底部工具条/旋转面板的深色玻璃底（图片放大到铺满窗口时仍压住并保住可读性）。
pub(crate) fn lightbox_panel() -> Color {
    Color::hex(0x000000).alpha(0.68)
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
    fn focus_ring_is_accent_hairline() {
        for dark in [false, true] {
            let theme = app_theme(dark, false);
            assert_eq!(theme.focus_ring_width, 1.0);
            assert_eq!(theme.ring, theme.accent);
        }
    }

    #[test]
    fn row_highlight_fills_share_one_source() {
        for dark in [false, true] {
            let theme = app_theme(dark, false);
            let (hover, selected) = row_fills(&theme);
            assert_eq!(nav_fill(&theme, 0.5), hover);
            assert_eq!(nav_fill(&theme, 1.0), selected);
            assert_eq!(nav_fill(&theme, 0.0).a, 0.0);
        }
    }

    #[test]
    fn reduce_motion_disables_theme_transitions() {
        assert_eq!(app_theme(false, true).motion, 0.);
        assert_eq!(app_theme(true, true).motion, 0.);
        assert!(app_theme(false, false).motion > 0.);
        assert!(app_theme(true, false).motion > 0.);
    }
}
