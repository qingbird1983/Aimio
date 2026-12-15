//! 表格环节（W5）：自研表格布局——单元格富文本、列宽按内容比例、GFM 对齐、宽表横向滚动。
//!
//! 宽度规则：每列先按内容测量自然宽（夹在 `min_col_width..=max_col_width`）；总自然宽不超过
//! 可用宽时按自然宽比例铺满一列宽，超过时保持自然宽并包进横向滚动容器（不压缩、不裁切）。

use aimio_md::{Align as MdAlign, Document, Node, NodeKind};
use cpui::{Align as TextAlign, Font, Ui};

use crate::preview::document_theme::{DocumentColors, TYPOGRAPHY};
use crate::preview::footnote::FootnoteIndex;
use crate::preview::md_inline::{plain_text, render_cell_runs};
use crate::preview::md_view::{LinkClick, click_link};

/// 计算列宽：返回（每列宽，是否需要横向滚动）。
pub(crate) fn layout_widths(natural: &[f32], available: f32) -> (Vec<f32>, bool) {
    let total: f32 = natural.iter().sum();
    if natural.is_empty() {
        return (Vec::new(), false);
    }
    if total <= available {
        let scale = available.max(1.0) / total.max(0.001);
        (natural.iter().map(|width| width * scale).collect(), false)
    } else {
        (natural.to_vec(), true)
    }
}

fn text_align(align: MdAlign) -> TextAlign {
    match align {
        MdAlign::Center => TextAlign::Center,
        MdAlign::Right => TextAlign::End,
        MdAlign::None | MdAlign::Left => TextAlign::Start,
    }
}

/// 渲染一张 GFM 表格（第一行为表头）。
pub(crate) fn render(
    ui: &mut Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    links: &mut Option<LinkClick>,
    footnotes: &FootnoteIndex,
) {
    let spec = &TYPOGRAPHY.table;
    let rows: Vec<&Node> = node.children().iter().collect();
    if rows.is_empty() {
        return;
    }
    let columns = rows
        .iter()
        .map(|row| row.children().len())
        .max()
        .unwrap_or(0);
    if columns == 0 {
        return;
    }
    let aligns: Vec<MdAlign> = match node.kind() {
        NodeKind::Table { align } => (0..columns)
            .map(|index| align.get(index).copied().unwrap_or(MdAlign::None))
            .collect(),
        _ => vec![MdAlign::None; columns],
    };

    // 按内容测量每列自然宽（表头按加粗测量）。
    let system = ui.font_system();
    let mut natural = vec![spec.min_col_width; columns];
    for (row_index, row) in rows.iter().enumerate() {
        let font = if row_index == 0 {
            Font::ui(spec.size).bold()
        } else {
            Font::ui(spec.size)
        };
        for (column, cell) in row.children().iter().enumerate().take(columns) {
            let text = plain_text(cell);
            let width = system.measure(font, &text) + spec.pad_x * 2.0;
            natural[column] = natural[column].max(width);
        }
    }
    for width in &mut natural {
        *width = width.clamp(spec.min_col_width, spec.max_col_width);
    }
    let available = ui.available_width().max(1.0);
    let (widths, scroll) = layout_widths(&natural, available);
    let total: f32 = widths.iter().sum();

    let content = |ui: &mut Ui<'_>| {
        ui.column()
            .w(total)
            .rounded(spec.radius)
            .border(spec.border, colors.border)
            .children(|ui| {
                for (row_index, row) in rows.iter().enumerate() {
                    let header = row_index == 0;
                    let row_style = ui.row().w(total).min_h(spec.min_row_height).items_stretch();
                    let row_style = if header {
                        row_style.bg(colors.code_bg).rounded_t(spec.radius)
                    } else {
                        row_style
                    };
                    row_style.children(|ui| {
                        for column in 0..columns {
                            let cell = row.children().get(column);
                            ui.column()
                                .w(widths[column])
                                .px(spec.pad_x)
                                .py(spec.pad_y)
                                .justify_center()
                                .children(|ui| {
                                    let Some(cell) = cell else {
                                        return;
                                    };
                                    let element = ui
                                        .rich_text::<String>(|t| {
                                            render_cell_runs(
                                                t, doc, cell, colors, header, footnotes,
                                            );
                                        })
                                        .w_fill()
                                        .line_height(spec.line_height)
                                        .text_size(spec.size)
                                        .text_align(text_align(aligns[column]));
                                    if let Some(url) = element.selectable().clicked_key() {
                                        click_link(&url, links);
                                    }
                                });
                        }
                    });
                    if row_index + 1 < rows.len() {
                        ui.column()
                            .w(total)
                            .h(spec.border)
                            .bg(colors.border)
                            .children(|_| {});
                    }
                }
            });
    };

    if scroll {
        ui.scroll().flex_row().w_fill().children(content);
    } else {
        ui.column().w_fill().children(content);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_tables_scale_to_fill_available_width() {
        let (widths, scroll) = layout_widths(&[100.0, 200.0, 100.0], 800.0);
        assert!(!scroll);
        assert!((widths.iter().sum::<f32>() - 800.0).abs() < 0.01);
        assert!((widths[0] - 200.0).abs() < 0.01);
        assert!((widths[1] - 400.0).abs() < 0.01);
        assert!((widths[2] - 200.0).abs() < 0.01);
    }

    #[test]
    fn wide_tables_keep_natural_width_and_request_scroll() {
        let (widths, scroll) = layout_widths(&[300.0, 300.0, 300.0], 820.0);
        assert!(scroll);
        assert_eq!(widths, vec![300.0, 300.0, 300.0]);
    }

    #[test]
    fn empty_tables_produce_no_columns() {
        assert_eq!(layout_widths(&[], 820.0), (Vec::new(), false));
    }
}
