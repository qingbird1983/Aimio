//! 应用层按钮族（P2 自研，替代 cpui `ui/button.rs` 的覆写与图标按钮视觉补丁）。
//!
//! - [`icon_button`]（24×24）与 [`toolbar_button`]（32×32）：圆形悬停气泡 + 自绘图标
//!   （[`crate::ui::icons`]）；Tab 聚焦、Enter/Space 激活、`Role::Button` + tooltip 名称/提示、
//!   焦点环；「更多」三点同盒自绘。
//! - [`sidebar_toggle_button`]：32×32 自绘侧栏开关（两态共用圆心）。
//!
//! 常规文字按钮继续用官方 `ui.button(...)` 默认外观（不在本模块）。

use std::fmt::Display;
use std::ops::Deref;

use cpui::accesskit::Role;
use cpui::{Color, IconName, Key, Painter, Rect, Response, Ui};

use crate::ui::icons;
use crate::ui::tokens::nav_icon_slot;

const ACTIVATE: &[Key] = &[Key::Enter, Key::Space];
const SMALL_BOX: f32 = 24.0;
const TOOLBAR_BOX: f32 = 32.0;
/// 图标按钮的 ghost 悬停/按压气泡透明度（沿用原 `ui/button.rs` 补丁口径）。
const HOVER_ALPHA: f32 = 0.06;
const PRESSED_ALPHA: f32 = 0.10;

/// 自研按钮的返回：`Deref<Target = Response>` 供锚定菜单/布局，`clicked()` 同时包含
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

/// 图标按钮（24×24，small 档图标尺寸 = 小字号 + 2）。
pub(crate) fn icon_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    tooltip: impl Display,
) -> ButtonResponse {
    let icon_size = ui.theme().font_size_sm + 2.0;
    icon_button_in(ui, icon, SMALL_BOX, icon_size, tooltip, true)
}

