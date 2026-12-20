//! 基座块排版切片：代码/公式/图片占位/表格/列表/引用（Phase-12 W0 垂直切片）。

use aimio_richtext::{Align, Block, BlockKind, InlineObject, PlacePath, RichText};
use cpui::{Font, FontWeight, Rect};

use super::inline::{self, InlineLayout, Leaf};
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx, append_inline, layout_block_into, wrap_path};
use super::types::{Item, ScrollRegion};

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_fallback_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let spec = ctx.style.typo.code;
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let rich = RichText::plain(raw);
    let items_before = out.items.len();
    let laid = append_inline(
        ctx,
        out,
        chain,
        &rich,
        Font::mono(spec.size),
        spec.size,
        ctx.style.colors.code_text,
        spec.line_height,
        origin_x + pad_x,
        origin_y + pad_y,
        (width - pad_x * 2.0).max(1.0),
        false,
        Align::Left,
    );
    let height = laid.height + pad_y * 2.0;
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: ctx.style.colors.code_fill,
            radius: spec.fallback_radius,
        },
    );
    height
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_code(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    block: &Block,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
    lang: Option<&str>,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = &typo.code;
    let inner_w = (width - spec.code_left - spec.code_right).max(1.0);
    let items_before = out.items.len();
    let laid = append_inline(
        ctx,
        out,
        chain,
        &block.text,
        Font::mono(spec.size),
        spec.size,
        ctx.style.colors.code_text,
        spec.line_height,
        origin_x + spec.code_left,
        origin_y + spec.header_height + spec.body_pad_top,
        inner_w,
        false,
        Align::Left,
    );
    let height = spec.header_height + spec.body_pad_top + laid.height + spec.code_bottom;
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: ctx.style.colors.code_fill,
            radius: spec.radius,
        },
    );
    let header_h = (spec.header_height - 1.0).max(1.0);
    out.items.insert(
        (items_before + 1).min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, header_h),
            color: ctx.style.colors.code_header_fill,
            radius: spec.radius * 0.5,
        },
    );
    if let Some(label) = lang.filter(|l| !l.trim().is_empty()) {
        let pill_font = Font::ui(spec.header_size).weight(FontWeight(500));
        let baseline = origin_y + spec.header_height * 0.5 + spec.header_size * 0.35;
        out.items.push(Item::Text {
            x: origin_x + spec.pill_edge,
            baseline_y: baseline,
            text: label.to_owned(),
            font: pill_font,
            color: ctx.style.colors.code_header_ink,
        });
    }
    let _ = env;
    height
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_math(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    tex: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = typo.math;
    let rich = if tex.is_empty() {
        RichText::default()
    } else {
        RichText::plain(tex)
    };
    let items_before = out.items.len();
    let laid = append_inline(
        ctx,
        out,
        chain,
        &rich,
        Font::ui(spec.display_size),
        spec.display_size,
        ctx.style.colors.text,
        typo.body.line_height,
        origin_x,
        origin_y + spec.pad_y,
        width,
        false,
        Align::Center,
    );
    let height = laid.height + spec.pad_y * 2.0;
    if env.editing {
        out.items.insert(
            items_before.min(out.items.len()),
            Item::Fill {
                rect: Rect::new(origin_x, origin_y, width, height),
                color: ctx.style.colors.code_fill,
                radius: typo.code.fallback_radius,
            },
        );
    }
    height
}

pub(super) fn layout_image_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let rich = RichText::plain(source);
    let laid = append_inline(
        ctx,
        out,
        chain,
        &rich,
        Font::ui(ctx.style.typo.body.size),
        ctx.style.typo.body.size,
        ctx.style.colors.caption,
        22.0,
        origin_x,
        origin_y,
        width,
        false,
        Align::Left,
    );
    laid.height
}

pub(super) fn layout_image_placeholder(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &Block,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    // W0 探针：不解码真实图片；以占位方框验证块级图片的间距/下移与几何槽位。
    let height = 140.0 * (ctx.style.typo.body.size / 16.0);
    out.items.push(Item::Fill {
        rect: Rect::new(origin_x, origin_y, width, height - 28.0),
        color: ctx.style.colors.inline_fill,
        radius: 8.0,
    });
    let alt = block
        .text
        .runs
        .iter()
        .find_map(|run| match &run.marks.inline {
            Some(InlineObject::Image { alt, .. }) | Some(InlineObject::ImageRef { alt, .. }) => {
                Some(alt.clone())
            }
            _ => None,
        })
        .unwrap_or_default();
    let label = format!("[图片] {alt}");
    let font = Font::ui(ctx.style.typo.caption_size);
    out.items.push(Item::Text {
        x: origin_x,
        baseline_y: origin_y + height - 10.0,
        text: label,
        font,
        color: ctx.style.colors.caption,
    });
    height
}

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
        if row_index > 0 {
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, y - spec.border, total_w, spec.border),
                color: ctx.style.colors.table_line,
                radius: 0.0,
            });
        }
        y += row_h;
        if row_index == 0 {
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, y - spec.border, total_w, spec.border),
                color: ctx.style.colors.table_line,
                radius: 0.0,
            });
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
