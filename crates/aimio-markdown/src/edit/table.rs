//! 编辑页表格块几何（Phase-12 M4b，自 app `richtext/table_layout.rs` 迁入核心并去 cpui）：
//! 内容量权重列宽（复用 `typeset::table` 单一真源）、同行等高、行间 1px 线、扁平单元格共享
//! 行顶 `ys`；同时产出表格/callout/引用几何盒。

use std::collections::HashMap;

use crate::document::{BlockId, callout::CalloutKind};
use crate::render::typography::Typography;
use crate::scene::Rect;
use crate::typeset::table::{layout_widths, total_width};

use super::boxes::{CalloutBox, QuoteBar, TableBox};
use super::display::{DisplayBlock, DisplayKind};
use super::layout::{BlockLayout, CachedLayout, base_x};
use super::{EditEnv, items};

/// 表格列宽派生量（在 cell 布局之前算出，供每格折行宽度使用）。
pub(super) struct TableMetrics {
    pub x: f32,
    pub widths: Vec<f32>,
    pub total: f32,
    pub content_w: f32,
    pub viewport_w: f32,
    pub scrollable: bool,
}

fn plain_chars(block: &DisplayBlock) -> usize {
    block.text.chars().count()
}

/// 预计算每张表格的列宽（内容量权重，≤`max_auto_columns` 列铺满，超出按最小列宽横向滚动）。
pub(super) fn compute_metrics(
    blocks: &[DisplayBlock],
    column_w: f32,
    typo: &Typography,
) -> HashMap<BlockId, TableMetrics> {
    let spec = typo.table;
    let mut out = HashMap::new();
    let mut index = 0usize;
    while index < blocks.len() {
        if blocks[index].table.is_none() {
            index += 1;
            continue;
        }
        let id = blocks[index].own_id;
        let start = index;
        while index < blocks.len() && blocks[index].table.is_some() && blocks[index].own_id == id {
            index += 1;
        }
        let slice = &blocks[start..index];
        let cols = slice
            .iter()
            .filter_map(|block| block.table.as_ref())
            .map(|meta| meta.cols)
            .max()
            .unwrap_or(0);
        if cols == 0 {
            continue;
        }
        let first = &slice[0];
        let base = base_x(first, typo);
        let z = typo.body.size / 16.0;
        let available = (column_w - base - first.extra_right * z).max(1.0);
        let mut max_chars = vec![0usize; cols];
        for block in slice {
            let Some(meta) = &block.table else {
                continue;
            };
            if meta.col < cols {
                max_chars[meta.col] = max_chars[meta.col].max(plain_chars(block));
            }
        }
        let (widths, scroll) = layout_widths(
            &max_chars,
            available,
            spec.max_auto_columns,
            spec.min_col_width,
            spec.border,
        );
        let total = total_width(&widths, spec.border);
        out.insert(
            id,
            TableMetrics {
                x: base,
                widths,
                total,
                content_w: total,
                viewport_w: available,
                scrollable: scroll,
            },
        );
    }
    out
}

/// 行等高（≥`min_row_height`，内容垂直居中），并写回单元格的 `top_pad`/`height`/`cell_h`；
/// 行高/居中变化时重建该单元格绘制项（首次布局后 items 为空亦重建）。
fn equalize_tables(
    env: &EditEnv<'_>,
    blocks: &[DisplayBlock],
    cache: &mut HashMap<u64, CachedLayout>,
    typo: &Typography,
) {
    let spec = typo.table;
    let mut index = 0usize;
    while index < blocks.len() {
        if blocks[index].table.is_none() {
            index += 1;
            continue;
        }
        let id = blocks[index].own_id;
        let start = index;
        while index < blocks.len() && blocks[index].table.is_some() && blocks[index].own_id == id {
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
            let raw = cached.layout.content_h + cached.layout.cell_pad_y.max(spec.pad_y) * 2.0;
            heights[meta.row] = heights[meta.row].max(raw);
        }
        for block in slice {
            let Some(meta) = &block.table else {
                continue;
            };
            let Some(cached) = cache.get_mut(&block.key) else {
                continue;
            };
            let row_h = heights[meta.row].max(spec.min_row_height).max(1.0);
            let content = cached.layout.content_h;
            let pad_y = spec.pad_y;
            let top_pad = pad_y + ((row_h - (content + pad_y * 2.0)) * 0.5).max(0.0);
            let changed = (cached.layout.height - row_h).abs() > 0.001
                || (cached.layout.top_pad - top_pad).abs() > 0.001
                || cached.layout.items.is_empty();
            cached.layout.cell_pad_y = pad_y;
            cached.layout.top_pad = top_pad;
            cached.layout.height = row_h;
            cached.layout.cell_h = row_h;
            if changed {
                items::emit_block(env, block, &mut cached.layout);
            }
        }
    }
}

