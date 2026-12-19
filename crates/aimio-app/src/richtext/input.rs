//! 富编辑页输入：鼠标选区（点击/拖选/双击选词/三击选块）、键盘移动与编辑、
//! IME 预编辑/提交（独立撤销步）、撤销/重做、复制/剪切/粘贴与滚动跟随。
//!
//! 所有文档修改都经 `aimio_richtext::RichEditor` 事务（纯函数规划 + 快照历史），
//! 完成后 `sync_rich_to_app` 把投影写回 `App.editor` 并刷新 dirty。

use aimio_richtext::{DocPos, DocSelection, EditKind, RichEditor};
use cpui::{CursorIcon, Font, FontSystem, Key, Response, Ui};

use crate::app::App;
use crate::preview::document_theme::ReadingStyle;

use super::display::DisplayKind;
use super::{geometry, navigate};

pub(crate) fn handle_input(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &Response,
    scroll: &Response,
    style: &ReadingStyle,
    fonts: &FontSystem,
) {
    let rect = canvas.rect();
    let pointer = ui.input().pointer;
    let pressed = ui.input().pressed;
    let down = ui.input().down;
    let shift = ui.input().shift;
    let focused = canvas.focused();
    app.rich_editor.focused = focused;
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
            if let Some(item) = geometry::task_item_at(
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
                editor.selection = DocSelection::new(anchor, pos);
            }
            redraw = true;
        }
        if !down {
            app.rich_editor.dragging = None;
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
                    paste_text(app, &raw)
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
                        with_editor(app, |editor| editor.delete_backward().is_ok())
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
                    let kind = current_kind(app);
                    let ok = if kind.is_some_and(DisplayKind::is_source) {
                        source_insert(app, "\n", EditKind::Structure)
                    } else if kind == Some(DisplayKind::TableCell) {
                        navigate::table_enter(app).unwrap_or(false)
                    } else if kind == Some(DisplayKind::Code) {
                        with_editor(app, |editor| editor.type_text("\n").is_ok())
                    } else {
                        with_editor(app, |editor| editor.split_at_caret().is_ok())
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
                    if kind == Some(DisplayKind::Code) {
                        let ok = with_editor(app, |editor| editor.type_text("    ").is_ok());
                        changed |= ok;
                    } else if kind.is_some_and(DisplayKind::is_source) {
                        changed |= source_insert(app, "    ", EditKind::Typing);
                    } else if kind == Some(DisplayKind::TableCell) {
                        let _ = navigate::table_step(app, !shift, shift);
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
                    let _ = copy_selection(app, ui, false);
                }
                Key::Cut => {
                    let cut = copy_selection(app, ui, true);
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
                    ui.clear_focus();
                    app.rich_editor.focused = false;
                    app.rich_editor.last_preedit.clear();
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

fn with_editor(app: &mut App, action: impl FnOnce(&mut RichEditor) -> bool) -> bool {
    let Some(editor) = app.rich_editor.editor.as_mut() else {
        return false;
    };
    action(editor)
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

struct SourceCtx {
    block: aimio_richtext::BlockId,
    text: String,
    caret: usize,
    selection: Option<(usize, usize)>,
}

fn source_ctx(app: &App) -> Option<SourceCtx> {
    let state = &app.rich_editor;
    let editor = state.editor.as_ref()?;
    let index = geometry::find_display_block(state, &editor.selection.caret)?;
    let block = state.blocks.get(index)?;
    if !block.kind.is_source() {
        return None;
    }
    let caret = editor.selection.caret.offset.min(block.text.len());
    let selection = if editor.selection.is_empty() {
        None
    } else {
        let (start, end) = editor.doc.ordered_selection(&editor.selection);
        if start.block == block.id
            && end.block == block.id
            && start.path == aimio_richtext::PlacePath::Text
            && end.path == aimio_richtext::PlacePath::Text
        {
            let lo = start.offset.min(block.text.len());
            let hi = end.offset.min(block.text.len());
            Some((lo.min(hi), lo.max(hi)))
        } else {
            None
        }
    };
    Some(SourceCtx {
        block: block.id,
        text: block.text.clone(),
        caret,
        selection,
    })
}

fn source_apply(
    app: &mut App,
    block: aimio_richtext::BlockId,
    text: &str,
    caret: usize,
    kind: EditKind,
) -> bool {
    let ok = with_editor(app, |editor| {
        editor.edit_source_block(block, text, caret, kind).is_ok()
    });
    if ok {
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
    ok
}

fn source_insert(app: &mut App, raw: &str, kind: EditKind) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    let text = normalize_newlines(raw);
    let (lo, hi) = ctx.selection.unwrap_or((ctx.caret, ctx.caret));
    let lo = lo.min(ctx.text.len());
    let hi = hi.min(ctx.text.len()).max(lo);
    if !ctx.text.is_char_boundary(lo) || !ctx.text.is_char_boundary(hi) {
        return false;
    }
    let mut next = String::with_capacity(ctx.text.len() + text.len());
    next.push_str(&ctx.text[..lo]);
    next.push_str(&text);
    next.push_str(&ctx.text[hi..]);
    source_apply(app, ctx.block, &next, lo + text.len(), kind)
}

fn source_backspace(app: &mut App) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    if let Some((lo, hi)) = ctx.selection
        && lo < hi
    {
        let mut next = ctx.text.clone();
        next.replace_range(lo..hi, "");
        return source_apply(app, ctx.block, &next, lo, EditKind::Deleting);
    }
    if ctx.caret == 0 {
        return false;
    }
    let mut prev = ctx.caret - 1;
    while prev > 0 && !ctx.text.is_char_boundary(prev) {
        prev -= 1;
    }
    let mut next = ctx.text.clone();
    next.replace_range(prev..ctx.caret, "");
    source_apply(app, ctx.block, &next, prev, EditKind::Deleting)
}

fn source_delete(app: &mut App) -> bool {
    let Some(ctx) = source_ctx(app) else {
        return false;
    };
    if let Some((lo, hi)) = ctx.selection
        && lo < hi
    {
        let mut next = ctx.text.clone();
        next.replace_range(lo..hi, "");
        return source_apply(app, ctx.block, &next, lo, EditKind::Deleting);
    }
    if ctx.caret >= ctx.text.len() {
        return false;
    }
    let mut next = ctx.caret + 1;
    while next < ctx.text.len() && !ctx.text.is_char_boundary(next) {
        next += 1;
    }
    let mut text = ctx.text.clone();
    text.replace_range(ctx.caret..next, "");
    source_apply(app, ctx.block, &text, ctx.caret, EditKind::Deleting)
}

fn normalize_newlines(raw: &str) -> String {
    if raw.contains('\r') {
        raw.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        raw.to_owned()
    }
}

/// 粘贴文本（IME pasted 路径与右键粘贴共用）：多行转硬换行/空行分段，独立撤销步。
fn paste_text(app: &mut App, raw: &str) -> bool {
    let text = normalize_newlines(raw);
    if text.is_empty() {
        return false;
    }
    let ok = with_editor(app, |editor| editor.paste(&text).is_ok());
    if ok {
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
    ok
}

/// 输入文本（普通打字合并、IME 提交独立一步；换行/粘贴走 `paste_text`）。
fn insert_text(app: &mut App, raw: &str, ime_commit: bool) -> bool {
    let text = normalize_newlines(raw);
    if text.is_empty() {
        return false;
    }
    let ok = with_editor(app, |editor| {
        if ime_commit {
            editor.ime_commit(&text).is_ok()
        } else {
            editor.type_text(&text).is_ok()
        }
    });
    if ok {
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
    ok
}

pub(crate) fn copy_selection(app: &mut App, ui: &mut Ui<'_>, cut: bool) -> bool {
    let text = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| geometry::selection_text_state(&app.rich_editor, &editor.selection))
        .unwrap_or_default();
    if text.is_empty() {
        return false;
    }
    ui.copy_text(text);
    if !cut {
        return false;
    }
    if let Some(ctx) = source_ctx(app)
        && let Some((lo, hi)) = ctx.selection
        && lo < hi
    {
        let mut next = ctx.text.clone();
        next.replace_range(lo..hi, "");
        return source_apply(app, ctx.block, &next, lo, EditKind::Deleting);
    }
    with_editor(app, |editor| {
        editor.delete_selection(EditKind::Deleting).is_ok()
    })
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
