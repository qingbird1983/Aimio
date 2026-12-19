//! 富编辑页输入：鼠标选区（点击/拖选/双击选词/三击选块）、键盘移动与编辑、
//! IME 预编辑/提交（独立撤销步）、W1 结构编辑/输入规则、撤销/重做与滚动跟随。
//!
//! 所有文档修改都经 `aimio_richtext::RichEditor` 事务（纯函数规划 + 快照历史），
//! 完成后 `sync_rich_to_app` 把投影写回 `App.editor` 并刷新 dirty。

use aimio_richtext::{
    DocPos, DocSelection, EditKind, RichEditor, RuleTrigger, apply_block_rule, detect_block_rule,
};
use cpui::{CursorIcon, Font, FontSystem, Key, Response, Ui};

use crate::app::App;
use crate::preview::document_theme::ReadingStyle;

use super::command::{LangEdit, with_editor};
use super::display::DisplayKind;
use super::input_source::{normalize_newlines, source_backspace, source_delete, source_insert};
use super::{callout_panel, chrome, geometry, inline_panels, navigate, slash, table_scroll};

/// 输入规则应用：命中且触发键一致时执行转换（单步 Structure，保留两段撤销）。
fn apply_rule(editor: &mut RichEditor, trigger: RuleTrigger) -> bool {
    let caret = editor.selection.caret.clone();
    let Some(rule) = detect_block_rule(&editor.doc, &caret) else {
        return false;
    };
    if rule.trigger != trigger {
        return false;
    }
    match apply_block_rule(&editor.doc, &editor.selection, &caret, &rule) {
        Ok(plan) => {
            editor.apply(plan);
            true
        }
        Err(_) => false,
    }
}

