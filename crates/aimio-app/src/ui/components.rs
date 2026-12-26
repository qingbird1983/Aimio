//! 基础组件(W2):被多页复用的容器与行控件。
//!
//! 尺寸口径对照原版源码(settings_widgets.rs / settings_pages.rs),不按截图估:
//! 页面标题 20 / 分组标题 15(前景 80%)、卡片圆角 16 + 1px 边框 + 页面底色、
//! 设置行 18/17 内边距、最小高 62、行间 1px 分隔线(左右内缩 18,不到卡片边)。
//! 颜色 / 字号 / 间距取 [`crate::ui::tokens`] 与 cpui 主题语义字段。

use std::hash::Hash;

use cpui::{Rect, Sizing, Ui};

use crate::ui::icons;
use crate::ui::tokens::{
    NAV_GAP, NAV_PAD_INNER, SETTINGS_CARD_RADIUS, SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X,
    SETTINGS_ROW_PAD_Y, SPACE_4, nav_fill, nav_icon_slot,
};

// 按钮族（图标按钮 / 工具条按钮 / 侧栏开关 / 胶囊按钮）在 `ui::buttons` 自研；
// 这里保留原入口路径，调用点不变。
pub(crate) use crate::ui::buttons::{icon_button, sidebar_toggle_button, toolbar_button};

/// 官方 §5：可聚焦控件的激活判定 = 指针点击或聚焦时 Enter/Space。
pub(crate) fn activated(ui: &mut Ui<'_>, response: &cpui::Response) -> bool {
    response.clicked()
        || (response.focused()
            && (ui.key_pressed_on(response, cpui::Key::Enter)
                || ui.key_pressed_on(response, cpui::Key::Space)))
}

/// 读取组合控件上一帧的悬停态（本帧绘制用；本帧结束时用 [`hover_commit`] 提交）。
/// 官方容器 `.hover` 只能改 `Style`（背景/边框等），不能改文本/图标颜色；需要悬停变色且
/// 保留现有视觉的文本段（面包屑）暂用此口径，待官方补齐或改自绘 canvas。
pub(crate) fn hover_shown(ui: &mut Ui<'_>, key: impl Hash) -> bool {
    ui.local_mut(key, || false, |state| *state)
}

/// 提交本帧悬停态；变化时请求再画一帧（cpui 普通容器 hot 变化不自动补帧，Q-168）。
pub(crate) fn hover_commit(ui: &mut Ui<'_>, key: impl Hash, hovered: bool) {
    let changed = ui.local_mut(
        key,
        || false,
        |state| {
            let changed = *state != hovered;
            *state = hovered;
            changed
        },
    );
    if changed {
        ui.request_repaint();
    }
}

/// 设置页下拉统一最小宽度；实际宽度由 [`uniform_select_width`] 按同页选项内容取最大值。
pub(crate) const SELECT_MIN_WIDTH: f32 = 160.;

const SELECT_GAP: f32 = 8.;
const SELECT_CHEVRON_W: f32 = 10.;

/// 与 cpui 原生 `Size::Medium::padding` 同公式的水平内边距。
fn select_padding(theme: &cpui::Theme) -> f32 {
    theme.spacing * 1.75 * 12. / 14.
}

/// 同页同组下拉统一宽度：`options` 为（显示文本，是否带 16px 前置图标/logo）。
/// 原生 `ui.select`（无前置图标）与自研下拉（带图标/logo）各按自身最小框架测所需宽度
/// （文本 + 内边距/间距 + 三角；自定义再加图标与对勾），取最大且不低于
/// [`SELECT_MIN_WIDTH`]。同页原生与自定义都传同一个结果给 `.w(width)` / 自研下拉，
/// 保证同宽同高同右缘、长选项不截断对勾不挤边。
pub(crate) fn uniform_select_width<'a>(
    ui: &Ui<'_>,
    options: impl IntoIterator<Item = (&'a str, bool)>,
) -> f32 {
    let theme = ui.theme();
    let font = cpui::Font::ui(theme.font_size);
    let padding = select_padding(&theme);
    let icon = crate::ui::tokens::ICON_MD;
    options
        .into_iter()
        .map(|(label, leading)| {
            // 与 cpui `Ui::measure` 同口径：单段文本宽度先向上取整，再叠加框架尺寸。
            let text = ui.font_system().measure(font, label).ceil();
            let overhead = if leading {
                2.0 * padding + icon + 3.0 * SELECT_GAP + SELECT_CHEVRON_W
            } else {
                2.0 * padding + 2.0 * SELECT_GAP + SELECT_CHEVRON_W
            };
            text + overhead + 2.0
        })
        .fold(SELECT_MIN_WIDTH, f32::max)
        .ceil()
}

