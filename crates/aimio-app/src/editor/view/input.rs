//! 源码编辑器输入处理：IME/文本提交、编辑与移动键、剪贴板、鼠标选区、Tab 缩进（4 空格）、
//! 只读短路与光标滚动跟随。文字真源仍 `App.editor`，改动经 `editor::model`（可撤销）。

use aimio_editor::normalize_newlines;
use std::ops::Range;

use cpui::{CursorIcon, Key, Rect, Response, Ui};

use crate::app::App;
use crate::editor::layout::PAD_TOP;
use crate::editor::model::{self, Cursor, Join};
use crate::editor::view::ViewMetrics;

/// 命中坐标 → 全文字节偏移（`at`/`rect` 均为窗口逻辑坐标；canvas rect 已含滚动平移）。
fn hit(app: &App, ui: &Ui<'_>, view: &ViewMetrics, at: (f32, f32), rect: Rect) -> usize {
    let Some(layout) = app.source_editor.layout.as_ref() else {
        return 0;
    };
    let x = at.0 - rect.x - view.text_left;
    let y = at.1 - rect.y;
    let face = view.face;
    let measure = |s: &str| ui.font_system().measure(face, s);
    layout.hit(&app.editor, x, y, view.cell, &measure)
}

fn inside(pt: (f32, f32), rect: Rect) -> bool {
    pt.0 >= rect.x && pt.0 <= rect.right() && pt.1 >= rect.y && pt.1 <= rect.bottom()
}

fn char_class(ch: char) -> u8 {
    if ch.is_whitespace() {
        0
    } else if ch.is_alphanumeric() || ch == '_' {
        1
    } else {
        2
    }
}

/// 双击选词：光标处的连续同类字符（空白 / 词 / 标点，中文按字母类）。
fn word_range_at(text: &str, pos: usize) -> Range<usize> {
    let pos = model::clamp_pos(text, pos);
    let before = text[..pos].chars().next_back();
    let after = text[pos..].chars().next();
    let class = match before.map(char_class) {
        Some(0) | None => match after.map(char_class) {
            Some(c) if c != 0 => c,
            Some(_) => 0,
            None => return pos..pos,
        },
        Some(c) => c,
    };
    let mut start = pos;
    let mut end = pos;
    while let Some(ch) = text[..start].chars().next_back() {
        if char_class(ch) != class {
            break;
        }
        start -= ch.len_utf8();
    }
    while let Some(ch) = text[end..].chars().next() {
        if char_class(ch) != class {
            break;
        }
        end += ch.len_utf8();
    }
    start..end
}

fn move_caret(app: &mut App, pos: usize, shift: bool) {
    let pos = model::clamp_pos(&app.editor, pos);
    if shift {
        app.source_editor.cursor.caret = pos;
    } else {
        app.source_editor.cursor = Cursor::at(pos);
    }
    app.source_editor.preferred_x = None;
}

fn move_vertical(
    app: &mut App,
    ui: &Ui<'_>,
    view: &ViewMetrics,
    down: bool,
    shift: bool,
    rows: usize,
) {
    let target = {
        let Some(layout) = app.source_editor.layout.as_ref() else {
            return;
        };
        if layout.lines.is_empty() {
            return;
        }
        let face = view.face;
        let measure = |s: &str| ui.font_system().measure(face, s);
        let (caret_x, row) = layout.caret_x(
            &app.editor,
            app.source_editor.cursor.caret,
            view.cell,
            &measure,
        );
        let x = app.source_editor.preferred_x.unwrap_or(caret_x);
        let last = layout.lines.len() - 1;
        let target_row = if down {
            row.saturating_add(rows).min(last)
        } else {
            row.saturating_sub(rows)
        };
        // 超出首/末视觉行：移到文首/文末。
        let pos = if down && row == last {
            app.editor.len()
        } else if !down && row == 0 {
            0
        } else {
            layout.pos_at_row(&app.editor, x, target_row, view.cell, &measure)
        };
        (pos, x)
    };
    move_caret(app, target.0, shift);
    app.source_editor.preferred_x = Some(target.1);
}

fn insert_text(app: &mut App, with: &str, join: Join) -> bool {
    let state = &mut app.source_editor;
    let text = &mut app.editor;
    state.cursor.clamp(text);
    let range = if state.cursor.has_selection() {
        state.cursor.selection()
    } else {
        let caret = state.cursor.caret;
        caret..caret
    };
    state.replace(text, range, with, join)
}

