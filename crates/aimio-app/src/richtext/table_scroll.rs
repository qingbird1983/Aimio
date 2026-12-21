//! 编辑页宽表横向滚动（交互覆盖层）：滚动条命中、拖动与滚轮偏移、光标单元格自动保持可见。
//!
//! 每表偏移存 `RichEditorState.table_hscroll`（按表格块自身 id），布局时 clamp 进
//! `TableBox.offset_x`；几何/滚动条矩形来自核心 `TableBox`，绘制由核心场景统一产出。

use aimio_richtext::BlockId;

use super::RichEditorState;
use super::boxes::TableBox;

pub(crate) const BAR_H: f32 = 6.0;
pub(crate) const BAR_GAP: f32 = 5.0;
pub(crate) const BAR_MIN_THUMB: f32 = 24.0;

/// 指向内容坐标命中的滚动条所属表（轨道上下外扩 4px 便于抓取）。
pub(crate) fn hit_bar(state: &RichEditorState, x: f32, y: f32) -> Option<BlockId> {
    for (&id, table) in &state.tables {
        let Some((track, _)) = bar(state.col_x, table, 0.0) else {
            continue;
        };
        if x >= track.x
            && x <= track.x + track.width
            && y >= track.y - 4.0
            && y <= track.y + track.height + 4.0
        {
            return Some(id);
        }
    }
    None
}

/// 指针内容坐标命中的可横向滚动表格视口（含表底滚动条区域）。
pub(crate) fn table_at_point(state: &RichEditorState, x: f32, y: f32) -> Option<BlockId> {
    for (&id, table) in &state.tables {
        if table.max_offset() <= 0.5 {
            continue;
        }
        let total_h = table.total_height();
        let left = state.col_x + table.x;
        let right = left + table.viewport_w;
        if x >= left && x <= right && y >= table.y && y <= table.y + total_h + BAR_H + BAR_GAP + 4.0
        {
            return Some(id);
        }
    }
    None
}

/// 拖动滚动条滑块：指针内容 x 映射为比例偏移（按滑块中心对齐）。
pub(crate) fn drag_to(state: &mut RichEditorState, id: BlockId, x: f32) {
    let Some(table) = state.tables.get(&id) else {
        return;
    };
    let Some((track, thumb)) = bar(state.col_x, table, 0.0) else {
        return;
    };
    let max_off = table.max_offset();
    let travel = (track.width - thumb.width).max(0.0);
    if travel <= 0.5 {
        return;
    }
    let ratio = ((x - track.x - thumb.width * 0.5) / travel).clamp(0.0, 1.0);
    state.table_hscroll.insert(id, ratio * max_off);
}

/// 横向滚动可滚表（滚轮/横向 delta）；返回是否消费。不可滚或偏移没有变化时不消费。
pub(crate) fn scroll_by(state: &mut RichEditorState, id: BlockId, delta: f32) -> bool {
    let Some(table) = state.tables.get(&id) else {
        return false;
    };
    let max_off = table.max_offset();
    if max_off <= 0.5 || delta.abs() < 0.01 {
        return false;
    }
    let current = state
        .table_hscroll
        .get(&id)
        .copied()
        .unwrap_or(table.offset_x)
        .clamp(0.0, max_off);
    state
        .table_hscroll
        .insert(id, (current + delta).clamp(0.0, max_off));
    true
}

/// 光标进入表格单元格时最小移动偏移，保证单元格水平落在表格视口内。
pub(crate) fn ensure_cell_visible(state: &mut RichEditorState, block_index: usize) {
    let Some(block) = state.blocks.get(block_index) else {
        return;
    };
    if block.table.is_none() {
        return;
    }
    let table_id = block.own_id;
    let Some(table) = state.tables.get(&table_id) else {
        return;
    };
    if !table.scrollable {
        return;
    }
    let Some(cached) = state.cache.get(&block.key) else {
        return;
    };
    let table_x = table.x;
    let view_w = table.viewport_w;
    let total = table.total;
    let card_x = cached.layout.card_x;
    let card_w = cached.layout.card_w;
    let max_off = (total - view_w).max(0.0);
    if max_off <= 0.5 {
        return;
    }
    let off = state
        .table_hscroll
        .get(&table_id)
        .copied()
        .unwrap_or(table.offset_x)
        .clamp(0.0, max_off);
    let view_r = table_x + view_w;
    let mut next = off;
    if card_x + card_w - off > view_r {
        next = (card_x + card_w - view_r).min(max_off);
    }
    if card_x - next < table_x {
        next = (card_x - table_x).clamp(0.0, max_off);
    }
    if (next - off).abs() > 0.01 {
        state.table_hscroll.insert(table_id, next);
    }
}

pub(crate) fn bar(
    col_x: f32,
    table: &TableBox,
    _total_h: f32,
) -> Option<(aimio_markdown::scene::Rect, aimio_markdown::scene::Rect)> {
    table.scroll_bar(col_x, BAR_H, BAR_GAP, BAR_MIN_THUMB)
}
