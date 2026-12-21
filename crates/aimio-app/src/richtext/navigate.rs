//! 富编辑页光标移动与选区：左右/上下/行首尾、双击选词、三击选块（纯状态操作，不改文档）。

use std::ops::Range;

use aimio_richtext::{DocPos, DocSelection, TableEdit};
use cpui::{Font, FontSystem};

use crate::app::App;

use super::{RichEditorState, geometry, layout};

fn apply_caret_move(app: &mut App, pos: DocPos, shift: bool, preferred_x: Option<f32>) {
    let state = &mut app.rich_editor;
    if let Some(editor) = state.editor.as_mut() {
        let selection = if shift {
            DocSelection::new(editor.selection.anchor.clone(), pos)
        } else {
            DocSelection::caret(pos)
        };
        // 显式移动/扩选统一走 set_selection：清 pending 并断开输入合并组。
        editor.set_selection(selection);
    }
    state.preferred_x = preferred_x;
    state.follow = true;
}

fn neighbor_editable(state: &RichEditorState, index: usize, forward: bool) -> Option<usize> {
    if forward {
        (index + 1..state.blocks.len()).find(|&i| state.blocks[i].editable)
    } else {
        (0..index).rev().find(|&i| state.blocks[i].editable)
    }
}

pub(super) fn move_horizontal(app: &mut App, right: bool, shift: bool) {
    let target = {
        let state = &app.rich_editor;
        let Some(editor) = state.editor.as_ref() else {
            return;
        };
        if !shift && !editor.selection.is_empty() {
            let (start, end) = editor.doc.ordered_selection(&editor.selection);
            Some(if right { end } else { start })
        } else {
            let caret = &editor.selection.caret;
            geometry::find_display_block(state, caret).and_then(|index| {
                let block = &state.blocks[index];
                let at = caret.offset.min(block.text.len());
                let to = if right {
                    next_boundary(&block.text, at)
                } else {
                    prev_boundary(&block.text, at)
                };
                if to != at {
                    Some(DocPos {
                        block: block.id,
                        path: block.path.clone(),
                        offset: to,
                    })
                } else {
                    neighbor_editable(state, index, right).map(|other| {
                        let target = &state.blocks[other];
                        DocPos {
                            block: target.id,
                            path: target.path.clone(),
                            offset: if right { 0 } else { target.text.len() },
                        }
                    })
                }
            })
        }
    };
    if let Some(pos) = target {
        apply_caret_move(app, pos, shift, None);
    }
}

/// 光标端点在表格单元格：上下按同列移动（row ± 1；越界到表前后最近可编辑叶，
/// 没有则到本表首/末格）。
fn table_vertical_target(state: &RichEditorState, pos: &DocPos, down: bool) -> Option<DocPos> {
    let (table_id, row, col, _cols) = geometry::current_table_cell(state, pos)?;
    if down {
        if let Some(target) = state.blocks.iter().find(|block| {
            block.own_id == table_id
                && block
                    .table
                    .as_ref()
                    .is_some_and(|meta| meta.row == row + 1 && meta.col == col)
        }) {
            let mut offset = pos.offset.min(target.text.len());
            while offset > 0 && !target.text.is_char_boundary(offset) {
                offset -= 1;
            }
            return Some(DocPos {
                block: target.id,
                path: target.path.clone(),
                offset,
            });
        }
    } else if row > 0
        && let Some(target) = state.blocks.iter().find(|block| {
            block.own_id == table_id
                && block
                    .table
                    .as_ref()
                    .is_some_and(|meta| meta.row == row - 1 && meta.col == col)
        })
    {
        let mut offset = pos.offset.min(target.text.len());
        while offset > 0 && !target.text.is_char_boundary(offset) {
            offset -= 1;
        }
        return Some(DocPos {
            block: target.id,
            path: target.path.clone(),
            offset,
        });
    }
    let index = geometry::find_display_block(state, pos)?;
    let mut start = index;
    while start > 0
        && state.blocks[start - 1].own_id == table_id
        && state.blocks[start - 1].table.is_some()
    {
        start -= 1;
    }
    let mut end = index;
    while end + 1 < state.blocks.len()
        && state.blocks[end + 1].own_id == table_id
        && state.blocks[end + 1].table.is_some()
    {
        end += 1;
    }
    if down {
        if let Some(target) = (end + 1..state.blocks.len()).find(|&i| state.blocks[i].editable) {
            let block = &state.blocks[target];
            return Some(DocPos {
                block: block.id,
                path: block.path.clone(),
                offset: 0,
            });
        }
        let last = (start..=end)
            .rev()
            .find(|&i| state.blocks[i].table.is_some())?;
        let block = &state.blocks[last];
        return Some(DocPos {
            block: block.id,
            path: block.path.clone(),
            offset: block.text.len(),
        });
    }
    if let Some(target) = (0..start).rev().find(|&i| state.blocks[i].editable) {
        let block = &state.blocks[target];
        return Some(DocPos {
            block: block.id,
            path: block.path.clone(),
            offset: block.text.len(),
        });
    }
    let first = (start..=end).find(|&i| state.blocks[i].table.is_some())?;
    let block = &state.blocks[first];
    Some(DocPos {
        block: block.id,
        path: block.path.clone(),
        offset: 0,
    })
}