fn delete_key(app: &mut App, backspace: bool) -> bool {
    let state = &mut app.source_editor;
    let text = &mut app.editor;
    state.cursor.clamp(text);
    if state.cursor.has_selection() {
        let selection = state.cursor.selection();
        return state.replace(text, selection, "", Join::Never);
    }
    let caret = state.cursor.caret;
    // CRLF 的 `\r`/`\n` 是一个换行整体：退格/删除都整体删掉，不留下半截换行
    // （审计 45·6；光标异常落在 `\r|\n` 之间时同样整体删除）。
    if caret > 0
        && caret < text.len()
        && text.as_bytes()[caret - 1] == b'\r'
        && text.as_bytes()[caret] == b'\n'
    {
        return state.replace(text, caret - 1..caret + 1, "", Join::Deleting);
    }
    let range = if backspace {
        model::prev_boundary(text, caret)..caret
    } else {
        caret..model::next_boundary(text, caret)
    };
    if range.is_empty() {
        return false;
    }
    state.replace(text, range, "", Join::Deleting)
}

/// 每帧输入处理：鼠标选区 → 文本/IME → 按键 → 剪贴板 → 聚焦/失焦与光标跟随。
pub(crate) fn handle_input(app: &mut App, ui: &mut Ui<'_>, canvas: &Response, view: &ViewMetrics) {
    let focused = canvas.focused();
    app.source_editor.focused = focused;
    let rect = canvas.rect();
    let pointer = ui.input().pointer;
    let pressed = ui.input().pressed;
    let down = ui.input().down;
    let shift = ui.input().shift;
    let readonly = app.source_editor.readonly;
    let before = (app.source_editor.rev, app.source_editor.cursor);

    // 鼠标：按下聚焦并定位 / 开始拖拽；按住移动扩选；松开结束。
    if let Some(pt) = pointer {
        // 只有画布本身接到这次按下（未被菜单/浮层盖住）才开始定位/拖选。
        if pressed && canvas.pressed() && inside(pt, rect) {
            ui.focus(canvas);
            app.source_editor.focused = true;
            let pos = hit(app, ui, view, pt, rect);
            app.source_editor.cursor = Cursor::at(pos);
            app.source_editor.dragging = true;
            app.source_editor.drag_anchor = Some(pos);
            app.source_editor.preferred_x = None;
        } else if app.source_editor.dragging
            && down
            && let Some(anchor) = app.source_editor.drag_anchor
        {
            let pos = hit(app, ui, view, pt, rect);
            app.source_editor.cursor = Cursor { anchor, caret: pos };
            app.source_editor.preferred_x = None;
        }
        if !down && app.source_editor.dragging {
            app.source_editor.dragging = false;
            app.source_editor.drag_anchor = None;
        }
    }
    if canvas.hovered() {
        ui.set_cursor(CursorIcon::Text);
    }
    // 双击选词 / 三击选行（release 帧）。
    if canvas.clicked() {
        let pos = hit(app, ui, view, pointer.unwrap_or((rect.x, rect.y)), rect);
        if canvas.clicks() >= 3 {
            let line = app.source_editor.logical_line(&app.editor, pos);
            app.source_editor.select(line);
        } else if canvas.double_clicked() {
            let word = word_range_at(&app.editor, pos);
            app.source_editor.select(word);
        }
    }
    // 右键：落在选区外时定位光标并聚焦（菜单里的选区命令依赖聚焦态）。
    if canvas.secondary_clicked()
        && let Some(pt) = pointer
    {
        let pos = hit(app, ui, view, pt, rect);
        let selection = app.source_editor.cursor.selection();
        if selection.is_empty() || !selection.contains(&pos) {
            app.source_editor.cursor = Cursor::at(pos);
        }
        ui.focus(canvas);
        app.source_editor.focused = true;
    }

    let mut clear_focus = false;
    if focused {
        use crate::editor::commands::EditorCommand;
        // 1. 提交文本 / 粘贴（IME 组合见视图绘制；此处只取已提交文本）。
        //    粘贴走共享命令层（与右键菜单「粘贴」同一实现）。
        let incoming = ui
            .ime_on(canvas)
            .map(|ime| (ime.text().to_owned(), ime.pasted()));
        if let Some((raw, pasted)) = incoming
            && !raw.is_empty()
        {
            if pasted {
                app.run_editor_command(ui, EditorCommand::Paste, Some(&raw));
            } else if !readonly {
                let text = normalize_newlines(&raw);
                insert_text(app, &text, Join::Typing);
            }
        }
        // 2. 按键序列（按到达顺序处理）。
        let keys: Vec<Key> = ui.input().keys.clone();
        for key in keys {
            match key {
                Key::Tab => {
                    if !readonly {
                        let state = &mut app.source_editor;
                        let text = &mut app.editor;
                        if shift {
                            state.outdent(text);
                        } else {
                            state.indent(text);
                        }
                        // 已消费：不 take 会被 cpui 焦点导航带走。
                        ui.take_key(Key::Tab);
                    }
                }
                Key::Backspace if !readonly => {
                    delete_key(app, true);
                }
                Key::Delete if !readonly => {
                    delete_key(app, false);
                }
                Key::Enter if !readonly => {
                    let newline = aimio_editor::preferred_newline(&app.editor);
                    insert_text(app, newline, Join::Typing);
                }
                Key::Undo => {
                    app.run_editor_command(ui, EditorCommand::Undo, None);
                }
                Key::Redo => {
                    app.run_editor_command(ui, EditorCommand::Redo, None);
                }
                Key::Copy => {
                    app.run_editor_command(ui, EditorCommand::Copy, None);
                }
                Key::Cut => {
                    app.run_editor_command(ui, EditorCommand::Cut, None);
                }
                Key::SelectAll => {
                    app.run_editor_command(ui, EditorCommand::SelectAll, None);
                }
                Key::Left | Key::Right => {
                    let right = key == Key::Right;
                    let state = &mut app.source_editor;
                    if state.cursor.has_selection() && !shift {
                        let selection = state.cursor.selection();
                        state.cursor = Cursor::at(if right {
                            selection.end
                        } else {
                            selection.start
                        });
                        state.preferred_x = None;
                    } else {
                        let from = model::clamp_pos(&app.editor, state.cursor.caret);
                        let to = if right {
                            model::next_boundary(&app.editor, from)
                        } else {
                            model::prev_boundary(&app.editor, from)
                        };
                        state.preferred_x = None;
                        if shift {
                            state.cursor.caret = to;
                        } else {
                            state.cursor = Cursor::at(to);
                        }
                    }
                }
                Key::WordLeft | Key::WordRight => {
                    let right = key == Key::WordRight;
                    let state = &mut app.source_editor;
                    let from = model::clamp_pos(&app.editor, state.cursor.caret);
                    let to = if right {
                        model::word_right(&app.editor, from)
                    } else {
                        model::word_left(&app.editor, from)
                    };
                    move_caret(app, to, shift);
                }
                Key::Home | Key::End => {
                    let caret = app.source_editor.cursor.caret;
                    let line = app.source_editor.logical_line(&app.editor, caret);
                    move_caret(
                        app,
                        if key == Key::Home {
                            line.start
                        } else {
                            line.end
                        },
                        shift,
                    );
                }
                Key::Up | Key::Down => {
                    move_vertical(app, ui, view, key == Key::Down, shift, 1);
                }
                Key::PageUp | Key::PageDown => {
                    let page = ((view.view_h / view.line_h).floor() as usize).max(1);
                    move_vertical(app, ui, view, key == Key::PageDown, shift, page);
                }
                Key::Escape => clear_focus = true,
                _ => {}
            }
        }
        if clear_focus {
            ui.clear_focus();
        }
    }
    if (app.source_editor.rev, app.source_editor.cursor) != before {
        app.source_editor.follow = true;
    }
    if app.source_editor.rev != before.0 {
        app.dirty = app.editor != app.saved_text;
    }
}

