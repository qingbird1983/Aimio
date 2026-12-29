//! 应用层按钮封装（Q-197 A1 / Q-235 三态色板收口）：
//! - 常规图标按钮委托官方 `ui.button`（ghost small 24 / medium 32）。
//! - 图标按钮族全部自绘盒（`icon_button` 24 / `toolbar_button` 32 / 锁 / 侧栏开关 / 刷新）：
//!   悬停/按压前景 6%/10% 叠加，图标墨色三态（静息浅灰 → 悬停前景）由
//!   [`crate::ui::button_glyphs::button_ink`] 在绘制闭包内取 `p.response().hovered()` 完成——
//!   cpui 容器 `.hover()` 改不了图标色，调用处禁止散写该分支（icon-system §2）。
//! - 官方图标达不到精修要求的自绘字形（More 三点 / 锁两态 / 侧栏开关 / 刷新）与
//!   墨色公式在 [`crate::ui::button_glyphs`]（白名单唯一实现，icon-system §3.2）。
//!
//! 自绘按钮 = `ui.canvas` + `.focusable().keys(&[Enter, Space]).rounded(半径)`
//! + `.aria_role(Button).aria_label(...)` + `p.response().hovered()/pressed()`
//! + `ui.key_pressed_on` + `ui.tooltip`。

use std::fmt::Display;
use std::ops::Deref;

use cpui::accesskit::Role;
use cpui::{IconName, Key, Rect, Response, Ui};

use crate::ui::button_glyphs::{
    ACTIVE_BG, HOVER_BG, button_ink, paint_lock, paint_more, paint_refresh, paint_sidebar_toggle,
};
use crate::ui::tokens::nav_icon_slot;

const ACTIVATE: &[Key] = &[Key::Enter, Key::Space];
const SMALL_BOX: f32 = 24.0;
const TOOLBAR_BOX: f32 = 32.0;

/// 自绘按钮的返回：`Deref<Target = Response>` 供锚定菜单/布局，`clicked()` 同时包含
/// 指针点击与聚焦后的 Enter/Space 键盘激活。
pub(crate) struct ButtonResponse {
    response: Response,
    activated: bool,
}

impl ButtonResponse {
    pub(crate) fn clicked(&self) -> bool {
        self.activated
    }
}

impl Deref for ButtonResponse {
    type Target = Response;

    fn deref(&self) -> &Response {
        &self.response
    }
}

fn finish(response: Response, ui: &mut Ui<'_>, enabled: bool) -> ButtonResponse {
    let keyboard = enabled
        && response.focused()
        && (ui.key_pressed_on(&response, Key::Enter) || ui.key_pressed_on(&response, Key::Space));
    ButtonResponse {
        activated: enabled && (response.clicked() || keyboard),
        response,
    }
}

/// 刷新图标按钮（24×24 small 盒，Q-234）：与 `icon_button` 同盒同悬停；
/// `spin` 0..1 让自绘 Refresh 图标绕中心转一圈（静止为 1/0，形状即官方 Refresh）。
pub(crate) fn refresh_button(ui: &mut Ui<'_>, tooltip: impl Display, spin: f32) -> ButtonResponse {
    let tooltip = tooltip.to_string();
    let theme = ui.theme();
    let icon_size = theme.font_size_sm + 2.0;
    let hover_bg = theme.foreground.alpha(HOVER_BG);
    let active_bg = theme.foreground.alpha(ACTIVE_BG);
    let response = ui
        .row()
        .w(SMALL_BOX)
        .h(SMALL_BOX)
        .rounded(theme.radius)
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .children_with_response(|ui| {
            ui.canvas(SMALL_BOX, SMALL_BOX)
                .focusable()
                .keys(ACTIVATE)
                .rounded(theme.radius)
                .aria_role(Role::Button)
                .aria_label(tooltip.as_str())
                .paint(move |p| {
                    let ink = button_ink(p.theme(), p.response().hovered(), true);
                    paint_refresh(p, spin, ink, icon_size)
                })
        })
        .0;
    ui.tooltip(&response, tooltip.as_str());
    finish(response, ui, true)
}

/// 图标按钮（24×24，small 档）。
pub(crate) fn icon_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    tooltip: impl Display,
) -> ButtonResponse {
    let icon_size = ui.theme().font_size_sm + 2.0;
    icon_button_in(ui, icon, SMALL_BOX, icon_size, tooltip, true)
}

