//! HTML 块基座排版（Phase-12 W1）：复用 `preview::html::build` 的片段解析（raw→Rich/
//! Heading/Table/Divider/Break），由基座自排自绘（行内片段/HTML 表格）。
//!
//! 图片片段的真实解码/布局暂以占位高度待 W1 图片环节接入；解析、表格列宽与行高口径
//! 对齐现预览（`preview/html/table.rs`）。

use aimio_richtext::Align;
use cpui::{Font, FontSystem, Rect};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::html::{HtmlAlign, HtmlBlock, HtmlPiece, HtmlTable, HtmlWidthSpec};
use crate::preview::table::{column_weights, total_width};

use super::inline::{self, InlineLayout, PieceMark};
use super::inline_query;
use super::layout::{BuiltBlock, Ctx, wrap_path};

/// 一个 HTML 块片段的排版结果（`origin_y` 为该片段顶相对 `out` 顶的纵坐标）。
pub(super) fn layout_html(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let blocks = {
        let mut cache = ctx.html.borrow_mut();
        crate::preview::html::html_blocks(raw, ctx.style.colors.is_dark, &mut cache)
    };
    if blocks.is_empty() {
        return 0.0;
    }
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let gap = 6.0 * z;
    let mut y = origin_y;
    let mut first = true;
    for block in blocks.iter() {
        if !first {
            y += gap;
        }
        first = false;
        let height = match block {
            HtmlBlock::Rich { pieces, align } => {
                let laid = layout_pieces(
                    ctx,
                    out,
                    chain,
                    pieces,
                    typo.body.size,
                    typo.body.line_height,
                    width,
                    map_align(*align),
                    origin_x,
                    y,
                );
                laid.height
            }
            HtmlBlock::Heading {
                level,
                pieces,
                align,
            } => {
                let spec = typo.heading(*level);
                let laid = layout_pieces(
                    ctx,
                    out,
                    chain,
                    pieces,
                    spec.size,
                    spec.line_height,
                    width,
                    map_align(*align),
                    origin_x,
                    y,
                );
                laid.height
            }
            HtmlBlock::Divider => {
                let h = 25.0 * z;
                out.items.push(super::types::Item::Fill {
                    rect: Rect::new(origin_x, y + 12.5 * z, width, 1.0),
                    color: ctx.style.colors.divider,
                    radius: 0.0,
                });
                h
            }
            HtmlBlock::Break => 4.0 * z,
            HtmlBlock::Table(table) => {
                layout_html_table(ctx, out, chain, table, origin_x, y, width)
            }
            HtmlBlock::Image(image) => {
                let max_width = match image.width {
                    Some(HtmlWidthSpec::Px(px)) => Some((px * z).min(width)),
                    Some(HtmlWidthSpec::Pct(fraction)) => Some((width * fraction).min(width)),
                    None => None,
                };
                match super::images::load_html_image(ctx, &image.src, width, max_width) {
                    Some((content, display, radius)) => {
                        let x = origin_x + ((width - display.0) * 0.5).max(0.0);
                        out.items.push(super::types::Item::Image {
                            content,
                            rect: Rect::new(x, y, display.0, display.1),
                            radius,
                        });
                        display.1
                    }
                    None => {
                        let h = typo.body.line_height;
                        out.items.push(super::types::Item::Text {
                            x: origin_x,
                            baseline_y: y + inline::baseline_in(
                                &ctx.fonts.metrics(Font::ui(typo.body.size)),
                                typo.body.line_height,
                            ),
                            text: image.alt.clone(),
                            font: Font::ui(typo.body.size),
                            color: ctx.style.colors.caption,
                        });
                        h
                    }
                }
            }
        };
        y += height;
    }
    y - origin_y
}

fn map_align(align: HtmlAlign) -> Align {
    match align {
        HtmlAlign::Left => Align::Left,
        HtmlAlign::Center => Align::Center,
        HtmlAlign::Right => Align::Right,
    }
}

