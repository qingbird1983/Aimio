//! HTML `<table>` 基座排版（Phase-12 W1，自 `html.rs` 拆出）。

use cpui::{Font, Rect};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::html::{HtmlTable, HtmlWidthSpec};
use crate::preview::table::{column_weights, total_width};

use super::html::{layout_pieces, map_align, marks};
use super::inline::{self, InlineLayout};
use super::inline_query;
use super::layout::{BuiltBlock, Ctx};

fn column_widths(
    table: &HtmlTable,
    columns: usize,
    available: f32,
    style: &ReadingStyle,
) -> (Vec<f32>, bool) {
    let spec = &style.typo.table;
    let z = if style.still {
        style.typo.body.size / 16.0
    } else {
        1.0
    };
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
                Some(HtmlWidthSpec::Px(px)) => mins[column] = mins[column].max(px * z),
                Some(HtmlWidthSpec::Pct(p)) => {
                    pcts[column] = Some(p.max(pcts[column].unwrap_or(0.0)));
                }
                None => {}
            }
            for image in &cell.images {
                if let Some(HtmlWidthSpec::Px(px)) = image.width {
                    mins[column] = mins[column].max(px * z + spec.pad_x * 2.0);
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
pub(super) fn layout_html_table(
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
    let colors = ctx.style.colors;
    let z = typo.body.size / 16.0;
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
    let gap = 4.0 * z;
    let still_z = if ctx.style.still { z } else { 1.0 };
    let mut y = origin_y;
    for (row_index, row) in table.rows.iter().enumerate() {
        struct CellImage {
            content: std::rc::Rc<crate::preview::md_image::ImageContent>,
            display: (f32, f32),
            radius: f32,
            x: f32,
            alt: String,
            source: Option<std::path::PathBuf>,
        }
        struct LaidCell {
            pieces: Option<InlineLayout>,
            images: Vec<CellImage>,
            content_h: f32,
            align: crate::preview::html::HtmlAlign,
        }
        let mut laid_cells: Vec<Option<LaidCell>> = Vec::with_capacity(columns);
        let mut max_content = 0.0f32;
        for (column, &col_w) in widths.iter().enumerate() {
            let inner_w = (col_w - spec.pad_x * 2.0).max(1.0);
            let laid = row.cells.get(column).map(|cell| {
                let mut images = Vec::new();
                let mut images_w = 0.0f32;
                let mut images_h = 0.0f32;
                for image in &cell.images {
                    let max_width = match image.width {
                        Some(crate::preview::html::HtmlWidthSpec::Px(px)) => {
                            Some((px * still_z).min(inner_w))
                        }
                        Some(crate::preview::html::HtmlWidthSpec::Pct(fraction)) => {
                            Some((inner_w * fraction).min(inner_w))
                        }
                        None => None,
                    };
                    if let Some((content, display, radius, source)) =
                        super::images::load_html_image(ctx, &image.src, inner_w, max_width)
                    {
                        images.push(CellImage {
                            content,
                            display,
                            radius,
                            x: images_w,
                            alt: image.alt.clone(),
                            source,
                        });
                        images_w += display.0;
                        images_h = images_h.max(display.1);
                    }
                }
                let pieces = if cell.pieces.is_empty() {
                    None
                } else {
                    Some(inline::layout_pieces(
                        ctx.style,
                        ctx.fonts,
                        &marks(&cell.pieces),
                        spec.size,
                        spec.line_height,
                        inner_w,
                        map_align(cell.align),
                    ))
                };
                let pieces_h = pieces.as_ref().map_or(0.0, |laid| laid.height);
                let content_h = if images.is_empty() {
                    pieces_h
                } else if pieces.is_some() {
                    images_h + gap + pieces_h
                } else {
                    images_h
                };
                LaidCell {
                    pieces,
                    images,
                    content_h,
                    align: cell.align,
                }
            });
            if let Some(cell) = &laid {
                max_content = max_content.max(cell.content_h);
            }
            laid_cells.push(laid);
        }
        let row_h = (max_content + spec.pad_y * 2.0).max(spec.min_row_height);
        if row.header {
            if row_index == 0 {
                out.items.push(super::types::Item::FillCorners {
                    rect: Rect::new(origin_x, y, total, row_h),
                    color: colors.table_header,
                    corners: cpui::Corners {
                        top_left: spec.radius,
                        top_right: spec.radius,
                        bottom_right: 0.0,
                        bottom_left: 0.0,
                    },
                });
            } else {
                out.items.push(super::types::Item::Fill {
                    rect: Rect::new(origin_x, y, total, row_h),
                    color: colors.table_header,
                    radius: 0.0,
                });
            }
        }
        let mut divider_x = origin_x + widths[0];
        for col in 0..columns.saturating_sub(1) {
            out.items.push(super::types::Item::Fill {
                rect: Rect::new(divider_x, y, spec.border, row_h),
                color: colors.table_line,
                radius: 0.0,
            });
            divider_x += spec.border + widths[col + 1];
        }
        let mut col_x = origin_x;
        for (column, cell) in laid_cells.iter().enumerate() {
            let col_w = widths[column];
            let inner_w = (col_w - spec.pad_x * 2.0).max(1.0);
            if let Some(cell) = cell {
                let content_top =
                    y + spec.pad_y + ((row_h - cell.content_h - spec.pad_y * 2.0) * 0.5).max(0.0);
                let mut images_h = 0.0f32;
                let images_w: f32 = cell.images.iter().map(|img| img.display.0).sum();
                let shift = match cell.align {
                    crate::preview::html::HtmlAlign::Center => {
                        ((inner_w - images_w) * 0.5).max(0.0)
                    }
                    crate::preview::html::HtmlAlign::Right => (inner_w - images_w).max(0.0),
                    crate::preview::html::HtmlAlign::Left => 0.0,
                };
                for image in &cell.images {
                    out.items.push(super::types::Item::Image {
                        content: image.content.clone(),
                        rect: Rect::new(
                            col_x + spec.pad_x + shift + image.x,
                            content_top,
                            image.display.0,
                            image.display.1,
                        ),
                        radius: image.radius,
                        alt: image.alt.clone(),
                        source: image.source.clone(),
                    });
                    images_h = images_h.max(image.display.1);
                }
                if let Some(laid) = &cell.pieces {
                    let text_y = if cell.images.is_empty() {
                        content_top
                    } else {
                        content_top + images_h + gap
                    };
                    out.items.extend(inline_query::items(
                        laid,
                        ctx.fonts,
                        col_x + spec.pad_x,
                        text_y,
                    ));
                    out.push_inline(ctx.fonts, col_x + spec.pad_x, text_y, laid);
                }
            }
            col_x += col_w + spec.border;
        }
        y += row_h;
        if row_index + 1 < table.rows.len() {
            out.items.push(super::types::Item::Fill {
                rect: Rect::new(origin_x, y, total, spec.border),
                color: colors.table_line,
                radius: 0.0,
            });
            y += spec.border;
        }
    }
    let height = y - origin_y;
    out.items.push(super::types::Item::Border {
        rect: Rect::new(origin_x, origin_y, total, height),
        color: colors.table_line,
        width: spec.border,
        radius: spec.radius,
        inside: true,
    });
    if scroll {
        out.scrolls.push(super::types::ScrollRegion {
            rect: Rect::new(origin_x, origin_y, width, height),
            content_w: total,
        });
    }
    height
}
