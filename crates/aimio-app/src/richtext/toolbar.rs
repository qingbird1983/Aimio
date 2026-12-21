//! 选区浮动工具栏：非空选区上方（空间不足翻到下方）格式按钮 + 转换下拉。
//!
//! 浮层用 cpui `Ui::overlay(Place::At)` 放在 canvas 之后（窗口坐标）；按钮是自绘非聚焦
//! canvas（按下时请求焦点回 canvas，不抢编辑器焦点）；点击/下拉项/外部点击后回焦编辑区。

use aimio_i18n::t;
use aimio_richtext::{DocPos, DocSelection, FormatMark, OBJECT_CHAR};
use cpui::accesskit::Role;
use cpui::{Font, IconName, Place, Rect, Sizing, Style, Ui};

use crate::app::App;
use crate::ui::tokens;

use super::RichEditorState;
use super::command::{apply_format, open_link_panel, run_block_target};
use super::geometry;
use super::layout;
use super::menu_groups;
use super::popup;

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

fn toolbar_visible(state: &RichEditorState) -> bool {
    if !state.focused
        || state.toolbar.dismissed
        || state.dragging.is_some()
        || state.slash.is_some()
    {
        return false;
    }
    let Some(editor) = state.editor.as_ref() else {
        return false;
    };
    if editor.selection.is_empty() {
        return false;
    }
    let (start, end) = editor.doc.ordered_selection(&editor.selection);
    for pos in [&start, &end] {
        let Some(index) = geometry::find_display_block(state, pos) else {
            return false;
        };
        let block = &state.blocks[index];
        if !block.editable || block.kind.is_source() {
            return false;
        }
    }
    true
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

fn selection_line_end_x(
    state: &RichEditorState,
    pos: &DocPos,
    measure: &dyn Fn(Font, &str) -> f32,
) -> Option<f32> {
    let index = geometry::find_display_block(state, pos)?;
    let block = state.blocks.get(index)?;
    let cached = state.cache.get(&block.key)?;
    let layout = &cached.layout;
    let (_, line) = layout::line_for_offset(&layout.lines, pos.offset);
    let line_left = state.col_x + layout.text_x + line.x;
    let core_measure = |font: aimio_markdown::scene::FontSpec, text: &str| {
        measure(crate::md_base::cpui_font(&font), text)
    };
    let wide = layout::measure_range(
        &core_measure,
        &layout.spans,
        &block.text,
        line.range.clone(),
    );
    let offset = if block.table.is_some() {
        state
            .tables
            .get(&block.own_id)
            .map_or(0.0, |table| table.offset_x)
    } else {
        0.0
    };
    Some(line_left - offset + wide)
}

fn marks_flags(marks: &aimio_richtext::Marks) -> [bool; 5] {
    [
        marks.bold,
        marks.italic,
        marks.delete,
        marks.highlight,
        marks.code,
    ]
}

/// 选区内所有可见文本都带该格式才点亮（忽略对象/空白）。
fn format_activity(state: &RichEditorState) -> [bool; 5] {
    let mut any = [false; 5];
    let mut all = [true; 5];
    for (index, block) in state.blocks.iter().enumerate() {
        if !block.editable {
            continue;
        }
        let Some(range) = geometry::block_selection(state, index) else {
            continue;
        };
        for run in &block.runs {
            if run.marks.inline.is_some() {
                continue;
            }
            let lo = range.start.max(run.range.start);
            let hi = range.end.min(run.range.end);
            if lo >= hi {
                continue;
            }
            let visible = block.text.get(lo..hi).is_some_and(|slice| {
                slice
                    .chars()
                    .any(|ch| !ch.is_whitespace() && ch != OBJECT_CHAR)
            });
            if !visible {
                continue;
            }
            let flags = marks_flags(&run.marks);
            for i in 0..5 {
                any[i] = true;
                if !flags[i] {
                    all[i] = false;
                }
            }
        }
    }
    let mut out = [false; 5];
    for i in 0..5 {
        out[i] = any[i] && all[i];
    }
    out
}

fn icon_button(ui: &mut Ui<'_>, icon: IconName, label: &str, active: bool) -> cpui::Response {
    let aria = label.to_owned();
    let response = ui
        .canvas(BTN, BTN)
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
            p.icon(icon, Rect::new(6.0, 6.0, 16.0, 16.0), ink);
        });
    ui.tooltip(&response, label);
    response
}