/// cpui 原生 `ui.select` 同款下拉三角：10×6 外框、1.5 笔画、`muted_foreground`。
pub(crate) fn select_chevron(ui: &mut Ui<'_>) {
    let color = ui.theme().muted_foreground;
    let (w, h) = (10., 6.);
    ui.canvas(w, h).paint(move |p| {
        p.line((1., 1.), (w / 2., h - 1.), 1.5, color);
        p.line((w / 2., h - 1.), (w - 1., 1.), 1.5, color);
    });
}

/// cpui 原生菜单/下拉同款对勾：10×8 外框、1.5 笔画、`accent`。
pub(crate) fn select_check(ui: &mut Ui<'_>) {
    let color = ui.theme().accent;
    let (w, h) = (10., 8.);
    ui.canvas(w, h).paint(move |p| {
        p.line((1., 4.), (4., h - 1.), 1.5, color);
        p.line((4., h - 1.), (w - 1., 1.), 1.5, color);
    });
}

/// 自研下拉触发器公共外壳（图标下拉 / 品牌下拉共用），对齐原生 `ui.select`：
/// 宽 `width`（由 [`uniform_select_width`] 按页给出）、高 `control_height`、水平内边距与间距
/// 同原生 Medium、`surface` 底、1px 边框（悬停 `border_strong`；展开时变 `accent`、去掉焦点环）、
/// 圆角 `theme.radius`；内部透明画布聚焦时由 cpui 自动画 1px accent 发丝焦点环。
pub(crate) fn select_trigger(
    ui: &mut Ui<'_>,
    menus: &crate::ui::menu_system::MenuSystem,
    key: &'static str,
    width: f32,
    aria_label: String,
    content: impl FnOnce(&mut Ui<'_>),
) -> cpui::Response {
    let tip = aria_label.clone();
    let last_id: Option<cpui::Id> = ui.local(("select-trigger", key), || None);
    let open = last_id.is_some_and(|id| menus.is_open(id));
    let theme = ui.theme();
    let (height, padding) = (theme.control_height, select_padding(&theme));
    let (surface, radius, strong) = (theme.surface, theme.radius, theme.border_strong);
    let edge = if open { theme.accent } else { theme.border };
    let trigger = ui
        .row()
        .w(width)
        .h(height)
        .px(padding)
        .gap(SELECT_GAP)
        .items_center()
        .rounded(radius)
        .bg(surface)
        .border(1, edge)
        .hover(move |style| if open { style } else { style.border(1, strong) })
        .children_with_response(|ui| {
            content(ui);
            ui.spacer();
            select_chevron(ui);
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w_fill()
                .h_fill()
                .children_with_response(|ui| {
                    ui.canvas(Sizing::FILL, Sizing::FILL)
                        .rounded(radius)
                        .focusable()
                        .keys(&[cpui::Key::Enter, cpui::Key::Space])
                        .aria_role(cpui::accesskit::Role::Button)
                        .aria_label(aria_label)
                        .paint(|_| {})
                })
                .0
        })
        .0;
    ui.local_mut(
        ("select-trigger", key),
        || None::<cpui::Id>,
        |slot| *slot = Some(trigger.id()),
    );
    ui.tooltip(&trigger, tip);
    trigger
}

/// 带前置图标的设置下拉(如「启动时打开」):与原生 `ui.select` 同宽同高、同款三角与对勾,
/// 选项行 = 图标 + 文字,当前项行尾蓝色对勾。
pub(crate) fn icon_select<T: Copy + PartialEq>(
    ui: &mut Ui<'_>,
    menus: &mut crate::ui::menu_system::MenuSystem,
    key: &'static str,
    width: f32,
    current: T,
    options: &[(T, &str, cpui::IconName)],
) -> Option<T> {
    let theme = ui.theme();
    let (size, hover) = (theme.font_size, crate::ui::tokens::row_fills(&theme).0);
    let selected = options.iter().find(|(value, _, _)| *value == current);
    let trigger_label = selected
        .map(|(_, label, _)| (*label).to_owned())
        .unwrap_or_default();
    let trigger = select_trigger(ui, menus, key, width, trigger_label, |ui| {
        let muted = ui.theme().muted_foreground;
        if let Some((_, label, icon)) = selected {
            icons::icon(ui, *icon, crate::ui::tokens::ICON_MD, muted);
            ui.text(*label).text_size(size).truncate();
        }
    });
    crate::ui::menu_system::dropdown(ui, menus, &trigger, cpui::Align::Start, |m| {
        m.width(width);
        m.custom(move |ui| {
            for (value, label, icon) in options {
                let is_current = *value == current;
                let ink = if is_current {
                    theme.foreground
                } else {
                    theme.muted_foreground
                };
                let (response, _) = ui
                    .row()
                    .w_fill()
                    .min_h(30.)
                    .px(8.)
                    .gap(8.)
                    .items_center()
                    .rounded(theme.radius_sm)
                    .hover(|style| style.bg(hover))
                    .children_with_response(|ui| {
                        icons::icon(ui, *icon, crate::ui::tokens::ICON_MD, ink);
                        ui.text(*label).text_size(size).truncate();
                        ui.spacer();
                        if is_current {
                            select_check(ui);
                        }
                        ui.column()
                            .absolute()
                            .left(0.)
                            .top(0.)
                            .w_fill()
                            .h_fill()
                            .children_with_response(|ui| {
                                ui.canvas(Sizing::FILL, Sizing::FILL)
                                    .rounded(theme.radius_sm)
                                    .focusable()
                                    .keys(&[cpui::Key::Enter, cpui::Key::Space])
                                    .aria_role(cpui::accesskit::Role::ListBoxOption)
                                    .aria_label(*label)
                                    .paint(|_| {})
                            })
                            .0
                    });
                ui.tooltip(&response, *label);
                if crate::ui::components::activated(ui, &response) {
                    return Some(*value);
                }
            }
            None
        })
    })
}

/// 弹出面板的对齐:按触发器在窗口的横向位置选——靠左向右伸(Start)、靠右向左伸(End)、
/// 居中(Center)。右侧按钮的宽面板若也左对齐,会被窗口右缘钳住甚至裁掉。
pub(crate) fn menu_align(ui: &Ui<'_>, trigger: &cpui::Response) -> cpui::Align {
    let rect = trigger.rect();
    let width = ui.window_size().0;
    let center = rect.x + rect.w / 2.;
    if center < width / 3. {
        cpui::Align::Start
    } else if center > width * 2. / 3. {
        cpui::Align::End
    } else {
        cpui::Align::Center
    }
}

/// 侧栏导航行统一组件（设置页左导航、设置返回、文档侧栏底部设置入口共用）。
///
/// 自研 canvas + Painter：几何/明暗复用侧栏导航 token（`NAV_GAP` / `nav_icon_slot` / `nav_fill`），
/// 高亮行 28 高、上下各 1 留白；键盘 Enter/Space 激活，读屏 `Link`；`selected` 画选中态。
/// 调用方负责外层左右 [`NAV_PAD_X`](crate::ui::tokens::NAV_PAD_X)。返回是否被激活。
/// `shared` 为真时选中底色由外层共享高亮块绘制（`motion::glide` 游走），本行不再自填选中色。
pub(crate) fn nav_row(
    ui: &mut Ui<'_>,
    icon: cpui::IconName,
    label: &str,
    selected: bool,
    shared: bool,
) -> bool {
    let theme = ui.theme();
    let font = cpui::Font::ui(theme.font_size);
    let metrics = ui.font_system().metrics(font);
    let icon_slot = nav_icon_slot(&theme);
    let (radius, row_h) = (theme.radius_sm, theme.row_height - 2.);
    let ink = theme.foreground;
    let scale = ui.scale_factor();
    let response = ui
        .column()
        .w_fill()
        .my(1.)
        .children_with_response(|ui| {
            ui.canvas(Sizing::FILL, row_h)
                .rounded(radius)
                .focusable()
                .keys(&[cpui::Key::Enter, cpui::Key::Space])
                .aria_role(cpui::accesskit::Role::Link)
                .aria_label(label)
                .paint(move |p| {
                    let (w, h) = p.size();
                    let hovered = p.response().hovered();
                    let lit = if selected && !shared {
                        1.0
                    } else if hovered && !selected {
                        0.5
                    } else {
                        0.0
                    };
                    if lit > 0.0 {
                        p.rounded(Rect::new(0.0, 0.0, w, h), radius, nav_fill(&theme, lit));
                    }
                    let icon_color = if selected || hovered {
                        ink
                    } else {
                        theme.muted_foreground
                    };
                    icons::paint(
                        p,
                        icon,
                        Rect::new(NAV_PAD_INNER, (h - icon_slot) / 2., icon_slot, icon_slot),
                        icon_color,
                        scale,
                    );
                    let x = NAV_PAD_INNER + icon_slot + NAV_GAP;
                    let y = (h - (metrics.ascent + metrics.descent)) / 2.;
                    p.text(font, (x, y), label, ink);
                })
        })
        .0;
    response.clicked()
        || (response.focused()
            && (ui.key_pressed_on(&response, cpui::Key::Enter)
                || ui.key_pressed_on(&response, cpui::Key::Space)))
}

/// 分组标题:卡片上方的标题(原版 15px,前景 80%,不是小号灰字)。
pub(crate) fn group_label(ui: &mut Ui<'_>, label: impl std::fmt::Display) {
    let (color, size) = {
        let theme = ui.theme();
        (theme.foreground, theme.font_size)
    };
    ui.text(label).text_size(size).text_color(color);
}

/// 分组卡片:页面底色 + 1px 边框 + 16 圆角;内容是一串 [`setting_row`] 与 [`row_divider`]。
pub(crate) fn card(ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>)) {
    let background = ui.theme().background;
    let border = ui.theme().border;
    ui.column()
        .w_fill()
        .bg(background)
        .border(1, border)
        .rounded(SETTINGS_CARD_RADIUS)
        .children(children);
}

