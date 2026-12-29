//! 应用层按钮封装（Q-197 A1）：
//! - 常规图标按钮委托官方 `ui.button`（ghost small 24 / medium 32）。
//! - 官方图标达不到现有精修要求的两处保留自绘，但按官方 `widgets.md` §5 语法写：
//!   「更多」三点（官方 More 在 13~15px 下点太小几乎不可见）；
//!   侧栏开关（官方 `Sidebar`/`SidebarCollapsed` 两态图标中心不对齐，自绘共用圆心）。
//!
//! 自绘按钮 = `ui.canvas` + `.focusable().keys(&[Enter, Space]).rounded(半径)`
//! + `.aria_role(Button).aria_label(...)` + `p.response().hovered()/pressed()`
//! + `ui.key_pressed_on` + `ui.tooltip`。

use std::fmt::Display;
use std::ops::Deref;

use cpui::accesskit::Role;
use cpui::{Color, IconName, Key, Painter, Rect, Response, Ui};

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
    let ink = theme.foreground;
    let hover_bg = theme.foreground.alpha(0.06);
    let active_bg = theme.foreground.alpha(0.10);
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
                .paint(move |p| paint_refresh(p, spin, ink, icon_size))
        })
        .0;
    ui.tooltip(&response, tooltip.as_str());
    finish(response, ui, true)
}