fn marks(pieces: &[HtmlPiece]) -> Vec<(String, PieceMark)> {
    pieces
        .iter()
        .map(|piece| {
            (
                piece.text.clone(),
                PieceMark {
                    bold: piece.bold,
                    italic: piece.italic,
                    code: piece.code,
                    kbd: piece.kbd,
                    sub: piece.sub,
                    sup: piece.sup,
                    link: piece.link.clone(),
                },
            )
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn layout_pieces(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    _chain: &[u32],
    pieces: &[HtmlPiece],
    size: f32,
    line_h: f32,
    width: f32,
    align: Align,
    origin_x: f32,
    origin_y: f32,
) -> InlineLayout {
    let laid = inline::layout_pieces(
        ctx.style,
        ctx.fonts,
        &marks(pieces),
        size,
        line_h,
        width,
        align,
    );
    out.items
        .extend(inline_query::items(&laid, ctx.fonts, origin_x, origin_y));
    out.push_inline(origin_x, origin_y, &laid);
    laid
}

fn column_widths(
    table: &HtmlTable,
    columns: usize,
    available: f32,
    style: &ReadingStyle,
) -> (Vec<f32>, bool) {
    let spec = &style.typo.table;
    let mut max_chars = vec![0usize; columns];
    let mut mins = vec![0.0f32; columns];
    let mut pcts: Vec<Option<f32>> = vec![None; columns];
    for row in &table.rows {
        for (column, cell) in row.cells.iter().enumerate().take(columns) {
            let chars: usize = cell
                .pieces
                .iter()
                .map(|piece| piece.text.chars().count())
                .sum();
            max_chars[column] = max_chars[column].max(chars);
            match cell.width {
                Some(HtmlWidthSpec::Px(px)) => mins[column] = mins[column].max(px),
                Some(HtmlWidthSpec::Pct(p)) => {
                    pcts[column] = Some(p.max(pcts[column].unwrap_or(0.0)));
                }
                None => {}
            }
            for image in &cell.images {
                if let Some(HtmlWidthSpec::Px(px)) = image.width {
                    mins[column] = mins[column].max(px + spec.pad_x * 2.0);
                }
            }
        }
    }
    if columns > spec.max_auto_columns {
        let widths = (0..columns)
            .map(|column| spec.min_col_width.max(mins[column]))
            .collect();
        return (widths, true);
    }
    let dividers = spec.border * columns.saturating_sub(1) as f32;
    let inner_available = (available - dividers).max(1.0);
    let char_weights = column_weights(&max_chars);
    let pct_sum: f32 = pcts.iter().flatten().sum();
    let weights = if pct_sum > 0.0 {
        let remaining_share = (1.0 - pct_sum).max(0.0);
        let free_sum: f32 = (0..columns)
            .filter(|&c| pcts[c].is_none())
            .map(|c| char_weights[c])
            .sum();
        (0..columns)
            .map(|c| match pcts[c] {
                Some(p) => p,
                None if free_sum > 0.0 => remaining_share * char_weights[c] / free_sum,
                None => 0.0,
            })
            .collect::<Vec<f32>>()
    } else {
        char_weights
    };
    let mut fixed = vec![false; columns];
    loop {
        let fixed_sum: f32 = (0..columns).filter(|&c| fixed[c]).map(|c| mins[c]).sum();
        let free_weight: f32 = (0..columns)
            .filter(|&c| !fixed[c])
            .map(|c| weights[c])
            .sum();
        let remaining = (inner_available - fixed_sum).max(0.0);
        let mut promoted = false;
        for c in 0..columns {
            if fixed[c] || mins[c] <= 0.0 {
                continue;
            }
            let share = if free_weight > 0.0 {
                remaining * weights[c] / free_weight
            } else {
                0.0
            };
            if mins[c] > share + 0.5 {
                fixed[c] = true;
                promoted = true;
            }
        }
        if !promoted {
            break;
        }
    }
    let fixed_sum: f32 = (0..columns).filter(|&c| fixed[c]).map(|c| mins[c]).sum();
    let free_weight: f32 = (0..columns)
        .filter(|&c| !fixed[c])
        .map(|c| weights[c])
        .sum();
    if fixed_sum > inner_available + 0.5 {
        let base: Vec<f32> = (0..columns).map(|c| mins[c].max(1.0)).collect();
        let total: f32 = base.iter().sum();
        let scale = inner_available / total.max(1.0);
        return (base.into_iter().map(|w| w * scale).collect(), false);
    }
    let remaining = (inner_available - fixed_sum).max(0.0);
    let widths = (0..columns)
        .map(|c| {
            if fixed[c] {
                mins[c]
            } else if free_weight > 0.0 {
                remaining * weights[c] / free_weight
            } else {
                0.0
            }
        })
        .collect();
    (widths, false)
}

#[allow(clippy::too_many_arguments)]
fn layout_html_table(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    _chain: &[u32],
    table: &HtmlTable,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = &typo.table;
    let columns = table
        .rows
        .iter()
        .map(|row| row.cells.len())
        .max()
        .unwrap_or(0);
    if columns == 0 {
        return 0.0;
    }
    let (widths, scroll) = column_widths(table, columns, width.max(1.0), ctx.style);
    let total = total_width(&widths, spec.border);
    let mut y = origin_y;
    for (row_index, row) in table.rows.iter().enumerate() {
        let mut laid_cells: Vec<Option<InlineLayout>> = Vec::with_capacity(columns);
        let mut max_content = 0.0f32;
        for (column, &col_w) in widths.iter().enumerate() {
            let cell = row.cells.get(column);
            let laid = cell.and_then(|cell| {
                if cell.pieces.is_empty() {
                    None
                } else {
                    Some(inline::layout_pieces(
                        ctx.style,
                        ctx.fonts,
                        &marks(&cell.pieces),
                        spec.size,
                        spec.line_height,
                        (col_w - spec.pad_x * 2.0).max(1.0),
                        map_align(cell.align),
                    ))
                }
            });
            if let Some(laid) = &laid {
                max_content = max_content.max(laid.height);
            }
            laid_cells.push(laid);
        }
        let row_h = (max_content + spec.pad_y * 2.0).max(spec.min_row_height);
        if row.header {
            out.items.push(super::types::Item::Fill {
                rect: Rect::new(origin_x, y, total, row_h),
                color: ctx.style.colors.table_header,
                radius: 0.0,
            });
        }
        let mut col_x = origin_x;
        for (column, laid) in laid_cells.iter().enumerate() {
            if let Some(laid) = laid {
                let cell_top =
                    y + spec.pad_y + ((row_h - max_content - spec.pad_y * 2.0) * 0.5).max(0.0);
                out.items.extend(inline_query::items(
                    laid,
                    ctx.fonts,
                    col_x + spec.pad_x,
                    cell_top,
                ));
                out.push_inline(col_x + spec.pad_x, cell_top, laid);
            }
            col_x += widths[column] + spec.border;
        }
        y += row_h;
        if row_index + 1 < table.rows.len() {
            out.items.push(super::types::Item::Fill {
                rect: Rect::new(origin_x, y, total, spec.border),
                color: ctx.style.colors.table_line,
                radius: 0.0,
            });
            y += spec.border;
        }
    }
    let height = y - origin_y;
    if scroll {
        out.scrolls.push(super::types::ScrollRegion {
            rect: Rect::new(origin_x, origin_y, width, height),
            content_w: total,
        });
    }
    height
}