/// 行内分隔线:左右缩 18,两头不到卡片边缘(原版 settings_pages::divider)。
pub(crate) fn row_divider(ui: &mut Ui<'_>) {
    let border = ui.theme().border;
    ui.column().w_fill().px(SETTINGS_ROW_PAD_X).children(|ui| {
        ui.column().w_fill().h(1.).bg(border).children(|_| {});
    });
}

/// 设置行:左「标签 + 说明」、右控件;最小高 62、内边距 18/17(原版 setting_row)。
///
/// `description` 为空时只画标签。行间分隔由调用方用 [`row_divider`] 插。
pub(crate) fn setting_row(
    ui: &mut Ui<'_>,
    label: impl std::fmt::Display,
    description: impl std::fmt::Display,
    control: impl FnOnce(&mut Ui<'_>),
) {
    let size = ui.theme().font_size;
    let small = ui.theme().font_size_sm;
    let description = description.to_string();
    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_4)
        .px(SETTINGS_ROW_PAD_X)
        .py(SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.column().w_fill().gap(3.).children(|ui| {
                ui.text(label).text_size(size);
                if !description.is_empty() {
                    ui.text(&description)
                        .muted()
                        .text_size(small)
                        .truncate()
                        .tooltip(&description);
                }
            });
            control(ui);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Marks;

    impl cpui::App for Marks {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().gap(4.).children(|ui| {
                select_chevron(ui);
                select_check(ui);
            });
        }
    }

    struct Widths {
        short_custom: f32,
        long_native: f32,
        long_custom: f32,
    }

    impl Default for Widths {
        fn default() -> Self {
            Self {
                short_custom: 0.,
                long_native: 0.,
                long_custom: 0.,
            }
        }
    }

    impl cpui::App for Widths {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.short_custom = uniform_select_width(ui, [("DeepSeek", true)]);
            self.long_native = uniform_select_width(ui, [("DeepSeek V4.1 Flash", false)]);
            self.long_custom = uniform_select_width(ui, [("DeepSeek V4.1 Flash", true)]);
        }
    }

    /// 同页统一宽度：短选项下限 160；长模型名会把原生模型下拉与自研模型商下拉一起撑宽，
    /// 带图标/logo 的自研框架另加图标与对勾空间。
    #[test]
    fn uniform_select_width_grows_for_long_labels_and_keeps_the_floor() {
        let mut harness =
            cpui_test::Harness::with(cpui_test::Setup::new().size(420, 120), Widths::default());
        harness.settle();
        assert_eq!(harness.app.short_custom, SELECT_MIN_WIDTH);
        assert!(
            harness.app.long_native > SELECT_MIN_WIDTH,
            "a long model name widens the native select beyond the 160 floor: {}",
            harness.app.long_native
        );
        assert!(
            harness.app.long_custom > harness.app.long_native,
            "self-built select keeps the leading icon and check space: {} vs {}",
            harness.app.long_custom,
            harness.app.long_native
        );
    }

    /// 下拉三角 = 原生同款 muted 灰；当前项对勾 = 原生同款 accent 蓝（不再是黑色图标）。
    #[test]
    fn select_marks_use_muted_chevron_and_accent_check() {
        let mut harness = cpui_test::Harness::with(cpui_test::Setup::new().size(20, 24), Marks);
        harness.settle();
        let snap = harness.snapshot();
        let scale = snap.width as f32 / 20.0;
        let width = snap.width as usize;
        let background = snap.pixels[snap.pixels.len() - 1] & 0x00ff_ffff;
        let split = (8.0 * scale) as usize;
        let (mut chevron_ink, mut chevron_blue, mut check_blue) = (0, 0, 0);
        for y in 0..snap.height as usize {
            for x in 0..width {
                let pixel = snap.pixels[y * width + x] & 0x00ff_ffff;
                if pixel == background {
                    continue;
                }
                let (r, b) = ((pixel >> 16) as i32, (pixel & 0xff) as i32);
                let blue = b - r > 40;
                if y < split {
                    chevron_ink += 1;
                    if blue {
                        chevron_blue += 1;
                    }
                } else if blue {
                    check_blue += 1;
                }
            }
        }
        assert!(chevron_ink > 0, "chevron draws ink");
        assert_eq!(chevron_blue, 0, "chevron stays muted gray, not accent blue");
        assert!(check_blue > 0, "check mark is accent blue");
    }
}