/// 主工具条图标按钮（32×32，图标外框随字号 = 字号 + 5）；`enabled=false` 时淡显冻结。
pub(crate) fn toolbar_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    tooltip: impl Display,
    enabled: bool,
) -> ButtonResponse {
    let icon_size = nav_icon_slot(&ui.theme());
    icon_button_in(ui, icon, TOOLBAR_BOX, icon_size, tooltip, enabled)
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
    let scale = ui.scale_factor();
    let mut canvas = ui.canvas(box_size, box_size).rounded(box_size / 2.0);
    if enabled {
        canvas = canvas.focusable().keys(ACTIVATE);
    }
    let response = canvas
        .aria_role(Role::Button)
        .aria_label(tooltip.as_str())
        .paint(move |p| {
            let (w, h) = p.size();
            let hovered = enabled && p.response().hovered();
            let pressed = enabled && p.response().pressed();
            let alpha = if pressed {
                PRESSED_ALPHA
            } else if hovered {
                HOVER_ALPHA
            } else {
                0.0
            };
            if alpha > 0.0 {
                p.rounded(
                    Rect::new(0.0, 0.0, w, h),
                    w / 2.0,
                    theme.foreground.alpha(alpha),
                );
            }
            let ink = if !enabled {
                theme.muted_foreground.alpha(theme.disabled_opacity)
            } else if hovered || pressed {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            if icon == IconName::More {
                paint_more(p, w, h, icon_size, ink);
            } else {
                icons::paint(
                    p,
                    icon,
                    Rect::new(
                        (w - icon_size) / 2.0,
                        (h - icon_size) / 2.0,
                        icon_size,
                        icon_size,
                    ),
                    ink,
                    scale,
                );
            }
        });
    ui.tooltip(&response, tooltip.as_str());
    finish(response, ui, enabled)
}

/// 「更多」三点：官方 More 在 13~15px 图标下点半径不足 1px，这里按盒尺寸自绘
/// （24 网格 x = 5/12/19、半径 1.5，半径下限 1.1）。
fn paint_more(p: &mut Painter<'_>, w: f32, h: f32, icon_size: f32, ink: Color) {
    let (cx, cy) = (w / 2.0, h / 2.0);
    let gap = icon_size * 7.0 / 24.0;
    let radius = (icon_size * 1.5 / 24.0).max(1.1);
    for dx in [-gap, 0.0, gap] {
        p.rounded(
            Rect::new(cx + dx - radius, cy - radius, radius * 2.0, radius * 2.0),
            radius,
            ink,
        );
    }
}

/// 侧栏开关按钮（32×32）：圆角框 + 竖线 + 方向三角，两态共用框/竖线/圆心。
pub(crate) fn sidebar_toggle_button(
    ui: &mut Ui<'_>,
    collapsed: bool,
    tooltip: impl Display,
) -> ButtonResponse {
    let tooltip = tooltip.to_string();
    let theme = ui.theme();
    let response = ui
        .canvas(TOOLBAR_BOX, TOOLBAR_BOX)
        .rounded(TOOLBAR_BOX / 2.0)
        .focusable()
        .keys(ACTIVATE)
        .aria_role(Role::Button)
        .aria_label(tooltip.as_str())
        .paint(move |p| {
            let (w, h) = p.size();
            let hovered = p.response().hovered();
            let pressed = p.response().pressed();
            let alpha = if pressed {
                PRESSED_ALPHA
            } else if hovered {
                HOVER_ALPHA
            } else {
                0.0
            };
            if alpha > 0.0 {
                p.rounded(
                    Rect::new(0.0, 0.0, w, h),
                    w / 2.0,
                    theme.foreground.alpha(alpha),
                );
            }
            let color = if hovered || pressed {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            paint_sidebar_toggle(p, collapsed, color);
        });
    ui.tooltip(&response, tooltip.as_str());
    finish(response, ui, true)
}

/// 侧栏开关图标：圆角矩形框 + 框内左侧竖线 + 方向三角（24 网格，外框随机型字号 + 5）。
fn paint_sidebar_toggle(p: &mut Painter<'_>, collapsed: bool, color: Color) {
    let (w, h) = p.size();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let u = nav_icon_slot(p.theme()) / 24.0;
    let at = |x: f32, y: f32| (cx + (x - 12.0) * u, cy + (y - 12.0) * u);
    let half = 9.0 * u;
    let radius = 2.0 * u;
    let (l, t, r, b) = (cx - half, cy - half, cx + half, cy + half);
    let mut outline = cpui::Path::new();
    outline
        .move_to(l + radius, t)
        .line_to(r - radius, t)
        .quad_to(r, t, r, t + radius)
        .line_to(r, b - radius)
        .quad_to(r, b, r - radius, b)
        .line_to(l + radius, b)
        .quad_to(l, b, l, b - radius)
        .line_to(l, t + radius)
        .quad_to(l, t, l + radius, t)
        .close();
    p.stroke_path(
        &outline,
        cpui::StrokeStyle::new(1.25)
            .cap(cpui::LineCap::Round)
            .join(cpui::LineJoin::Round),
        color,
    );
    // 框内左侧竖线（侧栏边界，x = 9/24）；两态不动。
    let (sx, sy0) = at(9.0, 3.0);
    let (_, sy1) = at(9.0, 21.0);
    p.line((sx, sy0), (sx, sy1), 1.25, color);
    // 三角：展开朝左（尖 12.5 / 底 16.5），收起朝右（尖 17.5 / 底 13.5）。
    let (tip_x, base_x) = if collapsed {
        (17.5, 13.5)
    } else {
        (12.5, 16.5)
    };
    let (tx, ty) = at(tip_x, 12.0);
    let (bx, by0) = at(base_x, 8.0);
    let (_, by1) = at(base_x, 16.0);
    let mut arrow = cpui::Path::new();
    arrow
        .move_to(bx, by0)
        .line_to(tx, ty)
        .line_to(bx, by1)
        .close();
    p.fill_path(&arrow, cpui::FillRule::NonZero, color);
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
}