pub(crate) fn handle_input(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &Response,
    scroll: &Response,
    style: &ReadingStyle,
    fonts: &FontSystem,
    previous_view_offset: f32,
) {
    let rect = canvas.rect();
    let pointer = ui.input().pointer;
    let pressed = ui.input().pressed;
    let down = ui.input().down;
    let shift = ui.input().shift;
    let focused = canvas.focused();
    app.rich_editor.focused = focused;
    if !focused {
        app.rich_editor.clear_pending();
    }
    let mut changed = false;
    let mut redraw = false;
    let mut task_clicked = false;

    // ---- 鼠标：任务框切换 / 聚焦落光标 / 拖选（边缘自动滚动）/ 双击选词 / 三击选块 ----
    if let Some(pt) = pointer {
        let inside =
            pt.0 >= rect.x && pt.0 <= rect.right() && pt.1 >= rect.y && pt.1 <= rect.bottom();
        if pressed && canvas.pressed() && inside {
            ui.focus(canvas);
            app.rich_editor.focused = true;
            let local_x = pt.0 - rect.x;
            let local_y = pt.1 - rect.y;
            if let Some(id) = table_scroll::hit_bar(&app.rich_editor, local_x, local_y) {
                app.rich_editor.table_drag = Some(id);
                table_scroll::drag_to(&mut app.rich_editor, id, local_x);
                app.rich_editor.dragging = None;
                redraw = true;
            } else if let Some(hit) = chrome::code_chrome_at(&app.rich_editor, local_x, local_y) {
                match hit {
                    chrome::CodeChrome::Language(id) => {
                        let value = app
                            .rich_editor
                            .blocks
                            .iter()
                            .find(|block| block.kind == DisplayKind::Code && block.own_id == id)
                            .and_then(|block| block.code_lang.clone())
                            .unwrap_or_default();
                        app.rich_editor.lang_edit = Some(LangEdit {
                            block: id,
                            value,
                            focus: true,
                        });
                    }
                    chrome::CodeChrome::Copy(id) => {
                        let text = app
                            .rich_editor
                            .blocks
                            .iter()
                            .find(|block| block.kind == DisplayKind::Code && block.own_id == id)
                            .map(|block| block.text.clone());
                        if let Some(text) = text {
                            ui.copy_text(text);
                            let now = ui.elapsed().as_millis() as u64;
                            app.rich_editor.copied_code = Some((id, now + 1200));
                        }
                    }
                }
                app.rich_editor.dragging = None;
                redraw = true;
            } else if let Some(id) = chrome::callout_head_at(&app.rich_editor, local_x, local_y) {
                callout_panel::open_callout(app, id);
                app.rich_editor.dragging = None;
                redraw = true;
            } else if let Some(id) =
                chrome::frontmatter_toggle_at(&app.rich_editor, local_x, local_y)
            {
                chrome::toggle_frontmatter(app, id);
                app.rich_editor.dragging = None;
                redraw = true;
            } else if let Some((pos, object)) =
                chrome::object_at_point(&app.rich_editor, fonts, local_x, local_y)
            {
                inline_panels::open_object_edit(app, pos.clone(), &object);
                if let Some(editor) = app.rich_editor.editor.as_mut() {
                    editor.select_caret(pos);
                }
                app.rich_editor.dragging = None;
                redraw = true;
            } else if let Some(item) = geometry::task_item_at(
                &app.rich_editor,
                style.typo.list.indent,
                style.typo.body.size,
                local_x,
                local_y,
            ) {
                let ok = with_editor(app, |editor| editor.toggle_task(item).is_ok());
                if ok {
                    changed = true;
                    app.rich_editor.follow = false;
                }
                app.rich_editor.dragging = None;
                task_clicked = true;
                redraw = true;
            } else {
                let pos = geometry::hit_pos(&app.rich_editor, fonts, local_x, local_y);
                if let Some(editor) = app.rich_editor.editor.as_mut() {
                    editor.select_caret(pos.clone());
                }
                app.rich_editor.dragging = Some(pos);
                app.rich_editor.preferred_x = None;
                app.rich_editor.follow = true;
                redraw = true;
            }
        } else if let Some(id) = app.rich_editor.table_drag
            && down
        {
            let local_x = pt.0 - rect.x;
            table_scroll::drag_to(&mut app.rich_editor, id, local_x);
            ui.focus(canvas);
            app.rich_editor.focused = true;
            redraw = true;
        } else if let Some(anchor) = app.rich_editor.dragging.clone()
            && down
        {
            // 拖到视口上下边缘时逐帧自动滚动并更新选区。
            let viewport = scroll.rect();
            let edge = 28.0;
            let offset = ui.scroll_offset(scroll);
            let max_offset = ui
                .scroll_metrics(scroll)
                .map_or(f32::MAX, |metrics| metrics.max_offset());
            let vy = pt.1 - viewport.y;
            let target = if vy < edge {
                (offset - 24.0).max(0.0)
            } else if vy > viewport.h - edge {
                (offset + 24.0).min(max_offset)
            } else {
                offset
            };
            if (target - offset).abs() > 0.5 {
                ui.set_scroll_offset(scroll, target);
                ui.request_repaint();
            }
            let pos = geometry::hit_pos(&app.rich_editor, fonts, pt.0 - rect.x, pt.1 - rect.y);
            if let Some(editor) = app.rich_editor.editor.as_mut() {
                // 显式拖选经 set_selection：清 pending 并断开输入合并组。
                editor.set_selection(DocSelection::new(anchor, pos));
            }
            redraw = true;
        }
        if !down {
            app.rich_editor.dragging = None;
            app.rich_editor.table_drag = None;
        }
        // 宽表横向滚动：指针在可滚表视口内时，横向 delta 或 Shift+纵向滚轮消费为表格偏移，
        // 并抵消 cpui 路由给外层页面滚动容器的纵向滚动。
        let wheel = ui.input().scroll;
        let wheel_x = ui.input().scroll_x;
        if inside && (wheel.abs() > 0.01 || wheel_x.abs() > 0.01) {
            let delta = if wheel_x.abs() > 0.01 {
                wheel_x
            } else if shift {
                wheel
            } else {
                0.0
            };
            let local_x = pt.0 - rect.x;
            let local_y = pt.1 - rect.y;
            if delta != 0.0
                && let Some(id) = table_scroll::table_at_point(&app.rich_editor, local_x, local_y)
                && table_scroll::scroll_by(&mut app.rich_editor, id, delta)
            {
                if wheel != 0.0 {
                    ui.set_scroll_offset(scroll, previous_view_offset);
                    app.rich_editor.view_offset = previous_view_offset;
                }
                ui.focus(canvas);
                app.rich_editor.focused = true;
                redraw = true;
            }
        }
    }
    if canvas.hovered() {
        ui.set_cursor(CursorIcon::Text);
    }
    if canvas.clicked() && !task_clicked {
        let pos = pointer.map_or_else(
            || {
                app.rich_editor
                    .editor
                    .as_ref()
                    .map(|editor| editor.doc.start_pos())
                    .unwrap_or_else(DocPos::start)
            },
            |pt| geometry::hit_pos(&app.rich_editor, fonts, pt.0 - rect.x, pt.1 - rect.y),
        );
        if canvas.clicks() >= 3 {
            navigate::select_block(app, &pos);
        } else if canvas.double_clicked() {
            navigate::select_word(app, &pos);
        }
        redraw = true;
    }
    if canvas.secondary_clicked()
        && let Some(pt) = pointer
    {
        let pos = geometry::hit_pos(&app.rich_editor, fonts, pt.0 - rect.x, pt.1 - rect.y);
        let inside_selection = app.rich_editor.editor.as_ref().is_some_and(|editor| {
            !editor.selection.is_empty()
                && navigate::selection_contains(&editor.doc, &editor.selection, &pos)
        });
        if !inside_selection && let Some(editor) = app.rich_editor.editor.as_mut() {
            editor.select_caret(pos);
        }
        ui.focus(canvas);
        app.rich_editor.focused = true;
        redraw = true;
    }

    // ---- 键盘与 IME ----
    if focused {
        if let Some(ime) = ui.ime_on(canvas) {
            let raw = ime.text().to_owned();
            let pasted = ime.pasted();
            let preedit = ime.preedit().to_owned();
            let was_composing = !app.rich_editor.last_preedit.is_empty();
            app.rich_editor.last_preedit = preedit;
            if !raw.is_empty() {
                let ok = if current_kind(app).is_some_and(DisplayKind::is_source) {
                    let kind = if pasted {
                        EditKind::Paste
                    } else if was_composing {
                        EditKind::Ime
                    } else {
                        EditKind::Typing
                    };
                    source_insert(app, &raw, kind)
                } else if pasted {
                    super::clipboard::paste_clipboard(app, &raw, false)
                } else if was_composing {
                    insert_text(app, &raw, true)
                } else {
                    insert_text(app, &raw, false)
                };
                changed |= ok;
            }
        } else {
            app.rich_editor.last_preedit.clear();
        }
        let keys: Vec<Key> = ui.input().keys.clone();
        for key in keys {
            redraw = true;
            if slash::intercept_key(app, key) {
                continue;
            }
            match key {
                Key::Backspace => {
                    let kind = current_kind(app);
                    let ok = if kind.is_some_and(DisplayKind::is_source) {
                        source_backspace(app)
                    } else if kind == Some(DisplayKind::TableCell) && current_caret_offset(app) == 0
                    {
                        let _ = navigate::table_step(app, false, false);
                        false
                    } else {
                        with_editor(app, |editor| editor.backspace().is_ok())
                    };
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Delete => {
                    let kind = current_kind(app);
                    let ok = if kind.is_some_and(DisplayKind::is_source) {
                        source_delete(app)
                    } else if kind == Some(DisplayKind::TableCell) && caret_at_end(app) {
                        let _ = navigate::table_step(app, true, false);
                        false
                    } else {
                        with_editor(app, |editor| editor.delete_forward().is_ok())
                    };
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Enter => {
                    if !shift && let Some((pos, object)) = chrome::selected_object(app) {
                        inline_panels::open_object_edit(app, pos, &object);
                        continue;
                    }
                    let kind = current_kind(app);
                    let ok = if kind.is_some_and(DisplayKind::is_source) {
                        source_insert(app, "\n", EditKind::Structure)
                    } else if kind == Some(DisplayKind::TableCell) && !shift {
                        navigate::table_enter(app).unwrap_or(false)
                    } else {
                        with_editor(app, |editor| {
                            if !shift && apply_rule(editor, RuleTrigger::Enter) {
                                return true;
                            }
                            editor.enter(shift).is_ok() || editor.split_at_caret().is_ok()
                        })
                    };
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Tab => {
                    ui.take_key(Key::Tab);
                    let kind = current_kind(app);
                    if kind.is_some_and(DisplayKind::is_source) {
                        changed |= source_insert(app, "    ", EditKind::Typing);
                    } else if kind == Some(DisplayKind::TableCell) {
                        let _ = navigate::table_step(app, !shift, shift);
                    } else {
                        let tabbed = with_editor(app, |editor| editor.tab(shift).is_ok());
                        if tabbed {
                            app.rich_editor.follow = true;
                            app.rich_editor.preferred_x = None;
                            changed = true;
                        }
                    }
                }
                Key::Undo => {
                    let ok = with_editor(app, RichEditor::undo);
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Redo => {
                    let ok = with_editor(app, RichEditor::redo);
                    if ok {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= ok;
                }
                Key::Copy => {
                    let _ = super::clipboard::copy_selection(app, ui, false);
                }
                Key::Cut => {
                    let cut = super::clipboard::copy_selection(app, ui, true);
                    if cut {
                        app.rich_editor.follow = true;
                        app.rich_editor.preferred_x = None;
                    }
                    changed |= cut;
                }
                Key::SelectAll => {
                    let _ = with_editor(app, |editor| {
                        editor.select_all();
                        true
                    });
                }
                Key::Left => navigate::move_horizontal(app, false, shift),
                Key::Right => navigate::move_horizontal(app, true, shift),
                Key::Up => navigate::move_vertical(app, fonts, false, shift),
                Key::Down => navigate::move_vertical(app, fonts, true, shift),
                Key::Home => navigate::move_line_edge(app, false, shift),
                Key::End => navigate::move_line_edge(app, true, shift),
                Key::Escape => {
                    if app.rich_editor.find.open {
                        super::find::close_and_refocus(app);
                    } else if super::toolbar::dismiss(app) {
                        // Esc 仅收起浮动工具栏，保留选区与编辑焦点直到下次选区变化。
                    } else {
                        ui.clear_focus();
                        app.rich_editor.focused = false;
                        app.rich_editor.last_preedit.clear();
                        app.rich_editor.clear_pending();
                    }
                }
                _ => {}
            }
        }
    }
    if changed {
        app.sync_rich_to_app();
        redraw = true;
    }
    if redraw {
        ui.request_repaint();
    }
}

fn current_kind(app: &App) -> Option<DisplayKind> {
    let state = &app.rich_editor;
    let editor = state.editor.as_ref()?;
    let index = geometry::find_display_block(state, &editor.selection.caret)?;
    state.blocks.get(index).map(|block| block.kind)
}

fn current_caret_offset(app: &App) -> usize {
    app.rich_editor
        .editor
        .as_ref()
        .map_or(0, |editor| editor.selection.caret.offset)
}

fn caret_at_end(app: &App) -> bool {
    let state = &app.rich_editor;
    let Some(editor) = state.editor.as_ref() else {
        return false;
    };
    geometry::find_display_block(state, &editor.selection.caret).is_some_and(|index| {
        state
            .blocks
            .get(index)
            .is_some_and(|block| editor.selection.caret.offset >= block.text.len())
    })
}

/// 输入文本（普通打字合并、IME 提交独立一步；换行/粘贴走 `paste_text`）；
/// 输入成功且结尾为空格/全角空格时检测并执行块级输入规则（两段撤销）。
fn insert_text(app: &mut App, raw: &str, ime_commit: bool) -> bool {
    let text = normalize_newlines(raw);
    if text.is_empty() {
        return false;
    }
    let can_rule = text.ends_with(' ') || text.ends_with('\u{3000}');
    let ok = with_editor(app, |editor| {
        let inserted = if ime_commit {
            editor.ime_commit(&text).is_ok()
        } else {
            editor.type_text(&text).is_ok()
        };
        if inserted && can_rule {
            let _ = apply_rule(editor, RuleTrigger::Type);
        }
        inserted
    });
    if ok {
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
        slash::after_text_input(app, &text);
    }
    ok
}

/// 输入/移动后把光标所在行滚入视口（上下留一行）；只在 `follow` 置位时执行。
pub(crate) fn scroll_caret_into_view(
    app: &mut App,
    ui: &mut Ui<'_>,
    scroll: &Response,
    fonts: &FontSystem,
) {
    let state = &mut app.rich_editor;
    if !state.follow {
        return;
    }
    let Some(editor) = state.editor.as_ref() else {
        state.follow = false;
        return;
    };
    let caret = editor.selection.caret.clone();
    if let Some(index) = geometry::find_display_block(state, &caret) {
        table_scroll::ensure_cell_visible(state, index);
    }
    let measure = |font: Font, text: &str| fonts.measure(font, text);
    let Some((_, cy, line_h)) = geometry::caret_geom_state(state, &caret, &measure) else {
        return;
    };
    if state.view_h <= 1.0 {
        state.follow = false;
        return;
    }
    state.follow = false;
    let offset = ui.scroll_offset(scroll);
    let margin = line_h.max(16.0);
    let target = if cy - margin < offset {
        (cy - margin).max(0.0)
    } else if cy + line_h + margin > offset + state.view_h {
        cy + line_h + margin - state.view_h
    } else {
        offset
    };
    if (target - offset).abs() > 0.5 {
        ui.set_scroll_offset(scroll, target);
    }
}
