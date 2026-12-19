//! 表格块几何：同行单元格等高、扁平单元格按网格共享行顶坐标 `ys`。
//!
//! 展示项是 row-major 扁平序列；'ys' 必须按行分组而非逐格累加，否则同一行的列会
//! 纵向堆叠（编辑页网格与命中都会错位）。

use std::collections::HashMap;

use super::display::DisplayBlock;
use super::layout::CachedLayout;

/// 行等高 + 计算所有展示项顶坐标（`ys` 与 `blocks` 等长）；返回内容总高。
pub(crate) fn layout_positions(
    blocks: &[DisplayBlock],
    cache: &mut HashMap<u64, CachedLayout>,
    ys: &mut Vec<f32>,
    gap: f32,
    min_row: f32,
    top: f32,
    bottom: f32,
) -> f32 {
    equalize_table_rows(blocks, cache, gap, min_row);
    ys.clear();
    ys.reserve(blocks.len());
    let mut y = top;
    let mut row: Option<(aimio_richtext::BlockId, usize, f32)> = None;
    for block in blocks {
        let Some(meta) = &block.table else {
            row = None;
            ys.push(y);
            y += cache
                .get(&block.key)
                .map_or(0.0, |cached| cached.layout.height);
            continue;
        };
        let same_row = matches!(row, Some((id, index, _)) if id == block.id && index == meta.row);
        if same_row {
            let top = row.map_or(y, |(_, _, top)| top);
            ys.push(top);
            continue;
        }
        let top = y;
        ys.push(top);
        row = Some((block.id, meta.row, top));
        y += cache
            .get(&block.key)
            .map_or(0.0, |cached| cached.layout.height);
    }
    y + bottom
}

/// 同一表格行的单元格等高；末行附带块后间距。
fn equalize_table_rows(
    blocks: &[DisplayBlock],
    cache: &mut HashMap<u64, CachedLayout>,
    gap: f32,
    min_row: f32,
) {
    let mut index = 0usize;
    while index < blocks.len() {
        if blocks[index].table.is_none() {
            index += 1;
            continue;
        }
        let table_id = blocks[index].id;
        let start = index;
        while index < blocks.len() && blocks[index].table.is_some() && blocks[index].id == table_id
        {
            index += 1;
        }
        let slice = &blocks[start..index];
        let max_row = slice
            .iter()
            .filter_map(|block| block.table.as_ref())
            .map(|meta| meta.row)
            .max()
            .unwrap_or(0);
        let mut heights = vec![0.0f32; max_row + 1];
        for block in slice {
            let Some(meta) = &block.table else {
                continue;
            };
            let Some(cached) = cache.get(&block.key) else {
                continue;
            };
            let raw = cached.layout.content_h + cached.layout.card_pad_y * 2.0;
            heights[meta.row] = heights[meta.row].max(raw);
        }
        for block in slice {
            let Some(meta) = &block.table else {
                continue;
            };
            let Some(cached) = cache.get_mut(&block.key) else {
                continue;
            };
            let row_h = heights[meta.row].max(min_row).max(1.0);
            cached.layout.cell_h = row_h;
            cached.layout.height = row_h + if meta.row == max_row { gap } else { 0.0 };
        }
    }
}
