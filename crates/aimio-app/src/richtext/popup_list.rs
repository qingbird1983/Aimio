//! 轻量自绘弹层列表（选区工具栏转换下拉 / 斜杠菜单共用）：固定行高、最大高度 ≤ 视口 60%、
//! 内部滚动保持选中可见；行用非聚焦 canvas（点击不抢编辑器焦点）。

use cpui::accesskit::Role;
use cpui::{Font, IconName, Place, Rect, Style, Ui};

use crate::ui::{icons, tokens};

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
    let inner_w = (width - 2.0 * PAD).max(1.0);
    let font = Font::ui(ui.theme().font_size);
    let metrics = ui.font_system().metrics(font);
    let text_y = (ROW_H - (metrics.ascent + metrics.descent)) * 0.5;
    let scale = ui.scale_factor();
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
            for (index, row) in rows.iter().enumerate().take(end).skip(start) {
                let is_selected = selected == Some(index);
                let disabled = row.disabled;
                let label = row.label.clone();
                let aria = label.clone();
                let icon = row.icon;
                let resp = ui
                    .canvas(inner_w, ROW_H)
                    .aria_role(Role::MenuItem)
                    .aria_label(aria)
                    .paint(move |p| {
                        paint_row(
                            p,
                            font,
                            text_y,
                            inner_w,
                            &label,
                            icon,
                            is_selected,
                            disabled,
                            scale,
                        );
                    });
                if resp.pressed() {
                    event.pressed = true;
                }
                if !disabled && resp.clicked() && event.clicked.is_none() {
                    event.clicked = Some(index);
                }
            }
        });
    event
}

#[allow(clippy::too_many_arguments)]
fn paint_row(
    p: &mut cpui::Painter<'_>,
    font: Font,
    text_y: f32,
    width: f32,
    label: &str,
    icon: Option<IconName>,
    selected: bool,
    disabled: bool,
    scale: f32,
) {
    let theme = *p.theme();
    let hovered = p.response().hovered();
    if selected {
        p.rounded(
            Rect::new(0.0, 0.0, width, ROW_H),
            6.0,
            tokens::nav_fill(&theme, 1.0),
        );
    } else if hovered {
        p.rounded(
            Rect::new(0.0, 0.0, width, ROW_H),
            6.0,
            tokens::nav_fill(&theme, 0.5),
        );
    }
    let ink = if disabled {
        theme.muted_foreground
    } else {
        theme.foreground
    };
    let text_x = if let Some(icon) = icon {
        icons::paint(
            p,
            icon,
            Rect::new(8.0, (ROW_H - 16.0) * 0.5, 16.0, 16.0),
            ink,
            scale,
        );
        32.0
    } else {
        10.0
    };
    p.text(font, (text_x, text_y), label, ink);
}

/// 当前指针是否落在弹层面板内（供外部保持编辑器焦点）。
pub(crate) fn panel_contains(x: f32, y: f32, width: f32, height: f32, pt: (f32, f32)) -> bool {
    Rect::new(x, y, width, height).contains(pt.0, pt.1)
}
