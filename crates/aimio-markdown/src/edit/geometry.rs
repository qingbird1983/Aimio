//! 编辑页几何查询（Phase-12 M4b，自 app `richtext/geometry.rs` 迁入核心并去 UI 状态）：
//! 块定位、命中、光标矩形、任务框与选区交集。纯逻辑由核心提供，app 只做状态适配。

use std::collections::HashMap;
use std::ops::Range;

use crate::document::{BlockId, DocPos, DocSelection, RichDoc};
use crate::scene::FontSpec as Font;

use super::boxes::TableBox;
use super::display::{DisplayBlock, Marker};
use super::inline::{hit_line, line_for_offset, measure_range};
use super::layout::{BlockLayout, CachedLayout};
use super::markup;

/// 定位可编辑展示项（按 `id` + `path`）。
pub fn find_display_block(blocks: &[DisplayBlock], pos: &DocPos) -> Option<usize> {
    blocks
        .iter()
        .position(|block| block.editable && block.id == pos.block && block.path == pos.path)
}

pub fn doc_pos(block: &DisplayBlock, offset: usize) -> DocPos {
    DocPos {
        block: block.id,
        path: block.path.clone(),
        offset,
    }
}

pub fn caret_geom_in_block(
    col_x: f32,
    origin_y: f32,
    layout: &BlockLayout,
    block: &DisplayBlock,
    offset: usize,
    measure: &dyn Fn(Font, &str) -> f32,
) -> (f32, f32, f32) {
    let display_offset = markup::display_offset(block, layout.markup_shown, offset);
    let (_, line) = line_for_offset(&layout.lines, display_offset);
    let text_len = layout.display_text.len();
    let start = line.range.start.min(text_len);
    let end = display_offset.clamp(start, line.range.end.min(text_len));
    let x_local = measure_range(measure, &layout.spans, &layout.display_text, start..end);
    (
        col_x + layout.text_x + line.x + x_local,
        origin_y + layout.top_pad + line.top,
        layout.line_h,
    )
}

/// 模型偏移所在的模型行范围（Home/End 行首行尾；标记不进入模型范围）。
pub fn line_model_range(block: &DisplayBlock, layout: &BlockLayout, offset: usize) -> Range<usize> {
    if layout.lines.is_empty() {
        return 0..0;
    }
    let display = markup::display_offset(block, layout.markup_shown, offset);
    let (_, line) = line_for_offset(&layout.lines, display);
    let start =
        markup::model_offset(block, layout.markup_shown, line.range.start).min(block.text.len());
    let end = markup::model_offset(block, layout.markup_shown, line.range.end)
        .min(block.text.len())
        .max(start);
    start..end
}

/// 模型偏移所在整行的右缘 x（相对文本左缘；含对齐偏移与行首标记）。
pub fn line_width_for_offset(
    block: &DisplayBlock,
    layout: &BlockLayout,
    offset: usize,
    measure: &dyn Fn(Font, &str) -> f32,
) -> Option<f32> {
    if layout.lines.is_empty() {
        return None;
    }
    let display = markup::display_offset(block, layout.markup_shown, offset);
    let (_, line) = line_for_offset(&layout.lines, display);
    Some(
        line.x
            + measure_range(
                measure,
                &layout.spans,
                &layout.display_text,
                line.range.clone(),
            ),
    )
}

/// 展示行内按 x 命中 → 模型字节偏移（标记字符归到其插入的模型位置）。
pub fn hit_line_in_block(
    block: &DisplayBlock,
    layout: &BlockLayout,
    line_index: usize,
    local_x: f32,
    measure: &dyn Fn(Font, &str) -> f32,
) -> usize {
    let Some(line) = layout.lines.get(line_index) else {
        return 0;
    };
    let display = hit_line(measure, &layout.display_text, &layout.spans, line, local_x);
    markup::model_offset(block, layout.markup_shown, display)
}

/// 模型偏移处的展示字体（光标/IME 绘制；无片段时回退 `fallback`）。
pub fn font_at_model(
    block: &DisplayBlock,
    layout: &BlockLayout,
    offset: usize,
    fallback: Font,
) -> Font {
    let display = markup::display_offset(block, layout.markup_shown, offset);
    super::inline::font_at(&layout.spans, display, fallback)
}

/// 几何视图（编辑页布局状态只读借用；app `RichEditorState` 适配）。
pub struct EditView<'a> {
    pub blocks: &'a [DisplayBlock],
    pub cache: &'a HashMap<u64, CachedLayout>,
    pub ys: &'a [f32],
    pub tables: &'a HashMap<BlockId, TableBox>,
    pub col_x: f32,
}