/// 选区内所有可见文本都带链接时点亮链接按钮。
fn link_active(state: &RichEditorState) -> bool {
    let mut any = false;
    for (index, block) in state.blocks.iter().enumerate() {
        if !block.editable {
            continue;
        }
        let Some(range) = geometry::block_selection(state, index) else {
            continue;
        };
        for run in &block.runs {
            if run.marks.inline.is_some() {
                continue;
            }
            let lo = range.start.max(run.range.start);
            let hi = range.end.min(run.range.end);
            if lo >= hi {
                continue;
            }
            if !block.text.get(lo..hi).is_some_and(|slice| {
                slice
                    .chars()
                    .any(|ch| !ch.is_whitespace() && ch != OBJECT_CHAR)
            }) {
                continue;
            }
            any = true;
            if run.marks.link.is_none() {
                return false;
            }
        }
    }
    any
}

/// 渲染选区浮动工具栏与展开的转换下拉（在编辑 canvas 之后调用）。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>, canvas: &cpui::Response) {
    sync(&mut app.rich_editor);
    if !toolbar_visible(&app.rich_editor) {
        return;
    }
    let state = &app.rich_editor;
    let Some(editor) = state.editor.as_ref() else {
        return;
    };
    let (start, end) = editor.doc.ordered_selection(&editor.selection);
    let fonts = ui.font_system().clone();
    let measure = |font: Font, text: &str| fonts.measure(font, text);
    let Some((sx, sy, slh)) = geometry::caret_geom_state(state, &start, &measure) else {
        return;
    };
    let end_geom = geometry::caret_geom_state(state, &end, &measure);
    let line_end = selection_line_end_x(state, &start, &measure).unwrap_or(sx + 1.0);
    let sel_right = match end_geom {
        Some((ex, ey, _)) if (ey - sy).abs() < 0.5 => ex.max(sx + 1.0),
        _ => line_end.max(sx + 1.0),
    };
    let center = (sx + sel_right) * 0.5;
    let active = format_activity(state);
    let link_lit = link_active(state);
    let convert_open = state.toolbar.convert_open;

    let theme = ui.theme();
    let font = Font::ui(theme.font_size);
    let convert_label = t!("richtext-menu-convert");
    let convert_w = (measure(font, convert_label) + 4.0 + 12.0 + 16.0).max(48.0);
    let width = PAD * 2.0 + BTN * 6.0 + GAP * 5.0 + SEP_W + SEP_GAP * 2.0 + convert_w;
    let height = BTN + PAD * 2.0;
    let rect = canvas.rect();
    let (win_w, win_h) = ui.window_size();
    let col_left = rect.x + state.col_x;
    let col_right = col_left + state.col_w;
    let min_x = col_left.min((win_w - width - 4.0).max(4.0));
    let max_x = (col_right - width).max(min_x);
    let x = (rect.x + center - width * 0.5).clamp(min_x, max_x);
    let view_top = rect.y + state.view_offset;
    let view_bottom = view_top + state.view_h.max(1.0);
    let end_bottom = match end_geom {
        Some((_, ey, elh)) => rect.y + ey + elh,
        None => rect.y + sy + slh,
    };
    let mut y = rect.y + sy - 8.0 - height;
    if y < view_top + 8.0 {
        y = end_bottom + 8.0;
    }
    let min_y = view_top + 8.0;
    let max_y = (view_bottom - height - 8.0).max(min_y);
    y = y.clamp(min_y, max_y);

    // 按下/拖动在本工具栏面板内：请求焦点回 canvas（非聚焦 canvas 按下会清焦点）。
    if let Some(pt) = ui.pointer()
        && (ui.input().pressed || ui.input().down)
        && Rect::new(x, y, width, height).contains(pt.0, pt.1)
    {
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }

    let format_items: [(IconName, String, FormatMark); 5] = [
        (
            IconName::Bold,
            t!("settings-editor-selection-bold").to_string(),
            FormatMark::Bold,
        ),
        (
            IconName::Italic,
            t!("settings-editor-selection-italic").to_string(),
            FormatMark::Italic,
        ),
        (
            IconName::Strikethrough,
            t!("settings-editor-selection-strike").to_string(),
            FormatMark::Delete,
        ),
        (
            IconName::Highlight,
            t!("settings-editor-selection-highlight").to_string(),
            FormatMark::Highlight,
        ),
        (
            IconName::Code,
            t!("settings-editor-selection-code").to_string(),
            FormatMark::Code,
        ),
    ];
    let link_label = t!("settings-editor-selection-link").to_string();
    let convert_aria = convert_label.to_string();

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
            for (index, (icon, label, mark)) in format_items.iter().enumerate() {
                let resp = icon_button(ui, *icon, label, active[index]);
                if resp.clicked() {
                    clicked_mark = Some(*mark);
                }
            }
            let link = icon_button(ui, IconName::Link, &link_label, link_lit);
            if link.clicked() {
                clicked_link = true;
            }
            ui.column()
                .w(SEP_W)
                .h(18.0)
                .mx(SEP_GAP)
                .bg(theme.border)
                .children(|_| {});
            let aria = convert_aria.clone();
            let cfont = font;
            let cw = convert_w;
            let resp = ui
                .canvas(cw, BTN)
                .aria_role(Role::Button)
                .aria_label(aria)
                .paint(move |p| {
                    let th = *p.theme();
                    let hovered = p.response().hovered() || p.response().pressed();
                    if convert_open {
                        p.rounded(
                            Rect::new(0.0, 0.0, cw, BTN),
                            6.0,
                            tokens::nav_fill(&th, 1.0),
                        );
                    } else if hovered {
                        p.rounded(
                            Rect::new(0.0, 0.0, cw, BTN),
                            6.0,
                            tokens::nav_fill(&th, 0.5),
                        );
                    }
                    let ink = if convert_open {
                        th.accent
                    } else {
                        th.foreground
                    };
                    let top = super::geometry::line_text_top(&fonts, cfont, 0.0, BTN);
                    p.text(cfont, (8.0, top), convert_label, ink);
                    p.icon(
                        IconName::ChevronDown,
                        Rect::new(cw - 18.0, (BTN - 12.0) * 0.5, 12.0, 12.0),
                        ink,
                    );
                });
            ui.tooltip(&resp, convert_label);
            if resp.clicked() {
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
        open_link_panel(app);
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
    let choices = menu_groups::convert_choices(app);
    if choices.is_empty() {
        return;
    }
    let rows: Vec<popup::Row> = choices
        .iter()
        .map(|choice| popup::Row {
            label: choice.label.to_owned(),
            icon: Some(choice.icon),
            disabled: choice.disabled,
        })
        .collect();
    let panel_h = popup::panel_height(rows.len(), win_h);
    let dx = trigger
        .x
        .clamp(4.0, (win_w - DROPDOWN_WIDTH - 4.0).max(4.0));
    let below = trigger.y + trigger.h + 4.0;
    let dy = if below + panel_h <= win_h - 4.0 {
        below
    } else {
        (trigger.y - 4.0 - panel_h).max(4.0)
    };
    if let Some(pt) = ui.pointer()
        && (ui.input().pressed || ui.input().down)
        && popup::panel_contains(dx, dy, DROPDOWN_WIDTH, panel_h, pt)
    {
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }
    // 全屏透明遮罩接住外部点击（关闭下拉不穿透）。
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
    let event = popup::render(
        ui,
        dx,
        dy,
        DROPDOWN_WIDTH,
        &rows,
        None,
        app.rich_editor.toolbar.first,
        win_h,
    );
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
