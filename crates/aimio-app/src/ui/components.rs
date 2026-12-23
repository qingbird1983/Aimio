//! 基础组件薄包装：被多页复用的容器与行控件（官方组件组合，不再自绘）。

use std::hash::Hash;

use cpui::{Align, IconName, Side, Ui};

// 按钮族在 `ui::buttons` 薄包装官方 button；这里保留原入口路径。
pub(crate) use crate::ui::buttons::{icon_button, sidebar_toggle_button, toolbar_button};

/// 读取组合控件上一帧的悬停态（本帧绘制用；本帧结束时用 [`hover_commit`] 提交）。
pub(crate) fn hover_shown(ui: &mut Ui<'_>, key: impl Hash) -> bool {
    ui.local_mut(key, || false, |state| *state)
}

/// 提交本帧悬停态；变化时请求再画一帧。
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

/// 带前置图标的下拉（官方 `button` 触发 + `popover` 面板 + `menu_item` 行）。
pub(crate) fn icon_select<T: Copy + PartialEq>(
    ui: &mut Ui<'_>,
    width: f32,
    current: T,
    options: &[(T, &str, IconName)],
) -> Option<T> {
    let selected = options.iter().find(|(value, _, _)| *value == current);
    let (label, icon) = selected
        .map(|(_, label, icon)| (*label, Some(*icon)))
        .unwrap_or(("", None));
    let mut trigger = ui.button(label).outline().w(width);
    if let Some(icon) = icon {
        trigger = trigger.icon(icon);
    }
    let trigger = trigger.response();
    let mut chosen = None;
    ui.popover(&trigger)
        .side(Side::Bottom)
        .align(Align::Start)
        .w(width)
        .children(|ui| {
            for (value, label, icon) in options {
                let mut item = ui.menu_item(*label).icon(*icon);
                if *value == current {
                    item = item.checked(true);
                }
                if item.clicked() {
                    chosen = Some(*value);
                    ui.close_popover();
                }
            }
        });
    chosen
}

/// 侧栏导航行（官方 `sidebar_item`；可访问性角色为 Link）。
pub(crate) fn nav_row(ui: &mut Ui<'_>, icon: IconName, label: &str, selected: bool) -> bool {
    let mut current = selected;
    ui.sidebar_item(&mut current, true, label).icon(icon);
    current && !selected
}

/// 分组标题（官方文字样式）。
pub(crate) fn group_label(ui: &mut Ui<'_>, label: impl std::fmt::Display) {
    ui.text(label).text_sm();
}

/// 分组卡片（官方 `ui.card`）。
pub(crate) fn card(ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>)) {
    ui.card().w_fill().children(children);
}

/// 行内分隔线（官方 `ui.separator`）。
pub(crate) fn row_divider(ui: &mut Ui<'_>) {
    ui.separator();
}

/// 设置行：左「标签 + 说明」、右控件；内边距/间距取主题 token。
pub(crate) fn setting_row(
    ui: &mut Ui<'_>,
    label: impl std::fmt::Display,
    description: impl std::fmt::Display,
    control: impl FnOnce(&mut Ui<'_>),
) {
    let theme = ui.theme();
    let (size, small, spacing) = (theme.font_size, theme.font_size_sm, theme.spacing);
    let description = description.to_string();
    ui.row()
        .w_fill()
        .min_h(theme.row_height * 2.0)
        .items_center()
        .gap(spacing)
        .px(spacing * 2.0)
        .py(spacing)
        .children(|ui| {
            ui.column().w_fill().gap(spacing * 0.5).children(|ui| {
                ui.text(label).text_size(size);
                if !description.is_empty() {
                    ui.text(&description).muted().text_size(small).truncate();
                }
            });
            control(ui);
        });
}

/// 弹出面板的对齐（保留给旧调用点；官方浮层自动钳制窗口内）。
pub(crate) fn menu_align(ui: &Ui<'_>, trigger: &cpui::Response) -> Align {
    let rect = trigger.rect();
    let width = ui.window_size().0;
    let center = rect.x + rect.w / 2.;
    if center < width / 3. {
        Align::Start
    } else if center > width * 2. / 3. {
        Align::End
    } else {
        Align::Center
    }
}