pub(super) fn move_vertical(app: &mut App, fonts: &FontSystem, down: bool, shift: bool) {
    // 表格单元格：上下同列移动（Shift 扩选跨格；表头向上/末行向下按越界规则）。
    let table_target = {
        let state = &app.rich_editor;
        let Some(editor) = state.editor.as_ref() else {
            return;
        };
        let pos = if !shift && !editor.selection.is_empty() {
            let (start, end) = editor.doc.ordered_selection(&editor.selection);
            if down { end } else { start }
        } else {
            editor.selection.caret.clone()
        };
        table_vertical_target(state, &pos, down)
    };
    if let Some(pos) = table_target {
        apply_caret_move(app, pos, shift, None);
        return;
    }
    let measure = |font: Font, text: &str| fonts.measure(font, text);
    let target = {
        let state = &app.rich_editor;
        let Some(editor) = state.editor.as_ref() else {
            return;
        };
        let pos = if !shift && !editor.selection.is_empty() {
            let (start, end) = editor.doc.ordered_selection(&editor.selection);
            if down { end } else { start }
        } else {
            editor.selection.caret.clone()
        };
        let Some(index) = geometry::find_display_block(state, &pos) else {
            return;
        };
        let block = &state.blocks[index];
        let Some(cached) = state.cache.get(&block.key) else {
            return;
        };
        if cached.rev != block.rev {
            return;
        }
        let block_layout = &cached.layout;
        let origin_y = state.ys.get(index).copied().unwrap_or(0.0);
        let (cx, cy, _) = geometry::caret_geom_in_block(
            state.col_x,
            origin_y,
            block_layout,
            &block.text,
            pos.offset,
            &measure,
        );
        let px = state.preferred_x.unwrap_or(cx);
        let rows = block_layout.lines.len();
        if rows == 0 {
            return;
        }
        let row = (((cy - origin_y - block_layout.top_pad) / block_layout.line_h.max(1.0)).round()
            as usize)
            .min(rows - 1);
        let hit_in_block = |index: usize, line_index: usize| -> Option<usize> {
            let block = &state.blocks[index];
            let cached = state.cache.get(&block.key)?;
            if cached.rev != block.rev {
                return None;
            }
            let layout = &cached.layout;
            let line = layout.lines.get(line_index)?;
            let local_x = px - (state.col_x + layout.text_x + line.x);
            let measure = |font: aimio_markdown::scene::FontSpec, text: &str| {
                fonts.measure(crate::md_base::cpui_font(&font), text)
            };
            Some(layout::hit_line(
                &measure,
                &block.text,
                &layout.spans,
                line,
                local_x,
            ))
        };
        if down {
            if row + 1 < rows {
                hit_in_block(index, row + 1).map(|offset| (index, offset, px))
            } else {
                neighbor_editable(state, index, true).map(|other| {
                    let offset = hit_in_block(other, 0).unwrap_or(0);
                    (other, offset, px)
                })
            }
        } else if row > 0 {
            hit_in_block(index, row - 1).map(|offset| (index, offset, px))
        } else {
            neighbor_editable(state, index, false).map(|other| {
                let lines = state
                    .cache
                    .get(&state.blocks[other].key)
                    .map(|cached| cached.layout.lines.len())
                    .unwrap_or(0);
                let offset = if lines > 0 {
                    hit_in_block(other, lines - 1).unwrap_or(state.blocks[other].text.len())
                } else {
                    state.blocks[other].text.len()
                };
                (other, offset, px)
            })
        }
    };
    if let Some((index, offset, px)) = target {
        let pos = {
            let state = &app.rich_editor;
            let block = &state.blocks[index];
            DocPos {
                block: block.id,
                path: block.path.clone(),
                offset,
            }
        };
        apply_caret_move(app, pos, shift, Some(px));
    }
}

pub(super) fn move_line_edge(app: &mut App, end: bool, shift: bool) {
    let target = {
        let state = &app.rich_editor;
        let Some(editor) = state.editor.as_ref() else {
            return;
        };
        let caret = &editor.selection.caret;
        geometry::find_display_block(state, caret).and_then(|index| {
            let block = &state.blocks[index];
            let cached = state.cache.get(&block.key)?;
            let line = layout::line_for_offset(&cached.layout.lines, caret.offset).1;
            let offset = if end {
                line.range.end
            } else {
                line.range.start
            };
            Some(DocPos {
                block: block.id,
                path: block.path.clone(),
                offset: offset.min(block.text.len()),
            })
        })
    };
    if let Some(pos) = target {
        apply_caret_move(app, pos, shift, None);
    }
}

