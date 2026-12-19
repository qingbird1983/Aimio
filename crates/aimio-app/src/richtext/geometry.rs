//! 富编辑页几何：块定位、命中、光标矩形与选区交集（布局数据由 `layout` 生成）。

use std::ops::Range;

use aimio_richtext::{BlockId, DocPos};
use cpui::{Font, FontSystem};

use super::RichEditorState;
use super::display::{DisplayBlock, Marker};
use super::layout::{BlockLayout, hit_line, line_for_offset, measure_range};

pub(crate) fn find_display_block(state: &RichEditorState, pos: &DocPos) -> Option<usize> {
    state
        .blocks
        .iter()
        .position(|block| block.editable && block.id == pos.block && block.path == pos.path)
}

pub(crate) fn doc_pos(block: &DisplayBlock, offset: usize) -> DocPos {
    DocPos {
        block: block.id,
        path: block.path.clone(),
        offset,
    }
}

pub(crate) fn caret_geom_in_block(
    col_x: f32,
    origin_y: f32,
    layout: &BlockLayout,
    text: &str,
    offset: usize,
    measure: &dyn Fn(Font, &str) -> f32,
) -> (f32, f32, f32) {
    let (_, line) = line_for_offset(&layout.lines, offset);
    let start = line.range.start.min(text.len());
    let end = offset.clamp(start, line.range.end.min(text.len()));
    let x_local = measure_range(measure, &layout.spans, text, start..end);
    (
        col_x + layout.text_x + line.x + x_local,
        origin_y + layout.top_pad + line.top,
        layout.line_h,
    )
}

/// 当前光标几何（内容坐标）；布局缓存过期（编辑后同帧）时返回 `None` 等下一帧。
pub(crate) fn caret_geom_state(
    state: &RichEditorState,
    pos: &DocPos,
    measure: &dyn Fn(Font, &str) -> f32,
) -> Option<(f32, f32, f32)> {
    let index = find_display_block(state, pos)?;
    let block = state.blocks.get(index)?;
    let cached = state.cache.get(&block.key)?;
    if cached.rev != block.rev {
        return None;
    }
    let origin_y = *state.ys.get(index)?;
    let (mut x, y, h) = caret_geom_in_block(
        state.col_x,
        origin_y,
        &cached.layout,
        &block.text,
        pos.offset,
        measure,
    );
    // 表格单元格按表格横向偏移换算到视口坐标（与绘制/命中共用口径）。
    if block.table.is_some() {
        x -= state
            .tables
            .get(&block.own_id)
            .map_or(0.0, |table| table.offset_x);
    }
    Some((x, y, h))
}

/// 任务框矩形（内容坐标；绘制与命中同一口径；`indent` = 列表标记列宽）。
pub(crate) fn task_box(
    text_left: f32,
    content_top: f32,
    line_h: f32,
    indent: f32,
    body_size: f32,
) -> (f32, f32, f32) {
    let z = (body_size / 16.0).max(0.75);
    let size = 16.0 * z;
    let x = text_left - indent;
    let y = content_top + ((line_h - size) * 0.5).max(0.0);
    (x, y, size)
}

/// 命中任务框的任务列表项块 id（内容坐标；外扩 2px 便于点击）。
pub(crate) fn task_item_at(
    state: &RichEditorState,
    indent: f32,
    body_size: f32,
    x: f32,
    y: f32,
) -> Option<BlockId> {
    for (index, block) in state.blocks.iter().enumerate() {
        let Some(Marker::Task { item, .. }) = &block.marker else {
            continue;
        };
        let Some(cached) = state.cache.get(&block.key) else {
            continue;
        };
        if cached.rev != block.rev {
            continue;
        }
        let Some(&origin_y) = state.ys.get(index) else {
            continue;
        };
        let layout = &cached.layout;
        let (bx, by, size) = task_box(
            state.col_x + layout.text_x,
            origin_y + layout.top_pad,
            layout.line_h,
            indent,
            body_size,
        );
        let pad = 2.0;
        if x >= bx - pad && x <= bx + size + pad && y >= by - pad && y <= by + size + pad {
            return Some(*item);
        }
    }
    None
}

