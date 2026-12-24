//! 选区浮动工具栏（M1c）：非空散文选区上方（空间不足翻到下方）格式按钮 + 链接 + 转换下拉。
//! 定位只消费核心 `query::selection_rects` 与滚动视口矩形；激活态来自核心
//! `selection_activity`；按钮为非聚焦 canvas（按下时保持编辑器焦点与选区）。

use aimio_i18n::t;
use aimio_markdown::document::{BlockKind, DocSelection, FormatMark};
use aimio_markdown::query;
use cpui::accesskit::Role;
use cpui::{Font, IconName, Place, Rect, Sizing, Style, Ui};

use crate::app::App;
use crate::md_base::{CpuiText, LaidDoc};
use crate::ui::{icons, tokens};

use super::RichEditorState;
use super::command::{apply_format, run_block_target};
use super::command_choices;
use super::popup_list;

const BTN: f32 = 28.0;
const GAP: f32 = 2.0;
const PAD: f32 = 4.0;
const SEP_W: f32 = 1.0;
const SEP_GAP: f32 = 3.0;
const DROPDOWN_WIDTH: f32 = 208.0;

#[derive(Default)]
pub(crate) struct ToolbarState {
    pub(crate) dismissed: bool,
    pub(crate) convert_open: bool,
    pub(crate) first: usize,
    pub(crate) seen: Option<DocSelection>,
}

/// 每帧输入前同步选区快照：选区变化重置 Esc 收起/关闭下拉。
pub(crate) fn sync(state: &mut RichEditorState) {
    let current = state.editor.as_ref().map(|editor| editor.selection.clone());
    if state.toolbar.seen != current {
        state.toolbar.seen = current;
        state.toolbar.dismissed = false;
        state.toolbar.convert_open = false;
        state.toolbar.first = 0;
    }
    if !toolbar_visible(state) {
        state.toolbar.convert_open = false;
    }
}

fn prose_selection(state: &RichEditorState) -> bool {
    let Some(editor) = state.editor.as_ref() else {
        return false;
    };
    if editor.selection.is_empty()
        || !query::caret::editable_selection(&editor.doc, &editor.selection)
    {
        return false;
    }
    let (start, end) = editor.doc.ordered_selection(&editor.selection);
    [start, end].iter().all(|pos| {
        query::caret::resolve_block(&editor.doc, pos).is_some_and(|block| {
            matches!(block.kind, BlockKind::Paragraph | BlockKind::Heading { .. })
        })
    })
}

fn toolbar_visible(state: &RichEditorState) -> bool {
    state.focused
        && !state.toolbar.dismissed
        && state.dragging.is_none()
        && state.slash.is_none()
        && state.link_edit.is_none()
        && state.image_edit.is_none()
        && state.math_edit.is_none()
        && state.lang_edit.is_none()
        && state.callout_edit.is_none()
        && prose_selection(state)
}

/// Esc：下拉打开时先关下拉；否则隐藏工具栏直到选区变化（保留焦点与选区）。
pub(crate) fn dismiss(app: &mut App) -> bool {
    if !toolbar_visible(&app.rich_editor) {
        return false;
    }
    if app.rich_editor.toolbar.convert_open {
        app.rich_editor.toolbar.convert_open = false;
    } else {
        app.rich_editor.toolbar.dismissed = true;
    }
    true
}

fn icon_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    active: bool,
    scale: f32,
) -> cpui::Response {
    let aria = label.to_owned();
    let response = ui
        .canvas(BTN, BTN)
        .rounded(6.0)
        .focusable()
        .keys(&[cpui::Key::Enter, cpui::Key::Space])
        .aria_role(Role::Button)
        .aria_label(aria)
        .paint(move |p| {
            let theme = *p.theme();
            let hovered = p.response().hovered() || p.response().pressed();
            if active {
                p.rounded(
                    Rect::new(0.0, 0.0, BTN, BTN),
                    6.0,
                    tokens::nav_fill(&theme, 1.0),
                );
            } else if hovered {
                p.rounded(
                    Rect::new(0.0, 0.0, BTN, BTN),
                    6.0,
                    tokens::nav_fill(&theme, 0.5),
                );
            }
            let ink = if active {
                theme.accent
            } else {
                theme.foreground
            };
            icons::paint(p, icon, Rect::new(6.0, 6.0, 16.0, 16.0), ink, scale);
        });
    ui.tooltip(&response, label);
    response
}