/// 输入/移动后把光标所在视觉行滚入视口（上下留一行）；只在 `follow` 置位时执行，
/// 滚轮滚动不会触发，避免与用户滚动打架。
pub(crate) fn scroll_caret_into_view(
    app: &mut App,
    ui: &mut Ui<'_>,
    scroll: &Response,
    view: &ViewMetrics,
) {
    if !app.source_editor.follow || view.view_h <= 1.0 {
        return;
    }
    // 编辑刚把 layout 清空时保留 follow：排版下一帧开头重建后再滚，否则底行
    // 打字/折行越界后永远不跟光标（审计 20·2）。
    let Some(layout) = app.source_editor.layout.as_ref() else {
        return;
    };
    app.source_editor.follow = false;
    let row = layout.row_of(app.source_editor.cursor.caret);
    let top = PAD_TOP + row as f32 * view.line_h;
    let bottom = top + view.line_h;
    let offset = ui.scroll_offset(scroll);
    let margin = view.line_h;
    let target = if top - margin < offset {
        (top - margin).max(0.0)
    } else if bottom + margin > offset + view.view_h {
        bottom + margin - view.view_h
    } else {
        offset
    };
    if (target - offset).abs() > 0.5 {
        ui.set_scroll_offset(scroll, target);
    }
}