/// 内容坐标（canvas 局部，原点 = 内容顶）→ 文档位置；点击非可编辑复杂块落到相邻可编辑块边界。
pub(crate) fn hit_pos(state: &RichEditorState, fonts: &FontSystem, x: f32, y: f32) -> DocPos {
    if state.blocks.is_empty() {
        return DocPos::start();
    }
    let mut picked = state
        .ys
        .partition_point(|&top| top <= y)
        .saturating_sub(1)
        .min(state.blocks.len() - 1);
    // 表格单元格扁平堆叠：按 x 在同表格同行里选列（ys 同行共享行顶）；
    // 列 x 按表格横向偏移换算，先钳到表格视口内（只命中可见列）。
    if let Some(meta) = state.blocks[picked].table.as_ref() {
        let table_id = state.blocks[picked].own_id;
        let row = meta.row;
        if let Some(table) = state.tables.get(&table_id) {
            let offset = table.offset_x;
            let view_left = state.col_x + table.x;
            let view_right = view_left + table.viewport_w;
            let probe_x = x.clamp(view_left, view_right.max(view_left));
            let mut best: Option<(f32, usize)> = None;
            for (index, block) in state.blocks.iter().enumerate() {
                let Some(cell) = &block.table else {
                    continue;
                };
                if block.own_id != table_id || cell.row != row {
                    continue;
                }
                let Some(cached) = state.cache.get(&block.key) else {
                    continue;
                };
                let left = state.col_x + cached.layout.card_x - offset;
                let right = left + cached.layout.card_w;
                let dist = if probe_x < left {
                    left - probe_x
                } else if probe_x > right {
                    probe_x - right
                } else {
                    0.0
                };
                if best.is_none_or(|(nearest, _)| dist < nearest) {
                    best = Some((dist, index));
                }
            }
            if let Some((_, index)) = best {
                picked = index;
            }
        }
    }
    if !state.blocks[picked].editable {
        if let Some(index) = (picked + 1..state.blocks.len()).find(|&i| state.blocks[i].editable) {
            return doc_pos(&state.blocks[index], 0);
        }
        if let Some(index) = (0..picked).rev().find(|&i| state.blocks[i].editable) {
            let len = state.blocks[index].text.len();
            return doc_pos(&state.blocks[index], len);
        }
        return DocPos::start();
    }
    let block = &state.blocks[picked];
    let Some(cached) = state.cache.get(&block.key) else {
        return doc_pos(block, 0);
    };
    let layout = &cached.layout;
    if layout.lines.is_empty() {
        return doc_pos(block, 0);
    }
    let origin_y = state.ys.get(picked).copied().unwrap_or(0.0);
    let local_y = y - origin_y - layout.top_pad;
    let rows = layout.lines.len().max(1);
    let row = if local_y <= 0.0 {
        0
    } else {
        ((local_y / layout.line_h.max(1.0)).floor() as usize).min(rows - 1)
    };
    let line = &layout.lines[row.min(layout.lines.len().saturating_sub(1))];
    let local_x = x - (state.col_x + layout.text_x + line.x);
    let offset = hit_line(fonts, &block.text, &layout.spans, line, local_x);
    doc_pos(block, offset)
}

/// 某展示项与当前选区的交集（字节范围）；不在选区/不可编辑 → `None`。
pub(crate) fn block_selection(state: &RichEditorState, index: usize) -> Option<Range<usize>> {
    use std::cmp::Ordering;
    let editor = state.editor.as_ref()?;
    if editor.selection.is_empty() {
        return None;
    }
    let block = state.blocks.get(index)?;
    if !block.editable {
        return None;
    }
    let doc = &editor.doc;
    let (start, end) = doc.ordered_selection(&editor.selection);
    let block_start = DocPos {
        block: block.id,
        path: block.path.clone(),
        offset: 0,
    };
    let block_end = DocPos {
        block: block.id,
        path: block.path.clone(),
        offset: block.text.len(),
    };
    if doc.cmp_pos(&block_end, &start) == Ordering::Less
        || doc.cmp_pos(&block_start, &end) == Ordering::Greater
    {
        return None;
    }
    let from = if doc.cmp_pos(&start, &block_start) == Ordering::Greater {
        start.offset.min(block.text.len())
    } else {
        0
    };
    let to = if doc.cmp_pos(&end, &block_end) == Ordering::Less {
        end.offset.min(block.text.len())
    } else {
        block.text.len()
    };
    if from < to { Some(from..to) } else { None }
}

