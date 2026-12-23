//! 弹层列表（选区工具栏转换下拉 / 斜杠菜单共用）：固定行高、最大高度 ≤ 视口 60%、
//! 内部滚动保持选中可见；行用官方基础控件组合（图标/文字/悬停/选中/无障碍）。

use cpui::accesskit::Role;
use cpui::{IconName, Place, Rect, Style, Ui};

use crate::ui::icons;

pub(crate) const ROW_H: f32 = 32.0;
pub(crate) const PAD: f32 = 4.0;

/// 弹层可视行数（最大高度 ≤ 视口 60%，至少一行）。
pub(crate) fn visible_rows(rows: usize, viewport_h: f32) -> usize {
    let max_h = (viewport_h * 0.6)
        .max(ROW_H + PAD * 2.0)
        .min(viewport_h.max(ROW_H + PAD * 2.0));
    let fit = ((max_h - PAD * 2.0) / ROW_H).floor() as usize;
    fit.max(1).min(rows.max(1))
}

/// 弹层面板高度（含上下内边距）。
pub(crate) fn panel_height(rows: usize, viewport_h: f32) -> f32 {
    visible_rows(rows, viewport_h) as f32 * ROW_H + PAD * 2.0
}

/// 调整滚动首行，使 `selected` 保持在可见窗口内。
pub(crate) fn reveal(first: &mut usize, selected: usize, rows: usize, viewport_h: f32) {
    let visible = visible_rows(rows, viewport_h);
    let max_first = rows.saturating_sub(visible);
    let mut start = (*first).min(max_first);
    if selected < start {
        start = selected;
    } else if selected >= start + visible {
        start = selected + 1 - visible;
    }
    *first = start.min(max_first);
}

pub(crate) struct Row {
    pub(crate) label: String,
    pub(crate) icon: Option<IconName>,
    pub(crate) disabled: bool,
}

#[derive(Default)]
pub(crate) struct Event {
    pub(crate) clicked: Option<usize>,
    pub(crate) pressed: bool,
}

/// 在窗口坐标 `(x, y)` 绘制弹层面板；`rows` 下标与逻辑候选项一致（通过 `first` 滚动）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    ui: &mut Ui<'_>,
    x: f32,
    y: f32,
    width: f32,
    rows: &[Row],
    selected: Option<usize>,
    first: usize,
    viewport_h: f32,
) -> Event {
    if rows.is_empty() {
        return Event::default();
    }
    let visible = visible_rows(rows.len(), viewport_h);
    let start = first.min(rows.len().saturating_sub(visible));
    let theme = ui.theme();
    let (surface, border, radius, shadow) =
        (theme.surface, theme.border, theme.radius_lg, theme.shadow);
    let mut event = Event::default();
    let end = (start + visible).min(rows.len());
    ui.overlay(Place::At(x, y))
        .style(
            Style::column()
                .w(width)
                .p(PAD)
                .gap(0.0)
                .bg(surface)
                .border(1, border)
                .rounded(radius)
                .shadow(16, 4, shadow),
        )
        .children(|ui| {
            let row_w = ui.available_width();
            for (index, row) in rows.iter().enumerate().take(end).skip(start) {
                let is_selected = selected == Some(index);
                let disabled = row.disabled;
                let label = row.label.clone();
                let icon = row.icon;
                let fill = if is_selected {
                    theme.muted
                } else {
                    theme.muted.alpha(0.)
                };
                let ink = if disabled {
                    theme.muted_foreground
                } else {
                    theme.foreground
                };
                let response = ui
                    .column()
                    .w_fill()
                    .h(ROW_H)
                    .children(|ui| {
                        // 无障碍节点：透明满行 canvas 暴露 MenuItem 角色与名称（不接收指针）。
                        ui.column()
                            .absolute()
                            .left(0.)
                            .top(0.)
                            .w(row_w)
                            .h(ROW_H)
                            .children(|ui| {
                                ui.canvas(row_w, ROW_H)
                                    .pointer_events_none()
                                    .aria_role(Role::MenuItem)
                                    .aria_label(label.clone())
                                    .paint(|_| {});
                            });
                        let mut row_box = ui
                            .row()
                            .w_fill()
                            .h_fill()
                            .items_center()
                            .rounded(6.)
                            .bg(fill);
                        if !disabled && !is_selected {
                            row_box = row_box.hover(|s| s.bg(theme.muted.alpha(0.5)));
                        }
                        row_box
                            .children_with_response(|ui| {
                                ui.row()
                                    .w_fill()
                                    .h_fill()
                                    .items_center()
                                    .pl(if icon.is_some() { 8. } else { 10. })
                                    .pr(8.)
                                    .children(|ui| {
                                        if let Some(icon) = icon {
                                            icons::icon(ui, icon, 16., ink);
                                            ui.column().w(8.).children(|_| {});
                                        }
                                        ui.text(&label)
                                            .text_color(ink)
                                            .truncate()
                                            .w_fill();
                                    });
                            })
                            .1
                    });
                if response.pressed() {
                    event.pressed = true;
                }
                if !disabled && response.clicked() && event.clicked.is_none() {
                    event.clicked = Some(index);
                }
            }
        });
    event
}

/// 当前指针是否落在弹层面板内（供外部保持编辑器焦点）。
pub(crate) fn panel_contains(x: f32, y: f32, width: f32, height: f32, pt: (f32, f32)) -> bool {
    Rect::new(x, y, width, height).contains(pt.0, pt.1)
}
