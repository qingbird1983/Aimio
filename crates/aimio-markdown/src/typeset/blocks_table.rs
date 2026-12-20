//! 基座表格与列表排版（Phase-12 W1）。

use super::text::TextEngineExt;
use crate::document::{Align, Block, BlockKind, PlacePath, RichText};
use crate::scene::{FontSpec as Font, Rect};

use super::inline::{self, InlineLayout, Leaf};
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx, layout_block_into, wrap_path};
use super::types::{Item, ScrollRegion};
fn rich_plain(rich: &RichText) -> String {
    if rich.runs.is_empty() {
        return rich.text.clone();
    }
    let len = rich.text.len();
    let mut out = String::new();
    let mut cursor = 0usize;
    for run in &rich.runs {
        let start = run.range.start.min(len).max(cursor);
        let end = run.range.end.min(len).max(start);
        if start > cursor {
            out.push_str(&rich.text[cursor..start]);
        }
        if let Some(object) = &run.marks.inline {
            match object {
                crate::document::InlineObject::Image { alt, .. }
                | crate::document::InlineObject::ImageRef { alt, .. } => out.push_str(alt),
                crate::document::InlineObject::Break { .. } => out.push(' '),
                crate::document::InlineObject::RawHtml { .. }
                | crate::document::InlineObject::Math(_)
                | crate::document::InlineObject::FootnoteRef { .. } => {}
            }
        } else if end > start {
            out.push_str(&rich.text[start..end]);
        }
        cursor = end.max(cursor);
    }
    if cursor < len {
        out.push_str(&rich.text[cursor..]);
    }
    out
}

fn plain_chars(rich: &RichText) -> usize {
    rich_plain(rich).chars().count()
}

fn table_tsv(header: &[RichText], rows: &[Vec<RichText>]) -> String {
    let mut lines = Vec::with_capacity(rows.len() + 1);
    let mut push_row = |cells: &[RichText]| {
        let cells: Vec<String> = cells
            .iter()
            .map(|cell| {
                rich_plain(cell)
                    .replace(['\t', '\n', '\r'], " ")
                    .trim()
                    .to_owned()
            })
            .collect();
        lines.push(cells.join("\t"));
    };
    push_row(header);
    for row in rows {
        push_row(row);
    }
    lines.join("\n")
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
    let colors = ctx.style.colors;
    // 缩略行数预算（审计 16·8）：总行数含表头，与预览 `rows.truncate(max)` 同口径。
    let rows: &[Vec<RichText>] = match ctx.options.max_table_rows {
        Some(max) => &rows[..rows.len().min(max.max(1) - 1)],
        None => rows,
    };
    let ui = ctx.ui.of(out.id);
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
    let (widths, scroll) = crate::typeset::table::layout_widths(
        &max_chars,
        width,
        spec.max_auto_columns,
        spec.min_col_width,
        spec.border,
    );
    let total_w = crate::typeset::table::total_width(&widths, spec.border);
    let mut y = origin_y;
    for row_index in 0..=rows.len() {
        let is_header = row_index == 0;
        let cells: Vec<RichText> = if is_header {
            header.to_vec()
        } else {
            rows[row_index - 1].iter().take(cols).cloned().collect()
        };
        let font = if is_header {
            Font::ui(spec.size).weight(typo.table_header_weight)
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
                media: ctx.media,
                cell: true,
            };
            let cell_align = align.get(col).copied().unwrap_or(Align::None);
            let cell_align = super::layout::model_align(cell_align);
            let laid = inline::layout(
                &leaf,
                ctx.style,
                ctx.engine,
                font,
                spec.size,
                colors.text,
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
            out.items.push(Item::FillCorners {
                rect: Rect::new(origin_x, y, total_w, row_h),
                color: colors.table_header,
                corners: crate::scene::Corners {
                    top_left: spec.radius,
                    top_right: spec.radius,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
            });
        }
        // 列竖线（列间 1px，整行高）。
        let mut divider_x = origin_x + widths[0];
        for col in 0..cols.saturating_sub(1) {
            out.items.push(Item::Fill {
                rect: Rect::new(divider_x, y, spec.border, row_h),
                color: colors.table_line,
                radius: 0.0,
            });
            divider_x += spec.border + widths[col + 1];
        }
        for (cell_x, laid) in &laid_cells {
            let cell_top = y + spec.pad_y + ((row_h - content_h - spec.pad_y * 2.0) * 0.5).max(0.0);
            let items = inline_query::items(laid, ctx.engine, *cell_x + spec.pad_x, cell_top);
            out.items.extend(items);
            out.push_inline(ctx.engine, *cell_x + spec.pad_x, cell_top, laid);
        }
        y += row_h;
        if row_index < rows.len() {
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, y, total_w, spec.border),
                color: colors.table_line,
                radius: 0.0,
            });
            y += spec.border;
        }
    }
    let height = y - origin_y;
    // 外框描边（叠在表头底色之上）。
    out.items.push(Item::Border {
        rect: Rect::new(origin_x, origin_y, total_w, height),
        color: colors.table_line,
        width: spec.border,
        radius: spec.radius,
        inside: true,
    });
    if ui.hovered || ui.copied {
        let code_spec = &typo.code;
        let pill_font = Font::ui(code_spec.pill_font);
        let text = if ui.copied {
            ctx.localizer.text("preview-table-copied")
        } else {
            ctx.localizer.text("preview-table-copy")
        };
        let icon = if ui.copied {
            crate::scene::IconName::Check
        } else {
            crate::scene::IconName::Copy
        };
        let (bg, ink) = if ui.copied {
            (colors.code_copied_fill, colors.code_copied_ink)
        } else if ui.hover_action == Some(super::types::ActionKind::TableCopy) {
            (colors.code_pill_hover, colors.code_header_ink)
        } else {
            (colors.code_pill_fill, colors.code_header_ink)
        };
        let icon_size = code_spec.pill_font + 2.0;
        let gap = 6.0;
        let text_w = ctx.engine.width(pill_font, &text);
        let pill_w = code_spec.pill_pad_x * 2.0 + icon_size + gap + text_w;
        let pill_h = code_spec.pill_height;
        let pill_x = origin_x + total_w - 8.0 - pill_w;
        let pill_y = origin_y + 6.0;
        out.items.push(Item::Fill {
            rect: Rect::new(pill_x, pill_y, pill_w, pill_h),
            color: bg,
            radius: code_spec.pill_radius,
        });
        out.items.push(Item::Icon {
            name: icon,
            rect: Rect::new(
                pill_x + code_spec.pill_pad_x,
                pill_y + (pill_h - icon_size) * 0.5,
                icon_size,
                icon_size,
            ),
            color: ink,
        });
        let baseline = pill_y + inline::baseline_in(&ctx.engine.font_metrics(pill_font), pill_h);
        out.items.push(Item::Text {
            x: pill_x + code_spec.pill_pad_x + icon_size + gap,
            baseline_y: baseline,
            text,
            font: pill_font,
            color: ink,
        });
        out.items.push(Item::Action {
            kind: super::types::ActionKind::TableCopy,
            rect: Rect::new(pill_x, pill_y, pill_w, pill_h),
            payload: table_tsv(header, rows),
        });
    }
    if scroll {
        out.scrolls.push(ScrollRegion {
            rect: Rect::new(origin_x, origin_y, width, height),
            content_w: total_w,
        });
    }
    height
}