/// 渲染选区浮动工具栏与展开的转换下拉（在编辑 canvas 之后调用）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &cpui::Response,
    laid: &LaidDoc,
    engine: &CpuiText<'_>,
    scroll_rect: cpui::Rect,
) {
    sync(&mut app.rich_editor);
    if app.menu.is_open_on(canvas) || !toolbar_visible(&app.rich_editor) {
        return;
    }
    let (activity, col_x, col_w, selection) = {
        let state = &app.rich_editor;
        let editor = state.editor.as_ref().expect("rich editor");
        (
            aimio_markdown::document::selection_activity(&editor.doc, &editor.selection),
            state.col_x,
            state.col_w,
            editor.selection.clone(),
        )
    };
    let rects = query::selection_rects(laid, engine, &selection);
    let Some(&first_rect) = rects.first() else {
        return;
    };
    let last_rect = rects.last().copied().unwrap_or(first_rect);
    let convert_open = app.rich_editor.toolbar.convert_open;
    let first = app.rich_editor.toolbar.first;

    let fonts = ui.font_system().clone();
    let measure = |font: Font, text: &str| fonts.measure(font, text);
    let theme = ui.theme();
    let font = Font::ui(theme.font_size);
    let scale = ui.scale_factor();
    let convert_label = t!("richtext-menu-convert").to_string();
    let convert_w = (measure(font, &convert_label) + 4.0 + 12.0 + 16.0).max(48.0);
    let width = PAD * 2.0 + BTN * 6.0 + GAP * 5.0 + SEP_W + SEP_GAP * 2.0 + convert_w;
    let height = BTN + PAD * 2.0;
    let canvas_rect = canvas.rect();
    let (win_w, _) = ui.window_size();
    let col_left = canvas_rect.x + col_x;
    let col_right = col_left + col_w;
    let min_x = col_left.min((win_w - width - 4.0).max(4.0));
    let max_x = (col_right - width).max(min_x);
    let center = canvas_rect.x + first_rect.x + first_rect.width * 0.5;
    let x = (center - width * 0.5).clamp(min_x, max_x);
    let view_top = scroll_rect.y + 8.0;
    let view_bottom = scroll_rect.bottom() - 8.0;
    let line_top = canvas_rect.y + first_rect.y;
    let end_bottom = canvas_rect.y + last_rect.y + last_rect.height;
    let mut y = line_top - 8.0 - height;
    if y < view_top {
        y = end_bottom + 8.0;
    }
    let y = y.clamp(view_top, (view_bottom - height).max(view_top));

    // 按下/拖动在本工具栏面板内：请求焦点回 canvas（非聚焦 canvas 按下会清焦点）。
    if let Some(pt) = ui.pointer()
        && (ui.input().pressed || ui.input().down)
        && Rect::new(x, y, width, height).contains(pt.0, pt.1)
    {
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }

    let format_items: [(IconName, String, FormatMark, bool); 5] = [
        (
            IconName::Bold,
            t!("settings-editor-selection-bold").to_string(),
            FormatMark::Bold,
            activity.bold,
        ),
        (
            IconName::Italic,
            t!("settings-editor-selection-italic").to_string(),
            FormatMark::Italic,
            activity.italic,
        ),
        (
            IconName::Strikethrough,
            t!("settings-editor-selection-strike").to_string(),
            FormatMark::Delete,
            activity.delete,
        ),
        (
            IconName::Highlight,
            t!("settings-editor-selection-highlight").to_string(),
            FormatMark::Highlight,
            activity.highlight,
        ),
        (
            IconName::Code,
            t!("settings-editor-selection-code").to_string(),
            FormatMark::Code,
            activity.code,
        ),
    ];
    let link_label = t!("settings-editor-selection-link").to_string();
    let convert_aria = convert_label.clone();
    let metrics = fonts.metrics(font);
    let convert_text_y = (BTN - (metrics.ascent + metrics.descent)) * 0.5;

    let mut clicked_mark: Option<FormatMark> = None;
    let mut clicked_link = false;
    let mut clicked_convert = false;
    let mut convert_rect: Option<Rect> = None;
    ui.overlay(Place::At(x, y))
        .style(
            Style::row()
                .w(width)
                .items_center()
                .gap(GAP)
                .p(PAD)
                .bg(theme.surface)
                .border(1, theme.border)
                .rounded(theme.radius_lg)
                .shadow(12, 2, theme.shadow),
        )
        .children(|ui| {
            for (icon, label, mark, active) in &format_items {
                let resp = icon_button(ui, *icon, label.as_str(), *active, scale);
                if crate::ui::components::activated(ui, &resp) {
                    clicked_mark = Some(*mark);
                }
            }
            let link = icon_button(
                ui,
                IconName::Link,
                link_label.as_str(),
                activity.link,
                scale,
            );
            if crate::ui::components::activated(ui, &link) {
                clicked_link = true;
            }
            ui.column()
                .w(SEP_W)
                .h(18.0)
                .mx(SEP_GAP)
                .bg(theme.border)
                .children(|_| {});
            let aria = convert_aria.clone();
            let label_paint = convert_label.clone();
            let cfont = font;
            let cw = convert_w;
            let resp = ui
                .canvas(cw, BTN)
                .rounded(6.0)
                .focusable()
                .keys(&[cpui::Key::Enter, cpui::Key::Space])
                .aria_role(Role::Button)
                .aria_label(aria)
                .paint(move |p| {
                    let theme = *p.theme();
                    let hovered = p.response().hovered() || p.response().pressed();
                    if convert_open {
                        p.rounded(
                            Rect::new(0.0, 0.0, cw, BTN),
                            6.0,
                            tokens::nav_fill(&theme, 1.0),
                        );
                    } else if hovered {
                        p.rounded(
                            Rect::new(0.0, 0.0, cw, BTN),
                            6.0,
                            tokens::nav_fill(&theme, 0.5),
                        );
                    }
                    let ink = if convert_open {
                        theme.accent
                    } else {
                        theme.foreground
                    };
                    p.text(cfont, (8.0, convert_text_y), label_paint.as_str(), ink);
                    icons::paint(
                        p,
                        IconName::ChevronDown,
                        Rect::new(cw - 18.0, (BTN - 12.0) * 0.5, 12.0, 12.0),
                        ink,
                        scale,
                    );
                });
            ui.tooltip(&resp, convert_label.as_str());
            if crate::ui::components::activated(ui, &resp) {
                clicked_convert = true;
            }
            convert_rect = Some(resp.rect());
        });

    if let Some(mark) = clicked_mark {
        let _ = apply_format(app, mark);
        ui.focus(canvas);
        app.rich_editor.refocus = true;
        ui.request_repaint();
    }
    if clicked_link {
        super::links::open_panel(app);
        ui.request_repaint();
    }
    if clicked_convert {
        app.rich_editor.toolbar.convert_open = !app.rich_editor.toolbar.convert_open;
        app.rich_editor.toolbar.first = 0;
        ui.request_repaint();
    }
    if !app.rich_editor.toolbar.convert_open {
        return;
    }
    let Some(trigger) = convert_rect else {
        return;
    };
    let choices = command_choices::convert_choices(app);
    if choices.is_empty() {
        return;
    }
    let rows: Vec<popup_list::Row> = choices
        .iter()
        .map(|choice| popup_list::Row {
            label: choice.label.clone(),
            icon: Some(choice.icon),
            disabled: choice.disabled,
        })
        .collect();
    let view_h = scroll_rect.h.max(1.0);
    let panel_h = popup_list::panel_height(rows.len(), view_h);
    let dx = trigger
        .x
        .clamp(4.0, (win_w - DROPDOWN_WIDTH - 4.0).max(4.0));
    let below = trigger.y + trigger.h + 4.0;
    let dy = if below + panel_h <= scroll_rect.bottom() - 4.0 {
        below
    } else {
        (trigger.y - 4.0 - panel_h).max(scroll_rect.y + 4.0)
    };
    if let Some(pt) = ui.pointer()
        && (ui.input().pressed || ui.input().down)
        && popup_list::panel_contains(dx, dy, DROPDOWN_WIDTH, panel_h, pt)
    {
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }
    // 全屏透明遮罩接住外部点击（关闭下拉不穿透）。
    let (win_w, win_h) = ui.window_size();
    let mut outside = false;
    ui.overlay(Place::Fill)
        .style(Style::column().w(win_w).h(win_h))
        .children(|ui| {
            let mask = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {});
            if mask.pressed() || mask.secondary_clicked() {
                outside = true;
            }
        });
    if outside {
        app.rich_editor.toolbar.convert_open = false;
        app.rich_editor.toolbar.first = 0;
        ui.focus(canvas);
        app.rich_editor.refocus = true;
        return;
    }
    let event = popup_list::render(ui, dx, dy, DROPDOWN_WIDTH, &rows, None, first, view_h);
    if event.pressed {
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }
    if let Some(index) = event.clicked
        && let Some(choice) = choices.get(index)
    {
        app.rich_editor.toolbar.convert_open = false;
        app.rich_editor.toolbar.first = 0;
        let target = choice.value;
        let _ = run_block_target(app, target);
        ui.focus(canvas);
        app.rich_editor.refocus = true;
        ui.request_repaint();
    }
}