pub(super) fn select_word(app: &mut App, pos: &DocPos) {
    let selection = {
        let state = &app.rich_editor;
        geometry::find_display_block(state, pos).map(|index| {
            let block = &state.blocks[index];
            let range = word_range(&block.text, pos.offset);
            DocSelection::new(
                DocPos {
                    block: block.id,
                    path: block.path.clone(),
                    offset: range.start,
                },
                DocPos {
                    block: block.id,
                    path: block.path.clone(),
                    offset: range.end,
                },
            )
        })
    };
    if let Some(selection) = selection {
        apply_selection(app, selection);
    }
}

pub(super) fn select_block(app: &mut App, pos: &DocPos) {
    let selection = {
        let state = &app.rich_editor;
        geometry::find_display_block(state, pos).map(|index| {
            let block = &state.blocks[index];
            let path = block.path.clone();
            (
                DocPos {
                    block: block.id,
                    path: path.clone(),
                    offset: 0,
                },
                DocPos {
                    block: block.id,
                    path,
                    offset: block.text.len(),
                },
            )
        })
    };
    if let Some((anchor, caret)) = selection {
        apply_selection(app, DocSelection::new(anchor, caret));
    }
}

fn apply_selection(app: &mut App, selection: DocSelection) {
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.set_selection(selection);
    }
    app.rich_editor.preferred_x = None;
}

/// Tab / Shift+Tab 在表格单元格间移动（同一表格内，选住目标单元格内容）。
pub(super) fn table_step(app: &mut App, forward: bool, shift: bool) -> bool {
    let selection = {
        let state = &app.rich_editor;
        let Some(editor) = state.editor.as_ref() else {
            return false;
        };
        let Some(index) = geometry::find_display_block(state, &editor.selection.caret) else {
            return false;
        };
        let block = &state.blocks[index];
        if block.table.is_none() {
            return false;
        }
        let table_id = block.own_id;
        let next = if forward {
            (index + 1..state.blocks.len())
                .find(|&i| state.blocks[i].own_id == table_id && state.blocks[i].table.is_some())
        } else {
            (0..index)
                .rev()
                .find(|&i| state.blocks[i].own_id == table_id && state.blocks[i].table.is_some())
        };
        next.map(|other| {
            let target = &state.blocks[other];
            DocSelection::new(
                DocPos {
                    block: target.id,
                    path: target.path.clone(),
                    offset: 0,
                },
                DocPos {
                    block: target.id,
                    path: target.path.clone(),
                    offset: target.text.len(),
                },
            )
        })
    };
    let Some(selection) = selection else {
        return false;
    };
    let _ = shift;
    apply_selection(app, selection);
    app.rich_editor.follow = true;
    true
}

/// Enter 在表格内：同列下一行；已在末行则插入新行（返回 Some(是否改了文档)）。
pub(super) fn table_enter(app: &mut App) -> Option<bool> {
    let (block_id, row, col, cols, offset) = {
        let state = &app.rich_editor;
        let editor = state.editor.as_ref()?;
        let index = geometry::find_display_block(state, &editor.selection.caret)?;
        let block = &state.blocks[index];
        let meta = block.table.as_ref()?;
        (
            block.own_id,
            meta.row,
            meta.col,
            meta.cols,
            editor.selection.caret.offset,
        )
    };
    let next = {
        let state = &app.rich_editor;
        state.blocks.iter().find_map(|block| {
            let meta = block.table.as_ref()?;
            (block.own_id == block_id && meta.row == row + 1 && meta.col == col).then(|| {
                let offset = offset.min(block.text.len());
                DocPos {
                    block: block.id,
                    path: block.path.clone(),
                    offset,
                }
            })
        })
    };
    if let Some(pos) = next {
        apply_caret_move(app, pos, false, None);
        return Some(false);
    }
    let ok = app.rich_editor.editor.as_mut().is_some_and(|editor| {
        editor
            .edit_table(
                block_id,
                row,
                col.min(cols.max(1) - 1),
                TableEdit::InsertRowBelow,
            )
            .is_ok()
    });
    if ok {
        app.sync_rich_to_app();
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
    Some(ok)
}

pub(super) fn selection_contains(
    doc: &aimio_richtext::RichDoc,
    selection: &DocSelection,
    pos: &DocPos,
) -> bool {
    use std::cmp::Ordering;
    let (start, end) = doc.ordered_selection(selection);
    doc.cmp_pos(pos, &start) != Ordering::Less && doc.cmp_pos(pos, &end) != Ordering::Greater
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

fn word_range(text: &str, pos: usize) -> Range<usize> {
    let pos = clamp_boundary(text, pos);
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

fn clamp_boundary(text: &str, offset: usize) -> usize {
    let mut at = offset.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn prev_boundary(text: &str, at: usize) -> usize {
    let mut pos = clamp_boundary(text, at);
    if pos == 0 {
        return 0;
    }
    pos -= 1;
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn next_boundary(text: &str, at: usize) -> usize {
    let mut pos = clamp_boundary(text, at);
    if pos >= text.len() {
        return text.len();
    }
    pos += 1;
    while pos < text.len() && !text.is_char_boundary(pos) {
        pos += 1;
    }
    pos
}
