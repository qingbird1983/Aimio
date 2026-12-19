//! 表格网格绘制（对齐 `preview/table.rs`）：表头底色顶部圆角、列竖线/行横线 1px、
//! 外框圆角描边；宽表按横向偏移移位并按视口裁剪，表底绘制横向滚动条。
//! 文本由 `paint.rs` 按单元格布局绘制（同一偏移/视口裁剪）。

use cpui::{Corners, Painter, Path, Rect, StrokeStyle};

use crate::preview::document_theme::ReadingStyle;

use super::{RichEditorState, table_scroll};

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
        let offset = table.offset_x;
        let view_left = x;
        let view_right = x + table.viewport_w;
        let content_left = x - offset;
        let content_right = content_left + table.total;
        let clip_left = content_left.max(view_left);
        let clip_right = content_right.min(view_right);
        if clip_right <= clip_left {
            continue;
        }
        // 表头整行底色（仅顶部圆角；被视口裁切的一侧不圆角，与预览 `rounded_t` 同口径）。
        let radius = table.radius;
        let left_seen = content_left >= view_left - 0.5;
        let right_seen = content_right <= view_right + 0.5;
        let header_corners = Corners {
            top_left: if left_seen { radius } else { 0.0 },
            top_right: if right_seen { radius } else { 0.0 },
            bottom_right: 0.0,
            bottom_left: 0.0,
        };
        p.rounded(
            Rect::new(clip_left, y, clip_right - clip_left, table.row_heights[0]),
            header_corners,
            colors.table_header,
        );
        // 列间竖线（在列之间，不含外框）；只画落在视口内的部分。
        let mut widths_sum = 0.0f32;
        for col in 0..table.cols.saturating_sub(1) {
            widths_sum += table.widths.get(col).copied().unwrap_or(0.0);
            let dx = content_left + widths_sum + col as f32 * table.border;
            let left = dx.max(view_left);
            let right = (dx + table.border).min(view_right);
            if right > left {
                p.rect(Rect::new(left, y, right - left, total_h), colors.table_line);
            }
        }
        // 行间横线 1px（末行之后无）。
        for row in 0..table.row_heights.len().saturating_sub(1) {
            let dy = table.row_tops[row] + table.row_heights[row];
            p.rect(
                Rect::new(clip_left, dy, clip_right - clip_left, table.border),
                colors.table_line,
            );
        }
        if !table.scrollable {
            // 外框圆角描边（覆盖在表头底色之上）。
            let mut path = Path::new();
            path.rounded_rect(Rect::new(x, y, table.total, total_h), radius);
            p.stroke_path(&path, StrokeStyle::new(table.border), colors.table_line);
        } else {
            // 滚动表：只画可见的上下边线（左右被视口裁切，不画闭合外框）。
            p.rect(
                Rect::new(clip_left, y, clip_right - clip_left, table.border),
                colors.table_line,
            );
            p.rect(
                Rect::new(
                    clip_left,
                    y + total_h - table.border,
                    clip_right - clip_left,
                    table.border,
                ),
                colors.table_line,
            );
        }
    }
    table_scroll::paint_bars(p, state, &style.colors, visible_top, visible_bottom, col_x);
}
