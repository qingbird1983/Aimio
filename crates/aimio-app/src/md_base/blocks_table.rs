//! 基座表格与列表排版（Phase-12 W1）。

use aimio_richtext::{Align, Block, BlockKind, PlacePath, RichText};
use cpui::{Font, FontWeight, Rect};

use super::inline::{self, InlineLayout, Leaf};
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx, layout_block_into, wrap_path};
use super::types::{Item, ScrollRegion};
fn plain_chars(rich: &RichText) -> usize {
    rich.text.chars().count()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_table(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    align: &[Align],
    header: &[RichText],
    rows: &[Vec<RichText>],
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = &typo.table;
    let cols = header.len();
    if cols == 0 {
        return 0.0;
    }
    let mut max_chars = vec![0usize; cols];
    for (col, cell) in header.iter().enumerate() {
        max_chars[col] = max_chars[col].max(plain_chars(cell));
    }
    for row in rows {
        for (col, cell) in row.iter().take(cols).enumerate() {
            max_chars[col] = max_chars[col].max(plain_chars(cell));
        }
    }
    let (widths, scroll) = crate::preview::table::layout_widths(
        &max_chars,
        width,
        spec.max_auto_columns,
        spec.min_col_width,
        spec.border,
    );
    let total_w = crate::preview::table::total_width(&widths, spec.border);
    let mut y = origin_y;
    for row_index in 0..=rows.len() {
        let is_header = row_index == 0;
        let cells: Vec<RichText> = if is_header {
            header.to_vec()
        } else {
            rows[row_index - 1].iter().take(cols).cloned().collect()
        };
        let font = if is_header {
            Font::ui(spec.size).weight(FontWeight(typo.table_header_weight))
        } else {
            Font::ui(spec.size)
        };
        let mut laid_cells: Vec<(f32, InlineLayout)> = Vec::with_capacity(cols);
        let mut col_x = origin_x;
        for (col, &col_w) in widths.iter().enumerate().take(cols) {
            let rich = cells.get(col).cloned().unwrap_or_default();
            let inner_w = (col_w - spec.pad_x * 2.0).max(1.0);
            let cell_path = wrap_path(chain, PlacePath::Cell((row_index * cols + col) as u32));
            let leaf = Leaf {
                block: out.id,
                path: &cell_path,
                rich: &rich,
                meta: ctx.meta,
            };
            let cell_align = align.get(col).copied().unwrap_or(Align::None);
            let laid = inline::layout(
                &leaf,
                ctx.style,
                ctx.fonts,
                font,
                spec.size,
                ctx.style.colors.text,
                spec.line_height,
                inner_w,
                env.task_done,
                cell_align,
            );
            laid_cells.push((col_x, laid));
            col_x += col_w + spec.border;
        }
        let content_h = laid_cells
            .iter()
            .map(|(_, laid)| laid.height)
            .fold(0.0f32, f32::max);
        let row_h = (content_h + spec.pad_y * 2.0).max(spec.min_row_height);
        if is_header {
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, y, total_w, row_h),
                color: ctx.style.colors.table_header,
                radius: 0.0,
            });
        }
        for (cell_x, laid) in &laid_cells {
            let cell_top = y + spec.pad_y + ((row_h - content_h - spec.pad_y * 2.0) * 0.5).max(0.0);
            let items = inline_query::items(laid, ctx.fonts, *cell_x + spec.pad_x, cell_top);
            out.items.extend(items);
            out.push_inline(*cell_x + spec.pad_x, cell_top, laid);
        }
        y += row_h;
        if row_index < rows.len() {
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, y, total_w, spec.border),
                color: ctx.style.colors.table_line,
                radius: 0.0,
            });
            y += spec.border;
        }
    }
    let height = y - origin_y;
    if scroll {
        out.scrolls.push(ScrollRegion {
            rect: Rect::new(origin_x, origin_y, width, height),
            content_w: total_w,
        });
    }
    height
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_list(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    ordered: bool,
    start: Option<u32>,
    block: &Block,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = &typo.list;
    let depth = env.list_depth + 1;
    let indent = depth as f32 * spec.indent;
    let text_x = origin_x + indent;
    let avail = (width - indent).max(20.0);
    let mut y = origin_y;
    for (item_index, item) in block.children.iter().enumerate() {
        if item_index > 0 {
            y += spec.item_gap;
        }
        let checked = match &item.kind {
            BlockKind::ListItem { checked } => *checked,
            _ => None,
        };
        let mut item_env = env;
        item_env.list_depth = depth;
        if checked == Some(true) {
            item_env.task_done = true;
        }
        let baseline = y + inline::baseline_in(
            &ctx.fonts.metrics(Font::ui(typo.body.size)),
            typo.body.line_height,
        );
        if ordered && checked.is_none() {
            let label = crate::preview::md_list::ordered_label(
                start.unwrap_or(1) + item_index as u32,
                env.list_depth,
            );
            let font = Font::ui(spec.marker_size);
            let w = ctx.fonts.measure(font, &label);
            out.items.push(Item::Text {
                x: text_x - spec.marker_right - w,
                baseline_y: baseline,
                text: label,
                font,
                color: ctx.style.colors.text,
            });
        } else if let Some(checked) = checked {
            let size = 14.0 * (typo.body.size / 16.0);
            let x = text_x - spec.marker_offset + spec.dot_size * 0.5;
            let top = baseline - size * 0.78;
            out.items.push(Item::Task {
                rect: Rect::new(x, top, size, size),
                checked,
                block: out.id,
            });
            out.items.push(Item::Fill {
                rect: Rect::new(x, top, size, size),
                color: ctx.style.colors.inline_fill,
                radius: 3.0,
            });
            if checked {
                out.items.push(Item::Fill {
                    rect: Rect::new(x + 3.0, top + 3.0, size - 6.0, size - 6.0),
                    color: ctx.style.colors.text,
                    radius: 1.0,
                });
            }
        } else {
            let r = spec.dot_size * 0.5;
            let cx = text_x - spec.marker_offset + r;
            out.items.push(Item::Fill {
                rect: Rect::new(
                    cx - r,
                    baseline - typo.body.size * 0.35 - r,
                    r * 2.0,
                    r * 2.0,
                ),
                color: match env.list_depth % 3 {
                    0 => ctx.style.colors.text,
                    _ => ctx.style.colors.marker,
                },
                radius: r,
            });
        }
        for (child_index, child) in item.children.iter().enumerate() {
            if child_index > 0 {
                y += spec.item_gap;
            }
            let mut child_chain = chain.to_vec();
            child_chain.push(item_index as u32);
            child_chain.push(child_index as u32);
            let (child_origin, child_width) = match &child.kind {
                BlockKind::List { .. } => (origin_x, width),
                _ => (text_x, avail),
            };
            let h = layout_block_into(
                ctx,
                out,
                child,
                &child_chain,
                child_origin,
                y,
                child_width,
                item_env,
            );
            y += h;
        }
        if item.children.is_empty() {
            y += typo.body.line_height;
        }
    }
    (y - origin_y).max(typo.body.line_height)
}