/// 主工具条图标按钮（32×32，medium 档）；`enabled=false` 时禁用。
///
/// 与 `sidebar_toggle_button` 共用同一自绘盒（32×32、悬停/按压前景 6%/10% 叠加）；
/// 官方 ghost 的悬停色是 `muted`，在侧栏（本身就是 muted 底）与顶栏上不可见（icon-system §2）。
pub(crate) fn toolbar_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    tooltip: impl Display,
    enabled: bool,
) -> ButtonResponse {
    let icon_size = nav_icon_slot(&ui.theme());
    icon_button_in(ui, icon, TOOLBAR_BOX, icon_size, tooltip, enabled)
}

/// 锁切换按钮（32×32）：自绘锁体 + 锁梁，锁住/解锁两态同尺寸同基线
/// （官方 `Lock`/`Unlock` 两态图标大小不一致）；悬停/按压底色与按钮族统一（前景叠加）。
pub(crate) fn lock_button(ui: &mut Ui<'_>, locked: bool, tooltip: impl Display) -> ButtonResponse {
    let tooltip = tooltip.to_string();
    let theme = ui.theme();
    // 图标外框随工具条档（字号 + 5，与相邻翻译图标同级；Q-236：原小字号 + 2 明显偏小）。
    let icon_size = nav_icon_slot(&ui.theme());
    let hover_bg = theme.foreground.alpha(HOVER_BG);
    let active_bg = theme.foreground.alpha(ACTIVE_BG);
    let response = ui
        .row()
        .w(TOOLBAR_BOX)
        .h(TOOLBAR_BOX)
        .rounded(theme.radius)
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .children_with_response(|ui| {
            ui.canvas(TOOLBAR_BOX, TOOLBAR_BOX)
                .focusable()
                .keys(ACTIVATE)
                .rounded(theme.radius)
                .aria_role(Role::Button)
                .aria_label(tooltip.as_str())
                .paint(move |p| {
                    let ink = button_ink(p.theme(), p.response().hovered(), true);
                    paint_lock(p, locked, ink, icon_size)
                })
        })
        .0;
    ui.tooltip(&response, tooltip.as_str());
    finish(response, ui, true)
}

/// 侧栏开关按钮（32×32）：圆角框 + 竖线 + 方向三角，两态共用圆心（官方两态图标中心不齐）。
pub(crate) fn sidebar_toggle_button(
    ui: &mut Ui<'_>,
    collapsed: bool,
    tooltip: impl Display,
) -> ButtonResponse {
    let tooltip = tooltip.to_string();
    let theme = ui.theme();
    let hover_bg = theme.foreground.alpha(HOVER_BG);
    let active_bg = theme.foreground.alpha(ACTIVE_BG);
    let response = ui
        .row()
        .w(TOOLBAR_BOX)
        .h(TOOLBAR_BOX)
        .rounded(theme.radius)
        // 侧栏底色本身就是 muted，官方 ghost 的 bg(muted) 会不可见；沿用原精修透明度叠加。
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(active_bg))
        .children_with_response(|ui| {
            ui.canvas(TOOLBAR_BOX, TOOLBAR_BOX)
                .focusable()
                .keys(ACTIVATE)
                .rounded(theme.radius)
                .aria_role(Role::Button)
                .aria_label(tooltip.as_str())
                .paint(move |p| {
                    let ink = button_ink(p.theme(), p.response().hovered(), true);
                    paint_sidebar_toggle(p, collapsed, ink);
                })
        })
        .0;
    ui.tooltip(&response, tooltip.as_str());
    finish(response, ui, true)
}

