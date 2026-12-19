//! 表格网格绘制（对齐 `preview/table.rs`）：表头底色顶部圆角、列竖线/行横线 1px、
//! 外框圆角描边；文本由 `paint.rs` 按单元格布局绘制。

use cpui::{Corners, Painter, Path, Rect, StrokeStyle};

use crate::preview::document_theme::ReadingStyle;

use super::RichEditorState;

pub(crate) fn table_total_height(table: &super::boxes::TableBox) -> f32 {
    let Some(&last_top) = table.row_tops.last() else {
        return 0.0;
    };
    let last_h = table.row_heights.last().copied().unwrap_or(0.0);
    last_top + last_h - table.y
}

pub(crate) fn paint_tables(
    p: &mut Painter<'_>,
    state: &RichEditorState,
    style: &ReadingStyle,
    visible_top: f32,
    visible_bottom: f32,
    col_x: f32,
) {
    let colors = style.colors;
    for table in state.tables.values() {
        if table.cols == 0 || table.row_heights.is_empty() {
            continue;
        }
        let x = col_x + table.x;
        let y = table.y;
        let total_h = table_total_height(table);
        if y + total_h < visible_top || y > visible_bottom {
            continue;
        }
        // 表头整行底色（仅顶部圆角，与预览 `rounded_t(spec.radius)` 一致）。
        let radius = table.radius;
        let header_corners = Corners {
            top_left: radius,
            top_right: radius,
            bottom_right: 0.0,
            bottom_left: 0.0,
        };
        p.rounded(
            Rect::new(x, y, table.total, table.row_heights[0]),
            header_corners,
            colors.table_header,
        );
        // 列间竖线（在列之间，不含外框）。
        let mut widths_sum = 0.0f32;
        for col in 0..table.cols.saturating_sub(1) {
            widths_sum += table.widths.get(col).copied().unwrap_or(0.0);
            let dx = x + widths_sum + col as f32 * table.border;
            p.rect(Rect::new(dx, y, table.border, total_h), colors.table_line);
        }
        // 行间横线 1px（末行之后无）。
        for row in 0..table.row_heights.len().saturating_sub(1) {
            let dy = table.row_tops[row] + table.row_heights[row];
            p.rect(
                Rect::new(x, dy, table.total, table.border),
                colors.table_line,
            );
        }
        // 外框圆角描边（覆盖在表头底色之上）。
        let mut path = Path::new();
        path.rounded_rect(Rect::new(x, y, table.total, total_h), radius);
        p.stroke_path(&path, StrokeStyle::new(table.border), colors.table_line);
    }
}
