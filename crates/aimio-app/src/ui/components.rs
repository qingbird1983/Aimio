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

/// 带前置图标的设置下拉(如「启动时打开」):触发按钮高 32 与设置页其它控件同行,
/// 选项行 = 图标 + 文字,当前项行尾打勾。
pub(crate) fn icon_select<T: Copy + PartialEq>(
    ui: &mut Ui<'_>,
    menus: &mut crate::ui::menu_system::MenuSystem,
    width: f32,
    current: T,
    options: &[(T, &str, cpui::IconName)],
) -> Option<T> {
    let theme = ui.theme();
    let (border, size) = (theme.border, theme.font_size);
    let hover = crate::ui::tokens::row_fills(&theme).0;
    let selected = options.iter().find(|(value, _, _)| *value == current);
    let trigger_label = selected
        .map(|(_, label, _)| (*label).to_owned())
        .unwrap_or_default();
    let trigger = ui
        .row()
        .w(width)
        .h(32.)
        .px(10.)
        .gap(6.)
        .items_center()
        .rounded(theme.radius)
        .border(1, border)
        .children_with_response(|ui| {
            let muted = ui.theme().muted_foreground;
            if let Some((_, label, icon)) = selected {
                icons::icon(ui, *icon, crate::ui::tokens::ICON_MD, muted);
                ui.text(*label).text_size(size).truncate();
            }
            ui.spacer();
            icons::icon(
                ui,
                cpui::IconName::ChevronDown,
                crate::ui::tokens::ICON_SM,
                muted,
            );
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w_fill()
                .h_fill()
                .children_with_response(|ui| {
                    ui.canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
                        .rounded(theme.radius)
                        .focusable()
                        .keys(&[cpui::Key::Enter, cpui::Key::Space])
                        .aria_role(cpui::accesskit::Role::Button)
                        .aria_label(trigger_label)
                        .paint(|_| {})
                })
                .0
        })
        .0;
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
                    .px(10.)
                    .gap(8.)
                    .items_center()
                    .rounded(crate::ui::tokens::RADIUS_ROW)
                    .hover(|style| style.bg(hover))
                    .children_with_response(|ui| {
                        icons::icon(ui, *icon, crate::ui::tokens::ICON_MD, ink);
                        ui.text(*label).text_size(size).truncate();
                        ui.spacer();
                        if is_current {
                            icons::icon(ui, cpui::IconName::Check, crate::ui::tokens::ICON_SM, ink);
                        }
                        ui.column()
                            .absolute()
                            .left(0.)
                            .top(0.)
                            .w_fill()
                            .h_fill()
                            .children_with_response(|ui| {
                                ui.canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
                                    .rounded(crate::ui::tokens::RADIUS_ROW)
                                    .focusable()
                                    .keys(&[cpui::Key::Enter, cpui::Key::Space])
                                    .aria_role(cpui::accesskit::Role::ListBoxOption)
                                    .aria_label(*label)
                                    .paint(|_| {})
                            })
                            .0
                    });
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
pub(crate) fn nav_row(ui: &mut Ui<'_>, icon: cpui::IconName, label: &str, selected: bool) -> bool {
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
                    let lit = if selected {
                        1.0
                    } else if hovered {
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
                    ui.text(&description).muted().text_size(small).truncate();
                }
            });
            control(ui);
        });
}