fn icon_button_in(
    ui: &mut Ui<'_>,
    icon: IconName,
    box_size: f32,
    icon_size: f32,
    tooltip: impl Display,
    enabled: bool,
) -> ButtonResponse {
    let tooltip = tooltip.to_string();
    let theme = ui.theme();
    let hover_bg = theme.foreground.alpha(HOVER_BG);
    let active_bg = theme.foreground.alpha(ACTIVE_BG);
    let response = ui
        .row()
        .w(box_size)
        .h(box_size)
        .rounded(theme.radius)
        .hover(move |style| if enabled { style.bg(hover_bg) } else { style })
        .active(move |style| if enabled { style.bg(active_bg) } else { style })
        .children_with_response(|ui| {
            let mut canvas = ui
                .canvas(box_size, box_size)
                .rounded(theme.radius)
                .aria_role(Role::Button)
                .aria_label(tooltip.as_str());
            if enabled {
                canvas = canvas.focusable().keys(ACTIVATE);
            }
            canvas.paint(move |p| {
                let ink = button_ink(p.theme(), p.response().hovered(), enabled);
                if icon == IconName::More {
                    paint_more(p, box_size, box_size, icon_size, ink);
                } else {
                    p.icon(
                        icon,
                        Rect::new(
                            (box_size - icon_size) / 2.0,
                            (box_size - icon_size) / 2.0,
                            icon_size,
                            icon_size,
                        ),
                        ink,
                    );
                }
            })
        })
        .0;
    ui.tooltip(&response, tooltip.as_str());
    finish(response, ui, enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::App;
    use cpui_test::{Harness, Role as TestRole, Setup};

    struct Buttons {
        clicks: u32,
        frozen_clicks: u32,
    }

    impl App for Buttons {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.row().children(|ui| {
                if icon_button(ui, IconName::Close, "Close").clicked() {
                    self.clicks += 1;
                }
                if toolbar_button(ui, IconName::Plus, "New", true).clicked() {
                    self.clicks += 1;
                }
                if toolbar_button(ui, IconName::Globe, "Frozen", false).clicked() {
                    self.frozen_clicks += 1;
                }
                if sidebar_toggle_button(ui, false, "Toggle sidebar").clicked() {
                    self.clicks += 1;
                }
                if icon_button(ui, IconName::More, "More").clicked() {
                    self.clicks += 1;
                }
            });
        }
    }

    #[test]
    fn buttons_expose_names_and_activate_by_click_and_keyboard() {
        let mut harness = Harness::with(
            Setup::new().size(420, 80),
            Buttons {
                clicks: 0,
                frozen_clicks: 0,
            },
        );
        harness.settle();
        harness.get(TestRole::Button, "Close");
        harness.get(TestRole::Button, "New");
        harness.get(TestRole::Button, "Frozen");
        harness.get(TestRole::Button, "Toggle sidebar");
        harness.get(TestRole::Button, "More");

        harness.click(TestRole::Button, "Close");
        harness.settle();
        assert_eq!(harness.app.clicks, 1, "pointer click activates");

        // Tab 到第二个图标按钮并用 Enter 激活。
        harness.key(Key::Tab);
        harness.settle();
        harness.key(Key::Enter);
        harness.settle();
        assert_eq!(harness.app.clicks, 2, "Enter activates the focused button");

        harness.key(Key::Tab);
        harness.settle();
        harness.key(Key::Space);
        harness.settle();
        assert_eq!(harness.app.clicks, 3, "Space activates the focused button");

        harness.click(TestRole::Button, "Frozen");
        harness.settle();
        assert_eq!(
            harness.app.frozen_clicks, 0,
            "disabled button ignores clicks"
        );
    }

    /// 侧栏开关两态自绘图标共用圆心（官方两态图标中心不齐才自绘）。
    #[test]
    fn sidebar_toggle_states_share_the_same_center() {
        struct Toggle(bool);
        impl App for Toggle {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                sidebar_toggle_button(ui, self.0, "Toggle sidebar");
            }
        }
        let ink_box = |collapsed: bool| -> (f32, f32, f32, f32) {
            let mut harness =
                Harness::with(Setup::new().size(60, 60).scale(2.0), Toggle(collapsed));
            harness.settle();
            let snapshot = harness.snapshot();
            let bg = snapshot.pixels[0] & 0x00ff_ffff;
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::MAX, 0.0f32, f32::MAX, 0.0f32);
            let (w, h) = (snapshot.width as usize, snapshot.height as usize);
            for y in 0..h {
                for x in 0..w {
                    if snapshot.pixels[y * w + x] & 0x00ff_ffff != bg {
                        let (x, y) = (x as f32, y as f32);
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
            assert!(max_x > min_x && max_y > min_y, "toggle paints ink");
            (min_x, max_x, min_y, max_y)
        };
        let (open, closed) = (ink_box(false), ink_box(true));
        // 外框 16×16 正方（Q-236；宽高相等，容差计描边圆角）。
        assert!(
            ((open.1 - open.0) - (open.3 - open.2)).abs() <= 1.0,
            "toggle frame should be square: {open:?}"
        );
        // 两态共用圆心。
        let center = |b: (f32, f32, f32, f32)| ((b.0 + b.1) / 2., (b.2 + b.3) / 2.);
        let (open, closed) = (center(open), center(closed));
        assert!(
            (open.0 - closed.0).abs() <= 3.0,
            "x center {open:?} vs {closed:?}"
        );
        assert!(
            (open.1 - closed.1).abs() <= 3.0,
            "y center {open:?} vs {closed:?}"
        );
    }

    /// 锁住/解锁两态自绘图标外接墨迹宽高一致（官方 Lock/Unlock 两态大小不一才自绘）。
    #[test]
    fn lock_states_share_the_same_icon_size() {
        struct Lock(bool);
        impl App for Lock {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                lock_button(ui, self.0, "Lock");
            }
        }
        let ink_size = |locked: bool| -> (f32, f32) {
            let mut harness = Harness::with(Setup::new().size(60, 60), Lock(locked));
            harness.settle();
            let snapshot = harness.snapshot();
            let bg = snapshot.pixels[0] & 0x00ff_ffff;
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::MAX, 0.0f32, f32::MAX, 0.0f32);
            let (w, h) = (snapshot.width as usize, snapshot.height as usize);
            for y in 0..h {
                for x in 0..w {
                    if snapshot.pixels[y * w + x] & 0x00ff_ffff != bg {
                        let (x, y) = (x as f32, y as f32);
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
            assert!(max_x > min_x && max_y > min_y, "lock paints ink");
            (max_x - min_x, max_y - min_y)
        };
        let (locked, unlocked) = (ink_size(true), ink_size(false));
        assert!(
            (locked.0 - unlocked.0).abs() <= 1.5 && (locked.1 - unlocked.1).abs() <= 1.5,
            "lock/unlock icon sizes differ: locked={locked:?} unlocked={unlocked:?}"
        );
    }

    /// 快照里最深的墨色（非背景像素中 RGB 亮度最小者）：light 主题下图标笔画纯色
    /// 随抗锯齿边缘变浅，最暗像素即图标墨色。
    fn darkest_ink<A: App>(harness: &Harness<A>) -> [u8; 3] {
        let snapshot = harness.snapshot();
        let bg = snapshot.pixels[0] & 0x00ff_ffff;
        let (mut best, mut best_lum) = ([255u8, 255, 255], i32::MAX);
        for &pixel in &snapshot.pixels {
            let rgb = pixel & 0x00ff_ffff;
            if rgb == bg {
                continue;
            }
            let ink = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
            let lum = ink.iter().map(|&c| c as i32).sum::<i32>();
            if lum < best_lum {
                best_lum = lum;
                best = ink;
            }
        }
        best
    }

    /// 按钮族三态（icon-system §2）：静息浅灰，悬停图标随底色一起加深；禁用悬停不变。
    #[test]
    fn icon_button_ink_darkens_on_hover_only_when_enabled() {
        struct Two;
        impl App for Two {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                ui.row().children(|ui| {
                    toolbar_button(ui, IconName::Plus, "New", true);
                    toolbar_button(ui, IconName::Globe, "Frozen", false);
                });
            }
        }
        let mut harness = Harness::with(
            Setup::new()
                .size(120, 60)
                .scale(2.0)
                .theme(crate::theme(false)),
            Two,
        );
        harness.settle();
        let rest = darkest_ink(&harness);
        let lum = |ink: [u8; 3]| ink.iter().map(|&c| c as i32).sum::<i32>();
        assert!(
            lum(rest) < 3 * 200,
            "at rest the icon ink is muted (light gray): {rest:?}"
        );
        harness.hover(TestRole::Button, "New");
        harness.settle();
        let hovered = darkest_ink(&harness);
        assert!(
            lum(hovered) < lum(rest) - 60,
            "hover darkens icon and background together: {rest:?} -> {hovered:?}"
        );
        harness.hover(TestRole::Button, "Frozen");
        harness.settle();
        let frozen = darkest_ink(&harness);
        assert_eq!(
            lum(frozen),
            lum(rest),
            "a disabled button keeps its ink on hover"
        );
    }
}