/// 自绘刷新图标（24 网格同官方 Refresh：315° 圆弧 + 箭头），按 `spin`×2π 绕中心旋转。
fn paint_refresh(p: &mut Painter<'_>, spin: f32, color: Color, icon_size: f32) {
    let (w, h) = p.size();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let u = icon_size / 24.0;
    let angle = spin.clamp(0., 1.) * std::f32::consts::TAU;
    let (sin, cos) = angle.sin_cos();
    let at = |x: f32, y: f32| {
        let (dx, dy) = (x - 12.0, y - 12.0);
        (
            cx + (dx * cos - dy * sin) * u,
            cy + (dx * sin + dy * cos) * u,
        )
    };
    let width = (2.0 * u).max(1.1);
    let style = cpui::StrokeStyle::new(width)
        .cap(cpui::LineCap::Round)
        .join(cpui::LineJoin::Round);
    // 315° 弧随角度整体平移起止角（0 指向右，y 向下，角度增大为顺时针）。
    let mut arc = cpui::Path::new();
    arc.arc((cx, cy), 8.0 * u, angle, angle + 315.0_f32.to_radians());
    p.stroke_path(&arc, style, color);
    // 箭头（官方 Refresh 坐标旋转后）：(17.657,6.343)→(20,8.4)→(20,4.036)，(20,8.4)→(15.636,8.4)。
    let (x1, y1) = at(17.657, 6.343);
    let (x2, y2) = at(20.0, 8.4);
    let (x3, y3) = at(20.0, 4.036);
    let (x4, y4) = at(15.636, 8.4);
    let mut head = cpui::Path::new();
    head.move_to(x1, y1).line_to(x2, y2).line_to(x3, y3);
    p.stroke_path(&head, style, color);
    p.line((x2, y2), (x4, y4), width, color);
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
/// （官方 `Lock`/`Unlock` 两态图标大小不一致）；悬停/焦点走官方容器与圆角。
pub(crate) fn lock_button(ui: &mut Ui<'_>, locked: bool, tooltip: impl Display) -> ButtonResponse {
    let tooltip = tooltip.to_string();
    let theme = ui.theme();
    let icon_size = theme.font_size + 2.0;
    let response = ui
        .row()
        .w(TOOLBAR_BOX)
        .h(TOOLBAR_BOX)
        .rounded(theme.radius)
        .hover(|style| style.bg(theme.muted))
        .active(|style| style.bg(theme.muted.mix(theme.foreground, 0.06)))
        .children_with_response(|ui| {
            ui.canvas(TOOLBAR_BOX, TOOLBAR_BOX)
                .focusable()
                .keys(ACTIVATE)
                .rounded(theme.radius)
                .aria_role(Role::Button)
                .aria_label(tooltip.as_str())
                .paint(move |p| paint_lock(p, locked, theme.foreground, icon_size))
        })
        .0;
    ui.tooltip(&response, tooltip.as_str());
    finish(response, ui, true)
}

/// 自绘锁图标（24 网格）：锁体圆角矩形 + 锁梁半圆；解锁时锁梁在右上提前收尾
/// （缺口上沿抬高、不再垂到右腿根部），两态外接墨迹宽高完全一致。
fn paint_lock(p: &mut Painter<'_>, locked: bool, color: Color, icon_size: f32) {
    let (w, h) = p.size();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let u = icon_size / 24.0;
    let at = |x: f32, y: f32| (cx + (x - 12.0) * u, cy + (y - 12.0) * u);
    let stroke = 2.0 * u;
    let style = cpui::StrokeStyle::new(stroke)
        .cap(cpui::LineCap::Round)
        .join(cpui::LineJoin::Round);
    // 锁体：x 5..19、y 11..20、圆角 2。
    let (l, t, r, b) = (5.0, 11.0, 19.0, 20.0);
    let radius = 2.0;
    let (pl, pt) = at(l, t);
    let (pr, pb) = at(r, b);
    let rr = radius * u;
    let mut body = cpui::Path::new();
    body.move_to(pl + rr, pt)
        .line_to(pr - rr, pt)
        .quad_to(pr, pt, pr, pt + rr)
        .line_to(pr, pb - rr)
        .quad_to(pr, pb, pr - rr, pb)
        .line_to(pl + rr, pb)
        .quad_to(pl, pb, pl, pb - rr)
        .line_to(pl, pt + rr)
        .quad_to(pl, pt, pl + rr, pt)
        .close();
    p.stroke_path(&body, style, color);
    // 锁梁：左腿 (8,11)→(8,8)，上半圆到 (16,8)；锁住再接右腿到 (16,11)，
    // 解锁在右上 315° 处提前收尾，让右侧缺口从弧顶附近一直开到锁体顶。
    let (sx, sy) = at(8.0, 11.0);
    let (tx, ty) = at(8.0, 8.0);
    let (arc_cx, arc_cy) = at(12.0, 8.0);
    let arc_end = if locked {
        std::f32::consts::TAU
    } else {
        std::f32::consts::PI * 1.75
    };
    let mut shackle = cpui::Path::new();
    shackle.move_to(sx, sy).line_to(tx, ty).arc(
        (arc_cx, arc_cy),
        4.0 * u,
        std::f32::consts::PI,
        arc_end,
    );
    if locked {
        let (rx, ry) = at(16.0, 11.0);
        shackle.line_to(rx, ry);
    }
    p.stroke_path(&shackle, style, color);
}

/// 侧栏开关按钮（32×32）：圆角框 + 竖线 + 方向三角，两态共用圆心（官方两态图标中心不齐）。
pub(crate) fn sidebar_toggle_button(
    ui: &mut Ui<'_>,
    collapsed: bool,
    tooltip: impl Display,
) -> ButtonResponse {
    let tooltip = tooltip.to_string();
    let theme = ui.theme();
    let response = ui
        .row()
        .w(TOOLBAR_BOX)
        .h(TOOLBAR_BOX)
        .rounded(theme.radius)
        // 侧栏底色本身就是 muted，官方 ghost 的 bg(muted) 会不可见；沿用原精修透明度叠加。
        .hover(|style| style.bg(theme.foreground.alpha(0.06)))
        .active(|style| style.bg(theme.foreground.alpha(0.10)))
        .children_with_response(|ui| {
            ui.canvas(TOOLBAR_BOX, TOOLBAR_BOX)
                .focusable()
                .keys(ACTIVATE)
                .rounded(theme.radius)
                .aria_role(Role::Button)
                .aria_label(tooltip.as_str())
                .paint(move |p| {
                    paint_sidebar_toggle(p, collapsed, theme.foreground);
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
    let ink = if enabled {
        theme.foreground
    } else {
        theme.muted_foreground.alpha(theme.disabled_opacity)
    };
    let hover_bg = theme.foreground.alpha(0.06);
    let active_bg = theme.foreground.alpha(0.10);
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

/// 侧栏开关图标：上下压扁的圆角矩形框（宽 16 / 高 14，24 网格）+ 框内左侧竖线 + 方向三角，
/// 两态共用圆心；外框宽高不等与其它窗口/面板图标比例一致。
fn paint_sidebar_toggle(p: &mut Painter<'_>, collapsed: bool, color: Color) {
    let (w, h) = p.size();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let u = nav_icon_slot(p.theme()) / 24.0;
    let at = |x: f32, y: f32| (cx + (x - 12.0) * u, cy + (y - 12.0) * u);
    let (half_w, half_h) = (8.0 * u, 7.0 * u);
    let radius = 2.0 * u;
    let (l, t, r, b) = (cx - half_w, cy - half_h, cx + half_w, cy + half_h);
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
    // 框内左侧竖线（侧栏边界，x = 9/24）；两态不动，与外框等高。
    let (sx, sy0) = at(9.0, 5.0);
    let (_, sy1) = at(9.0, 19.0);
    p.line((sx, sy0), (sx, sy1), 1.25, color);
    // 三角：展开朝左（尖 12.5 / 底 16.5），收起朝右（尖 17.5 / 底 13.5）。
    let (tip_x, base_x) = if collapsed {
        (17.5, 13.5)
    } else {
        (12.5, 16.5)
    };
    let (tx, ty) = at(tip_x, 12.0);
    let (bx, by0) = at(base_x, 9.0);
    let (_, by1) = at(base_x, 15.0);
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
        // 外框上下压扁成矩形（宽 > 高）。
        assert!(
            (open.1 - open.0) > (open.3 - open.2),
            "toggle frame should be wider than tall: {open:?}"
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
}