/// 当前光标几何（内容坐标）；布局缓存过期（编辑后同帧）时返回 `None` 等下一帧。
pub fn caret_geom_state(
    view: EditView<'_>,
    pos: &DocPos,
    measure: &dyn Fn(Font, &str) -> f32,
) -> Option<(f32, f32, f32)> {
    let index = find_display_block(view.blocks, pos)?;
    let block = view.blocks.get(index)?;
    let cached = view.cache.get(&block.key)?;
    if cached.rev != block.rev {
        return None;
    }
    let origin_y = *view.ys.get(index)?;
    let (mut x, y, h) = caret_geom_in_block(
        view.col_x,
        origin_y,
        &cached.layout,
        block,
        pos.offset,
        measure,
    );
    // 表格单元格按表格横向偏移换算到视口坐标（与绘制/命中共用口径）。
    if block.table.is_some() {
        x -= view
            .tables
            .get(&block.own_id)
            .map_or(0.0, |table| table.offset_x);
    }
    Some((x, y, h))
}

/// 任务框矩形（内容坐标；绘制与命中同一口径；`indent` = 列表标记列宽）。
pub fn task_box(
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
pub fn task_item_at(
    view: EditView<'_>,
    indent: f32,
    body_size: f32,
    x: f32,
    y: f32,
) -> Option<BlockId> {
    for (index, block) in view.blocks.iter().enumerate() {
        let Some(Marker::Task { item, .. }) = &block.marker else {
            continue;
        };
        let Some(cached) = view.cache.get(&block.key) else {
            continue;
        };
        if cached.rev != block.rev {
            continue;
        }
        let Some(&origin_y) = view.ys.get(index) else {
            continue;
        };
        let layout = &cached.layout;
        let (bx, by, size) = task_box(
            view.col_x + layout.text_x,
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
pub fn hit_pos(view: EditView<'_>, measure: &dyn Fn(Font, &str) -> f32, x: f32, y: f32) -> DocPos {
    if view.blocks.is_empty() {
        return DocPos::start();
    }
    let mut picked = view
        .ys
        .partition_point(|&top| top <= y)
        .saturating_sub(1)
        .min(view.blocks.len() - 1);
    // 表格单元格扁平堆叠：按 x 在同表格同行里选列（ys 同行共享行顶）；
    // 列 x 按表格横向偏移换算，先钳到表格视口内（只命中可见列）。
    if let Some(meta) = view.blocks[picked].table.as_ref() {
        let table_id = view.blocks[picked].own_id;
        let row = meta.row;
        if let Some(table) = view.tables.get(&table_id) {
            let offset = table.offset_x;
            let view_left = view.col_x + table.x;
            let view_right = view_left + table.viewport_w;
            let probe_x = x.clamp(view_left, view_right.max(view_left));
            let mut best: Option<(f32, usize)> = None;
            for (index, block) in view.blocks.iter().enumerate() {
                let Some(cell) = &block.table else {
                    continue;
                };
                if block.own_id != table_id || cell.row != row {
                    continue;
                }
                let Some(cached) = view.cache.get(&block.key) else {
                    continue;
                };
                let left = view.col_x + cached.layout.card_x - offset;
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
    if !view.blocks[picked].editable {
        if let Some(index) = (picked + 1..view.blocks.len()).find(|&i| view.blocks[i].editable) {
            return doc_pos(&view.blocks[index], 0);
        }
        if let Some(index) = (0..picked).rev().find(|&i| view.blocks[i].editable) {
            let len = view.blocks[index].text.len();
            return doc_pos(&view.blocks[index], len);
        }
        return DocPos::start();
    }
    let block = &view.blocks[picked];
    let Some(cached) = view.cache.get(&block.key) else {
        return doc_pos(block, 0);
    };
    let layout = &cached.layout;
    if layout.lines.is_empty() {
        return doc_pos(block, 0);
    }
    let origin_y = view.ys.get(picked).copied().unwrap_or(0.0);
    let local_y = y - origin_y - layout.top_pad;
    let rows = layout.lines.len().max(1);
    let row = if local_y <= 0.0 {
        0
    } else {
        ((local_y / layout.line_h.max(1.0)).floor() as usize).min(rows - 1)
    };
    let line = &layout.lines[row.min(layout.lines.len().saturating_sub(1))];
    let local_x = x - (view.col_x + layout.text_x + line.x);
    let offset = hit_line(measure, &layout.display_text, &layout.spans, line, local_x);
    doc_pos(
        block,
        markup::model_offset(block, layout.markup_shown, offset),
    )
}

/// 某展示项与当前选区的交集（字节范围）；不在选区/不可编辑 → `None`。
pub fn block_selection(
    blocks: &[DisplayBlock],
    doc: &RichDoc,
    selection: &DocSelection,
    index: usize,
) -> Option<Range<usize>> {
    use std::cmp::Ordering;
    if selection.is_empty() {
        return None;
    }
    let block = blocks.get(index)?;
    if !block.editable {
        return None;
    }
    let (start, end) = doc.ordered_selection(selection);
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
pub fn current_table_cell(
    blocks: &[DisplayBlock],
    pos: &DocPos,
) -> Option<(BlockId, usize, usize, usize)> {
    let index = find_display_block(blocks, pos)?;
    let block = blocks.get(index)?;
    let meta = block.table.as_ref()?;
    Some((block.own_id, meta.row, meta.col, meta.cols))
}