/// 顶层块外间距（与预览同口径）：标题取规格表；表格 22z；callout 16z/24z；图片 16z/18z；其余 gap。
fn top_spacing(block: &DisplayBlock, typo: &Typography) -> (f32, f32) {
    let z = typo.body.size / 16.0;
    match block.kind {
        DisplayKind::Heading(level) => {
            let spec = typo.heading_at(level.clamp(1, 6), block.first_doc);
            (spec.top, spec.bottom)
        }
        DisplayKind::TableCell => (22.0 * z, 22.0 * z),
        DisplayKind::CalloutHead => (16.0 * z, 24.0 * z),
        DisplayKind::Source(super::display::SourceKind::Image) => (16.0 * z, 18.0 * z),
        _ if block.image.is_some() => (16.0 * z, 18.0 * z),
        _ => (typo.block_gap, typo.block_gap),
    }
}

fn quote_indent(block: &DisplayBlock, typo: &Typography) -> f32 {
    block.quote_depth as f32 * (typo.quote.bar_width + typo.quote.gap)
        + block.list_depth as f32 * typo.list.indent
}

fn update_quotes(map: &mut HashMap<BlockId, QuoteBar>, quotes: &[BlockId], y: f32, height: f32) {
    for (depth, id) in quotes.iter().enumerate() {
        map.entry(*id)
            .and_modify(|bar| {
                bar.h = (y + height - bar.y).max(bar.h);
            })
            .or_insert(QuoteBar {
                depth,
                y,
                h: height,
            });
    }
}

