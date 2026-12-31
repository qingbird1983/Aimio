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
use crate::ui::{icons, motion, tokens};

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
    /// Q-204-A：转换下拉最近一次呈现的快照（展开时刷新；关闭淡出时取用）。
    pub(crate) shown: Option<popup_list::Snapshot>,
    /// Q-204-A：正在淡出的下拉快照（进度归零后丢弃）。
    pub(crate) closing: Option<popup_list::Snapshot>,
    /// Q-204-A：工具栏最近一次呈现的快照（退出淡出时取用；进度归零后清空）。
    pub(crate) bar: Option<BarSnapshot>,
}

/// 每帧输入前同步选区快照：选区变化重置 Esc 收起/关闭下拉。
pub(crate) fn sync(state: &mut RichEditorState) {
    let current = state
        .editor
        .as_ref()
        .map(|editor| editor.doc_selection().clone());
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
    if editor.doc_selection().is_empty()
        || !query::caret::editable_selection(&editor.doc, &editor.doc_selection())
    {
        return false;
    }
    let (start, end) = editor.doc.ordered_selection(&editor.doc_selection());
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
    interactive: bool,
) -> cpui::Response {
    let aria = label.to_owned();
    let canvas = ui.canvas(BTN, BTN).rounded(6.0);
    let canvas = if interactive {
        canvas
            .focusable()
            .keys(&[cpui::Key::Enter, cpui::Key::Space])
    } else {
        canvas
    };
    let response = canvas
        .aria_role(Role::Button)
        .aria_label(aria)
        .paint(move |p| {
            let theme = *p.theme();
            let hovered = interactive && (p.response().hovered() || p.response().pressed());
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
    if interactive {
        ui.tooltip(&response, label);
    }
    response
}

/// 选区工具栏最近一次呈现的静态快照（Q-204-A：退出时按此淡出，几何与激活态取自上一帧）。
#[derive(Clone)]
pub(crate) struct BarSnapshot {
    x: f32,
    y: f32,
    width: f32,
    convert: Rect,
    marks: [bool; 5],
    link: bool,
    convert_active: bool,
}

struct BarAction {
    mark: Option<FormatMark>,
    link: bool,
    convert: bool,
    convert_rect: Rect,
}

/// 绘制工具栏本体（进度由 `motion::fold` 驱动）；`interactive=false` 时只画不接输入。
fn draw_bar(ui: &mut Ui<'_>, snap: &BarSnapshot, progress: f32, interactive: bool) -> BarAction {
    let theme = ui.theme();
    let font = Font::ui(theme.font_size);
    let scale = ui.scale_factor();
    let convert_open = snap.convert_active;
    let format_items: [(IconName, String, FormatMark, bool); 5] = [
        (
            IconName::Bold,
            t!("settings-editor-selection-bold").to_string(),
            FormatMark::Bold,
            snap.marks[0],
        ),
        (
            IconName::Italic,
            t!("settings-editor-selection-italic").to_string(),
            FormatMark::Italic,
            snap.marks[1],
        ),
        (
            IconName::Strikethrough,
            t!("settings-editor-selection-strike").to_string(),
            FormatMark::Delete,
            snap.marks[2],
        ),
        (
            IconName::Highlight,
            t!("settings-editor-selection-highlight").to_string(),
            FormatMark::Highlight,
            snap.marks[3],
        ),
        (
            IconName::Code,
            t!("settings-editor-selection-code").to_string(),
            FormatMark::Code,
            snap.marks[4],
        ),
    ];
    let link_label = t!("settings-editor-selection-link").to_string();
    let convert_label = t!("richtext-menu-convert").to_string();
    let convert_aria = convert_label.clone();
    let metrics = ui.font_system().metrics(font);
    let convert_text_y = (BTN - (metrics.ascent + metrics.descent)) * 0.5;
    let cw = snap.convert.w;
    let mut clicked_mark: Option<FormatMark> = None;
    let mut clicked_link = false;
    let mut clicked_convert = false;
    let mut convert_rect = snap.convert;
    ui.overlay(Place::At(snap.x, snap.y))
        .style(
            Style::row()
                .w(snap.width)
                .items_center()
                .gap(GAP)
                .p(PAD)
                .bg(theme.surface)
                .border(1, theme.border)
                .rounded(theme.radius_lg)
                .shadow(16, 4, theme.shadow)
                .opacity(progress)
                .offset(0.0, motion::slot(progress, 4.0)),
        )
        .children(|ui| {
            for (icon, label, mark, active) in &format_items {
                let resp = icon_button(ui, *icon, label.as_str(), *active, scale, interactive);
                if interactive && crate::ui::components::activated(ui, &resp) {
                    clicked_mark = Some(*mark);
                }
            }
            let link = icon_button(
                ui,
                IconName::Link,
                link_label.as_str(),
                snap.link,
                scale,
                interactive,
            );
            if interactive && crate::ui::components::activated(ui, &link) {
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
            let canvas = ui.canvas(cw, BTN).rounded(6.0);
            let canvas = if interactive {
                canvas
                    .focusable()
                    .keys(&[cpui::Key::Enter, cpui::Key::Space])
            } else {
                canvas
            };
            let resp = canvas
                .aria_role(Role::Button)
                .aria_label(aria)
                .paint(move |p| {
                    let theme = *p.theme();
                    let hovered = interactive && (p.response().hovered() || p.response().pressed());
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
            if interactive {
                ui.tooltip(&resp, convert_label.as_str());
            }
            if interactive && crate::ui::components::activated(ui, &resp) {
                clicked_convert = true;
            }
            convert_rect = resp.rect();
        });
    BarAction {
        mark: clicked_mark,
        link: clicked_link,
        convert: clicked_convert,
        convert_rect,
    }
}

/// 工具栏不可见时的退出：按快照淡出；同时以 0 预热键，保证下次打开从 0 淡入。
fn fade_bar_out(app: &mut App, ui: &mut Ui<'_>) {
    let progress = motion::fold(ui, "selection-toolbar", false);
    let Some(snapshot) = app.rich_editor.toolbar.bar.clone() else {
        return;
    };
    if progress > 0.0 {
        draw_bar(ui, &snapshot, progress, false);
    } else {
        app.rich_editor.toolbar.bar = None;
    }
}

/// 转换下拉关闭后的淡出：按上一帧快照推进度，归零才丢弃；淡出中不接输入。
fn render_dropdown_closing(app: &mut App, ui: &mut Ui<'_>) {
    let toolbar = &mut app.rich_editor.toolbar;
    if let Some(shown) = toolbar.shown.take() {
        toolbar.closing = Some(shown);
    }
    let Some(snapshot) = toolbar.closing.take() else {
        let _ = motion::fold(ui, "toolbar-convert-dropdown", false);
        return;
    };
    let progress = motion::fold(ui, "toolbar-convert-dropdown", false);
    if progress > 0.0 {
        popup_list::render(ui, &snapshot, progress, false);
        toolbar.closing = Some(snapshot);
    }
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
        // Q-204-A：工具栏或下拉失焦/收起时按快照淡出（先播后清）；进度归零才丢弃。
        fade_bar_out(app, ui);
        render_dropdown_closing(app, ui);
        return;
    }
    let (activity, col_x, col_w, selection) = {
        let state = &app.rich_editor;
        let editor = state.editor.as_ref().expect("rich editor");
        (
            aimio_markdown::document::selection_activity(&editor.doc, &editor.doc_selection()),
            state.col_x,
            state.col_w,
            editor.doc_selection().clone(),
        )
    };
    let rects = query::selection_rects(laid, engine, &selection);
    let Some(&first_rect) = rects.first() else {
        fade_bar_out(app, ui);
        render_dropdown_closing(app, ui);
        return;
    };
    let last_rect = rects.last().copied().unwrap_or(first_rect);
    let convert_open = app.rich_editor.toolbar.convert_open;
    let first = app.rich_editor.toolbar.first;

    let fonts = ui.font_system().clone();
    let measure = |font: Font, text: &str| fonts.measure(font, text);
    let theme = ui.theme();
    let font = Font::ui(theme.font_size);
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

    // Q-204-A：工具栏自身进出场走统一 panel 进度；退出时按 `bar` 快照重绘。
    let snap = BarSnapshot {
        x,
        y,
        width,
        convert: Rect::new(x, y, convert_w, height),
        marks: [
            activity.bold,
            activity.italic,
            activity.delete,
            activity.highlight,
            activity.code,
        ],
        link: activity.link,
        convert_active: convert_open,
    };
    let progress = motion::fold(ui, "selection-toolbar", true);
    let action = draw_bar(ui, &snap, progress, true);
    let mut snap = snap;
    snap.convert = action.convert_rect;
    let convert_rect = snap.convert;
    app.rich_editor.toolbar.bar = Some(snap);

    if let Some(mark) = action.mark {
        let _ = apply_format(app, mark);
        ui.focus(canvas);
        app.rich_editor.refocus = true;
        ui.request_repaint();
    }
    if action.link {
        super::links::open_panel(app);
        ui.request_repaint();
    }
    if action.convert {
        app.rich_editor.toolbar.convert_open = !app.rich_editor.toolbar.convert_open;
        app.rich_editor.toolbar.first = 0;
        ui.request_repaint();
    }
    if !app.rich_editor.toolbar.convert_open {
        render_dropdown_closing(app, ui);
        return;
    }
    let trigger = convert_rect;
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
    let snapshot = popup_list::Snapshot {
        x: dx,
        y: dy,
        width: DROPDOWN_WIDTH,
        rows,
        selected: None,
        first,
        viewport_h: view_h,
    };
    let progress = motion::fold(ui, "toolbar-convert-dropdown", true);
    app.rich_editor.toolbar.shown = Some(snapshot.clone());
    let event = popup_list::render(ui, &snapshot, progress, true);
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