/// 任务标记 `[ ]`/`[x]` 在模型源码中的字节偏移（首行内最早出现者；对不上源码时为 `None`）。
fn task_marker_start(source: &str, item: &Block) -> Option<usize> {
    let range = item.source.clone();
    let raw = source.get(range.clone())?;
    let head = raw.split('\n').next().unwrap_or(raw);
    let rel = ["[ ]", "[x]", "[X]"]
        .into_iter()
        .filter_map(|marker| head.find(marker))
        .min()?;
    let start = range.start + rel;
    let marker = source.get(start..start + 3)?;
    matches!(marker, "[ ]" | "[x]" | "[X]").then_some(start)
}

/// 任务项无障碍名：子块里的第一段纯文本。
fn task_label(item: &Block) -> String {
    item.children
        .iter()
        .find_map(|child| {
            let text = child.text.text.trim();
            (!text.is_empty()).then(|| text.to_owned())
        })
        .unwrap_or_default()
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
        let marker_x = text_x - indent;
        let line_top = y;
        if ordered && checked.is_none() {
            let label = crate::typeset::list::ordered_label(
                start.unwrap_or(1) + item_index as u32,
                env.list_depth,
            );
            let font = Font::ui(spec.marker_size).tabular_nums();
            // 预览 ui.text 元素宽取整到整像素（右对齐定位口径一致）。
            let w = ctx.engine.width(font, &label).ceil();
            let marker_baseline = line_top
                + inline::baseline_in(&ctx.engine.font_metrics(font), typo.body.line_height);
            let marker_x = text_x - spec.marker_right - w;
            out.items.push(Item::Text {
                x: marker_x,
                baseline_y: marker_baseline,
                text: label.clone(),
                font,
                color: ctx.style.colors.marker,
            });
            out.items.push(Item::Label {
                rect: Rect::new(marker_x, line_top, w, typo.body.line_height),
                text: label,
            });
        } else if let Some(checked) = checked {
            let z = typo.body.size / 16.0;
            let size = 16.0 * z;
            let top = line_top + ((typo.body.line_height - size) / 2.0).max(0.0);
            let rect = Rect::new(marker_x, top, size, size);
            out.items.push(Item::Task {
                rect: Rect::new(marker_x, line_top, spec.indent, typo.body.line_height),
                checked,
                block: out.id,
                start: task_marker_start(ctx.source, item),
                label: task_label(item),
            });
            out.items.push(Item::Checkbox {
                rect,
                checked,
                radius: 4.0 * z,
                stroke: 1.0f32.max(z),
                tick: 1.75 * z,
                checked_fill: ctx.style.colors.link,
                border: ctx.style.colors.task_border,
            });
        } else {
            let color = ctx.style.colors.marker;
            let cy = line_top + typo.body.line_height / 2.0;
            let dot = spec.dot_size;
            let dot_x = text_x - spec.marker_offset;
            let cx = dot_x + dot / 2.0;
            match env.list_depth % 3 {
                0 => out.items.push(Item::Fill {
                    rect: Rect::new(dot_x, cy - dot / 2.0, dot, dot),
                    color,
                    radius: dot / 2.0,
                }),
                1 => {
                    let stroke = 1.0f32.max(typo.body.size / 16.0);
                    out.items.push(Item::Ring {
                        center: (cx, cy),
                        radius: ((dot - stroke) / 2.0).max(0.0),
                        width: stroke,
                        color,
                    });
                }
                _ => {
                    let square = spec.square_size;
                    out.items.push(Item::Fill {
                        rect: Rect::new(cx - square / 2.0, cy - square / 2.0, square, square),
                        color,
                        radius: 0.0,
                    });
                }
            }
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