/// 计算所有展示项的顶坐标 `ys`（表格按行网格、callout 卡片内边距、脚注头零高、
/// 块外间距按预览口径），并重建表格/callout/引用几何盒。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_positions(
    env: &EditEnv<'_>,
    blocks: &[DisplayBlock],
    cache: &mut HashMap<u64, CachedLayout>,
    ys: &mut Vec<f32>,
    column_w: f32,
    metrics: &HashMap<BlockId, TableMetrics>,
    tables_out: &mut HashMap<BlockId, TableBox>,
    callouts_out: &mut Vec<CalloutBox>,
    quotes_out: &mut Vec<QuoteBar>,
    hscroll: &mut HashMap<BlockId, f32>,
) -> f32 {
    let typo = env.typo();
    let spec = typo.table;
    let z = typo.body.size / 16.0;
    equalize_tables(env, blocks, cache, typo);
    ys.clear();
    ys.reserve(blocks.len());
    tables_out.clear();
    callouts_out.clear();
    let mut quote_map: HashMap<BlockId, QuoteBar> = HashMap::new();
    let mut y = typo.page.top;
    let mut prev_after = 0.0f32;
    let mut first_block = true;
    let mut prev_footnote = false;
    let mut callout_stack: Vec<(BlockId, CalloutKind, f32)> = Vec::new();
    let mut index = 0usize;
    while index < blocks.len() {
        let block = &blocks[index];
        if block.table.is_some() {
            let id = block.own_id;
            let start = index;
            while index < blocks.len()
                && blocks[index].table.is_some()
                && blocks[index].own_id == id
            {
                index += 1;
            }
            let slice = &blocks[start..index];
            let gap = if block.top_first {
                let (before, after) = top_spacing(block, typo);
                let gap = if first_block {
                    0.0
                } else {
                    prev_after.max(before)
                };
                prev_after = after;
                first_block = false;
                gap
            } else {
                typo.block_gap
            };
            y += gap;
            prev_footnote = false;
            let table_top = y;
            let max_row = slice
                .iter()
                .filter_map(|item| item.table.as_ref())
                .map(|meta| meta.row)
                .max()
                .unwrap_or(0);
            let mut row_tops = vec![0.0f32; max_row + 1];
            let mut row_heights = vec![0.0f32; max_row + 1];
            let mut top = table_top;
            for row in 0..=max_row {
                let row_h = slice
                    .iter()
                    .filter_map(|item| {
                        let meta = item.table.as_ref()?;
                        (meta.row == row).then(|| {
                            cache
                                .get(&item.key)
                                .map_or(0.0, |cached| cached.layout.height)
                        })
                    })
                    .fold(spec.min_row_height, f32::max);
                row_tops[row] = top;
                row_heights[row] = row_h;
                top += row_h + if row < max_row { spec.border } else { 0.0 };
            }
            for item in slice {
                let row = item.table.as_ref().map_or(0, |meta| meta.row);
                ys.push(row_tops[row]);
            }
            let total_h = top - table_top;
            y = top;
            let (x, widths, total) = metrics.get(&id).map_or_else(
                || {
                    let cell_w = (column_w - quote_indent(block, typo)).max(40.0);
                    (quote_indent(block, typo), vec![cell_w], cell_w)
                },
                |metric| (metric.x, metric.widths.clone(), metric.total),
            );
            let viewport_w = metrics.get(&id).map_or_else(
                || (column_w - quote_indent(block, typo)).max(1.0),
                |metric| metric.viewport_w.max(1.0),
            );
            let scrollable = metrics.get(&id).is_some_and(|metric| metric.scrollable);
            let content_w = metrics.get(&id).map_or(total, |metric| metric.content_w);
            let max_offset = if scrollable {
                (content_w - viewport_w).max(0.0)
            } else {
                0.0
            };
            let offset_x = hscroll
                .get(&id)
                .copied()
                .unwrap_or(0.0)
                .clamp(0.0, max_offset);
            if scrollable {
                hscroll.insert(id, offset_x);
            } else {
                hscroll.remove(&id);
            }
            tables_out.insert(
                id,
                TableBox {
                    x,
                    y: table_top,
                    widths,
                    total,
                    row_tops: row_tops.clone(),
                    row_heights,
                    border: spec.border,
                    radius: spec.radius,
                    cols: block.table.as_ref().map_or(1, |meta| meta.cols),
                    viewport_w,
                    scrollable,
                    offset_x,
                },
            );
            update_quotes(&mut quote_map, &block.quotes, table_top, total_h);
            continue;
        }
        let gap = if block.top_first {
            let (before, after) = top_spacing(block, typo);
            let gap = if first_block {
                0.0
            } else {
                prev_after.max(before)
            };
            prev_after = after;
            first_block = false;
            gap
        } else if block.kind == DisplayKind::FootnoteHead || prev_footnote {
            0.0
        } else {
            typo.block_gap
        };
        y += gap;
        prev_footnote = block.kind == DisplayKind::FootnoteHead;
        if block.kind == DisplayKind::CalloutHead {
            let kind = block.callout_kind.unwrap_or(CalloutKind::Note);
            let id = block.callout.unwrap_or(block.id);
            callout_stack.push((id, kind, y));
            y += 16.0 * z;
        }
        ys.push(y);
        let height = cache
            .get(&block.key)
            .map_or(0.0, |cached| cached.layout.height);
        let advance = if block.kind == DisplayKind::FootnoteHead {
            0.0
        } else {
            height
        };
        update_quotes(&mut quote_map, &block.quotes, y, advance);
        y += advance;
        if block.callout_last
            && let Some(id) = block.callout
            && let Some(pos) = callout_stack.iter().rposition(|(cid, ..)| *cid == id)
        {
            y += 16.0 * z;
            let (_id, kind, top) = callout_stack.remove(pos);
            let x = quote_indent(block, typo);
            callouts_out.push(CalloutBox {
                kind,
                x,
                y: top,
                w: (column_w - x).max(1.0),
                h: y - top,
            });
        }
        index += 1;
    }
    quotes_out.clear();
    quotes_out.extend(quote_map.into_values());
    quotes_out.sort_by(|a, b| a.depth.cmp(&b.depth).then(a.y.total_cmp(&b.y)));
    hscroll.retain(|id, _| tables_out.contains_key(id));
    y + typo.page.bottom
}

#[allow(dead_code)]
fn _rect_hint(_: Rect, _: Option<&BlockLayout>) {}