/// 当前光标所在表格单元格元信息：(表格块自身 id, row, col, cols)。
pub(crate) fn current_table_cell(
    state: &RichEditorState,
    pos: &DocPos,
) -> Option<(BlockId, usize, usize, usize)> {
    let index = find_display_block(state, pos)?;
    let block = state.blocks.get(index)?;
    let meta = block.table.as_ref()?;
    Some((block.own_id, meta.row, meta.col, meta.cols))
}

/// 选区覆盖的可见模型文本（按展示项；行内对象转可读 Markdown，叶块间以空行分隔）。
pub(crate) fn selection_text_state(
    state: &RichEditorState,
    selection: &aimio_richtext::DocSelection,
) -> String {
    use std::cmp::Ordering;
    let Some(editor) = state.editor.as_ref() else {
        return String::new();
    };
    let (start, end) = editor.doc.ordered_selection(selection);
    if start == end {
        return String::new();
    }
    let mut parts = Vec::new();
    for block in state.blocks.iter().filter(|block| block.editable) {
        let block_start = DocPos {
            block: block.id,
            path: block.path.clone(),
            offset: 0,
        };
        let block_end = DocPos {
            block: block.id,
            path: block.path.clone(),
            offset: block.text.len(),
        };
        if editor.doc.cmp_pos(&block_end, &start) == Ordering::Less
            || editor.doc.cmp_pos(&block_start, &end) == Ordering::Greater
        {
            continue;
        }
        let from = if editor.doc.cmp_pos(&start, &block_start) == Ordering::Greater {
            start.offset.min(block.text.len())
        } else {
            0
        };
        let to = if editor.doc.cmp_pos(&end, &block_end) == Ordering::Less {
            end.offset.min(block.text.len())
        } else {
            block.text.len()
        };
        if from < to {
            parts.push(selected_markdown(&block.text, &block.runs, from, to));
        }
    }
    parts.join("\n\n")
}

/// 文本切片按行内对象序列化为可读 Markdown（对象占位 `U+FFFC` 不外露）。
fn selected_markdown(text: &str, runs: &[aimio_richtext::Run], from: usize, to: usize) -> String {
    if runs.is_empty() {
        return text.get(from..to).unwrap_or_default().to_owned();
    }
    let mut out = String::new();
    for run in runs {
        let lo = from.max(run.range.start);
        let hi = to.min(run.range.end);
        if lo >= hi {
            continue;
        }
        if let Some(object) = &run.marks.inline {
            if lo == run.range.start && hi == run.range.end {
                out.push_str(&object_markdown(object));
            }
            continue;
        }
        if let Some(slice) = text.get(lo..hi) {
            out.push_str(slice);
        }
    }
    out
}

fn object_markdown(object: &aimio_richtext::InlineObject) -> String {
    use aimio_richtext::InlineObject;
    match object {
        InlineObject::Math(tex) => format!("${tex}$"),
        InlineObject::Image { url, alt, title } => {
            let alt = escape_link_text(alt);
            match title {
                Some(title) if !title.is_empty() => {
                    format!("![{alt}]({url} \"{}\")", title.replace('"', "\\\""))
                }
                _ => format!("![{alt}]({url})"),
            }
        }
        InlineObject::ImageRef {
            identifier,
            label,
            alt,
        } => format!(
            "![{}][{}]",
            escape_link_text(alt),
            label.as_deref().unwrap_or(identifier)
        ),
        InlineObject::FootnoteRef { identifier, label } => {
            format!("[^{}]", label.as_deref().unwrap_or(identifier))
        }
        InlineObject::RawHtml { raw } => raw.clone(),
        InlineObject::Break { .. } => "\n".to_owned(),
    }
}

fn escape_link_text(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
}
