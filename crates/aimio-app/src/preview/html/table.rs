//! HTML `<table>` 渲染（自 `mod.rs` 拆出）：列宽（文本权重 + 图片/`width` 下限）、
//! 单元格内图片与文字按块顺序排布；复用 `preview/table` 的宽度工具与同一套视觉 token。

use std::path::Path;

use cpui::Ui;

use super::img;
use super::{push_piece, text_align};
use crate::preview::code::CodeCtx;
use crate::preview::document_theme::ReadingStyle;
use crate::preview::inline_text;
use crate::preview::md_view::{LinkClick, click_link};
use crate::preview::table::{column_weights, total_width};
use aimio_markdown::semantic::html::HtmlTable;
use aimio_markdown::semantic::{Align, ImageSizing};

/// HTML 表格列宽：≤ `max_auto_columns` 列铺满可用宽（权重同 Markdown 表格），
/// 图片固定 px 与单元格 `width` 属性作为列宽下限；更多列最小可读宽横滚。
fn column_widths(
    table: &HtmlTable,
    columns: usize,
    available: f32,
    colors: &ReadingStyle,
) -> (Vec<f32>, bool) {
    let spec = &colors.typo.table;
    let z = if colors.still {
        colors.typo.body.size / 16.0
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
                Some(ImageSizing::Px(px)) => mins[column] = mins[column].max(px * z),
                Some(ImageSizing::Percent(p)) => {
                    pcts[column] = Some(p.max(pcts[column].unwrap_or(0.0)));
                }
                _ => {}
            }
            for image in &cell.images {
                if let Some(ImageSizing::Px(px)) = image.width {
                    mins[column] = mins[column].max(px * z + spec.pad_x * 2.0);
                }
            }
        }
    }
    if columns > spec.max_auto_columns {
        let widths = (0..columns)
            .map(|c| spec.min_col_width.max(mins[c]))
            .collect();
        return (widths, true);
    }
    let dividers = spec.border * columns.saturating_sub(1) as f32;
    let inner_available = (available - dividers).max(1.0);
    let char_weights = column_weights(&max_chars);
    // `<td width="33%">` 这类百分比列宽优先于字符权重；未指定列按字符权重分剩余份额。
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
        // 最小需求超出可用宽（如多列大图）：按需求等比压到可用宽，不横向滚动。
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

/// HTML `<table>` → 自研表格布局（单元格内图片按 HTML `<img>`/`<picture>` 规则渲染）。
pub(super) fn render_html_table(
    ui: &mut Ui<'_>,
    base: &Path,
    table: &HtmlTable,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
    code: &mut CodeCtx<'_>,
) {
    let spec = &colors.typo.table;
    let columns = table
        .rows
        .iter()
        .map(|row| row.cells.len())
        .max()
        .unwrap_or(0);
    if columns == 0 {
        return;
    }
    let available = if colors.content_width > 0.0 {
        colors.content_width
    } else {
        ui.available_width()
    }
    .max(1.0);
    let (widths, scroll) = column_widths(table, columns, available, colors);
    let total = total_width(&widths, spec.border);
    let gap = 4.0 * colors.typo.body.size / 16.0;
    let rows = &table.rows;
    let mut content = |ui: &mut Ui<'_>| {
        ui.column().w(total).rounded(spec.radius).children(|ui| {
            for (row_index, row) in rows.iter().enumerate() {
                let mut row_style = ui.row().w(total).min_h(spec.min_row_height).items_stretch();
                if row_index == 0 {
                    row_style = row_style.rounded_t(spec.radius);
                }
                if row.header {
                    row_style = row_style.bg(colors.table_header);
                }
                row_style.children(|ui| {
                    for (column, &width) in widths.iter().enumerate() {
                        if column > 0 {
                            ui.column()
                                .w(spec.border)
                                .bg(colors.table_line)
                                .children(|_| {});
                        }
                        let cell = row.cells.get(column);
                        ui.column()
                            .w(width)
                            .px(spec.pad_x)
                            .py(spec.pad_y)
                            .justify_center()
                            .gap(gap)
                            .children(|ui| {
                                let Some(cell) = cell else {
                                    return;
                                };
                                let inner_width = (width - spec.pad_x * 2.0).max(1.0);
                                if !cell.images.is_empty() {
                                    let row = match cell.align.unwrap_or(Align::Left) {
                                        Align::Center => ui.row().w_fill().justify_center(),
                                        Align::Right => ui.row().w_fill().justify_end(),
                                        Align::Left => ui.row().w_fill().justify_start(),
                                    };
                                    row.children(|ui| {
                                        for image in &cell.images {
                                            img::render_image_in(
                                                ui,
                                                base,
                                                image,
                                                inner_width,
                                                colors,
                                                code,
                                            );
                                        }
                                    });
                                }
                                if cell.pieces.is_empty() {
                                    return;
                                }
                                let align = text_align(cell.align.unwrap_or(Align::Left));
                                let element = inline_text::rich_text(ui, |t| {
                                    for piece in &cell.pieces {
                                        push_piece(t, piece, colors);
                                    }
                                })
                                .w(inner_width)
                                .line_height(spec.line_height)
                                .text_size(spec.size)
                                .text_align(align);
                                if !colors.still
                                    && let Some(url) = element.selectable().clicked_key()
                                {
                                    click_link(&url, links);
                                }
                            });
                    }
                });
                if row_index + 1 < rows.len() {
                    ui.column()
                        .w(total)
                        .h(spec.border)
                        .bg(colors.table_line)
                        .children(|_| {});
                }
            }
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .right(0.)
                .bottom(0.)
                .rounded(spec.radius)
                .border(spec.border, colors.table_line)
                .children(|_| {});
        });
    };
    if scroll {
        ui.scroll().flex_row().w_fill().children(&mut content);
    } else {
        ui.column().w_fill().children(&mut content);
    }
}
