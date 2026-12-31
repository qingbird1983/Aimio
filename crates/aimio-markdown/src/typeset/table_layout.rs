//! 表格排版（GFM/HTML 统一 `LayoutTable`）：列宽/行高/单元格图文/复制胶囊。

use super::inline::{self, InlineLayout, Leaf};
use super::inline_flat::{FlatInline, flatten_inlines};
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx};
use super::types::{Item, ScrollRegion};
use crate::scene::{Align, FontSpec as Font, Rect};
use crate::semantic::image::ImageNode;
use crate::semantic::source::LayoutTable;

fn shift_item_y(item: &mut Item, delta: f32) {
    if delta == 0.0 {
        return;
    }
    match item {
        Item::Image { rect, .. } => rect.y += delta,
        Item::Text { baseline_y, .. } => *baseline_y += delta,
        Item::A11yImage { rect, .. } => rect.y += delta,
        Item::Link {
            rect, underline_y, ..
        } => {
            rect.y += delta;
            *underline_y += delta;
        }
        Item::Math {
            baseline_y, rect, ..
        } => {
            *baseline_y += delta;
            rect.y += delta;
        }
        Item::Mermaid { y, .. } => *y += delta,
        Item::Fill { rect, .. }
        | Item::FillCorners { rect, .. }
        | Item::Border { rect, .. }
        | Item::Task { rect, .. }
        | Item::Checkbox { rect, .. }
        | Item::Icon { rect, .. }
        | Item::NativeIcon { rect, .. }
        | Item::Label { rect, .. }
        | Item::Action { rect, .. } => rect.y += delta,
        Item::Ring { center, .. } => center.1 += delta,
    }
}

struct LaidCell {
    x: f32,
    pieces: Option<InlineLayout>,
    image_items: Vec<Item>,
    media_slots: Vec<super::types::MediaSlot>,
    images_h: f32,
    content_h: f32,
}

fn shift_slot_y(slot: &mut super::types::MediaSlot, delta: f32) {
    if delta == 0.0 {
        return;
    }
    slot.rect.y += delta;
    slot.chrome_rect.y += delta;
    slot.hit_rect.y += delta;
    slot.ring_rect.y += delta;
    for button in &mut slot.buttons {
        button.rect.y += delta;
    }
}

/// 统一表格排版：GFM 与 HTML `<table>` 共用列宽/行高/单元格图文/复制胶囊。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_table(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    table: &LayoutTable,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = &typo.table;
    let colors = ctx.style.colors;
    let z = typo.z();
    let columns = table
        .rows
        .iter()
        .map(|row| row.cells.len())
        .max()
        .unwrap_or(0);
    if columns == 0 {
        return 0.0;
    }
    let row_limit = match ctx.options.max_table_rows {
        Some(max) => table.rows.len().min(max.max(1)),
        None => table.rows.len(),
    };
    let (widths, scroll) =
        super::table_width::column_widths(table, columns, width.max(1.0), ctx.style);
    let total = crate::typeset::table::total_width(&widths, spec.border);
    let gap = 4.0 * z;
    let mut y = origin_y;
    for (row_index, row) in table.rows.iter().take(row_limit).enumerate() {
        let mut laid_cells: Vec<Option<LaidCell>> = Vec::with_capacity(columns);
        let mut max_content = 0.0f32;
        let mut col_x = origin_x;
        for (column, &col_w) in widths.iter().enumerate() {
            let laid = row.cells.get(column).map(|cell| {
                layout_table_cell(
                    ctx, out, table, row.header, cell, col_w, col_x, origin_x, width, env, gap,
                )
            });
            if let Some(cell) = &laid {
                max_content = max_content.max(cell.content_h);
            }
            laid_cells.push(laid);
            col_x += col_w + spec.border;
        }
        let row_h = (max_content + spec.pad_y * 2.0).max(spec.min_row_height);
        push_table_row_background(
            out, row.header, row_index, origin_x, y, row_h, total, &widths, columns, spec, colors,
        );
        push_table_cells(ctx, out, table.from_html, laid_cells, y, row_h, gap, spec);
        y += row_h;
        if row_index + 1 < row_limit {
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, y, total, spec.border),
                color: colors.table_line,
                radius: 0.0,
            });
            y += spec.border;
        }
    }
    let table_h = y - origin_y;
    // 横滚表外框固定为可视区宽度（左右边线始终在视口内），内部列线/背景随内容滚动。
    let border_w = if scroll { width } else { total };
    out.items.push(Item::Border {
        rect: Rect::new(origin_x, origin_y, border_w, table_h),
        color: colors.table_line,
        width: spec.border,
        radius: spec.radius,
        inside: true,
    });
    push_table_copy_chrome(ctx, out, table, origin_x, origin_y, total, width, row_limit);
    if scroll {
        // 横向滚动容器含底部滚动条留白（条最宽 10 + 距边 2）：条落在表格下方块底内，不压最后一行。
        const SCROLLBAR_RESERVE: f32 = 12.0;
        let height = table_h + SCROLLBAR_RESERVE;
        out.scrolls.push(ScrollRegion {
            rect: Rect::new(origin_x, origin_y, width, height),
            content_w: total,
        });
        return height;
    }
    table_h
}

#[allow(clippy::too_many_arguments)]
fn layout_table_cell(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    table: &LayoutTable,
    row_header: bool,
    cell: &crate::semantic::source::LayoutCell,
    col_w: f32,
    col_x: f32,
    origin_x: f32,
    width: f32,
    env: BlockEnv,
    gap: f32,
) -> LaidCell {
    let typo = &ctx.style.typo;
    let spec = &typo.table;
    let colors = ctx.style.colors;
    let ui = ctx.ui.of(out.id);
    let smart_caret = (ctx.options.mark_visibility == crate::typeset::types::MarkVisibility::Smart)
        .then_some(ui.caret.clone())
        .flatten();
    let inner_w = (col_w - spec.pad_x * 2.0).max(1.0);
    let atoms = flatten_inlines(&cell.inlines);
    let mut images: Vec<ImageNode> = Vec::new();
    let mut anchors: Vec<Option<(crate::document::DocPos, u32)>> = Vec::new();
    for atom in &atoms {
        let Some(image) = atom.image() else {
            continue;
        };
        let mut node = image.clone();
        if node.link.is_none()
            && let Some(url) = &atom.link
        {
            node.link = Some(crate::semantic::LinkTarget::Url {
                url: url.clone(),
                title: None,
            });
        }
        let index = images.len();
        let anchor = if table.from_html {
            cell.image_ordinals.get(index).map(|&ordinal| {
                (
                    crate::document::DocPos {
                        block: out.id,
                        path: crate::document::PlacePath::Text,
                        offset: 0,
                    },
                    ordinal,
                )
            })
        } else if let crate::semantic::source::InlineSource::Anchor(offset) = &atom.source {
            Some((
                crate::document::DocPos {
                    block: out.id,
                    path: cell.path.clone(),
                    offset: *offset,
                },
                0,
            ))
        } else {
            None
        };
        images.push(node);
        anchors.push(anchor);
    }
    let align = cell.align.unwrap_or(Align::Left);
    let image_sources: Vec<Option<super::images::RowSource>> = (0..images.len())
        .map(|index| {
            cell.image_tags
                .get(index)
                .and_then(|entry| entry.as_ref())
                .map(|(text, offset)| super::images::RowSource {
                    text: text.clone(),
                    offset: *offset,
                    editable: true,
                })
        })
        .collect();
    let (images_h, image_items, media_slots) = if images.is_empty() {
        (0.0, Vec::new(), Vec::new())
    } else {
        let mut tmp = BuiltBlock::new(out.id);
        let refs: Vec<&ImageNode> = images.iter().collect();
        let h = super::images::layout_image_row(
            ctx,
            &mut tmp,
            &refs,
            &anchors,
            &image_sources,
            align,
            inner_w,
            0.0,
            true,
            col_x + spec.pad_x,
            0.0,
        );
        super::images::extend_requests(out, tmp.media_requests);
        // 表格内图片源码卡统一用整表宽在表下方展开（不挤在窄单元格列里折行）。
        for slot in &mut tmp.media {
            if slot.source.is_some() {
                slot.source_x = origin_x;
                slot.source_width = width;
            }
        }
        (h, tmp.items, tmp.media)
    };
    let text_atoms: Vec<FlatInline> = atoms.into_iter().filter(|atom| !atom.is_image()).collect();
    let pieces = if text_atoms.is_empty() {
        if images.is_empty() && ctx.options.editing && !table.from_html {
            Some(inline::empty_anchor_line(
                ctx.engine,
                out.id,
                &cell.path,
                inner_w,
                spec.size,
                spec.line_height,
            ))
        } else {
            None
        }
    } else {
        let font = if !table.from_html && row_header {
            Font::ui(spec.size).weight(typo.table_header_weight)
        } else {
            Font::ui(spec.size)
        };
        let leaf = Leaf {
            block: out.id,
            path: &cell.path,
            atoms: &text_atoms,
            media: ctx.media,
            cell: true,
            mark_visibility: ctx.options.mark_visibility,
            caret: smart_caret.as_ref(),
            heading_level: None,
        };
        Some(inline::layout(
            &leaf,
            ctx.style,
            ctx.engine,
            font,
            spec.size,
            colors.text,
            spec.line_height,
            inner_w,
            None,
            env.task_done,
            align,
            true,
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
        x: col_x + spec.pad_x,
        pieces,
        image_items,
        media_slots,
        images_h,
        content_h,
    }
}

#[allow(clippy::too_many_arguments)]
fn push_table_row_background(
    out: &mut BuiltBlock,
    header: bool,
    row_index: usize,
    origin_x: f32,
    y: f32,
    row_h: f32,
    total: f32,
    widths: &[f32],
    columns: usize,
    spec: &crate::render::typography::TableSpec,
    colors: crate::render::DocumentColors,
) {
    if header {
        if row_index == 0 {
            out.items.push(Item::FillCorners {
                rect: Rect::new(origin_x, y, total, row_h),
                color: colors.table_header,
                corners: crate::scene::Corners {
                    top_left: spec.radius,
                    top_right: spec.radius,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                },
            });
        } else {
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, y, total, row_h),
                color: colors.table_header,
                radius: 0.0,
            });
        }
    }
    let mut divider_x = origin_x + widths[0];
    for col in 0..columns.saturating_sub(1) {
        out.items.push(Item::Fill {
            rect: Rect::new(divider_x, y, spec.border, row_h),
            color: colors.table_line,
            radius: 0.0,
        });
        divider_x += spec.border + widths[col + 1];
    }
}

#[allow(clippy::too_many_arguments)]
fn push_table_cells(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    from_html: bool,
    laid_cells: Vec<Option<LaidCell>>,
    y: f32,
    row_h: f32,
    gap: f32,
    spec: &crate::render::typography::TableSpec,
) {
    for cell in laid_cells.into_iter().flatten() {
        let content_top =
            y + spec.pad_y + ((row_h - cell.content_h - spec.pad_y * 2.0) * 0.5).max(0.0);
        for mut item in cell.image_items {
            shift_item_y(&mut item, content_top);
            out.items.push(item);
        }
        for mut slot in cell.media_slots {
            shift_slot_y(&mut slot, content_top);
            out.media.push(slot);
        }
        if let Some(laid) = &cell.pieces {
            let text_y = if cell.images_h <= 0.0 {
                content_top
            } else {
                content_top + cell.images_h + gap
            };
            let items = inline_query::items(laid, ctx.engine, cell.x, text_y, out.id);
            out.items.extend(items);
            let first_line = out.lines.len();
            out.push_inline(ctx.engine, cell.x, text_y, laid);
            if from_html {
                for line in &mut out.lines[first_line..] {
                    line.html_table = true;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_table_copy_chrome(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    table: &LayoutTable,
    origin_x: f32,
    origin_y: f32,
    total: f32,
    width: f32,
    row_limit: usize,
) {
    if ctx.ui.hide_table_copy {
        return;
    }
    let typo = &ctx.style.typo;
    let colors = ctx.style.colors;
    let ui = ctx.ui.of(out.id);
    // 表格复制图标（纯图标、无文字）：移到表格右上边外侧，悬停显隐与底色由场景按瞬时 UiState 消费。
    // HTML 表格的块级源码按钮由 finish_block_chrome 在同一列正下方堆叠。
    let copy = super::media_card::BTN;
    let icon_size = super::media_card::ICON;
    let icon = if ui.copied {
        crate::scene::IconName::Check
    } else {
        crate::scene::IconName::Copy
    };
    let (fill, ink, hover_fill) = if ui.copied {
        (colors.code_copied_fill, colors.code_copied_ink, None)
    } else {
        (
            colors.code_fill,
            colors.code_header_ink,
            Some(colors.code_border_hover),
        )
    };
    let right_edge = origin_x + total.min(width);
    // 贴表格右缘放，占满列右 24px 页边（按钮 24，图标 16 居中自带视觉 4px 间距），
    // 不与滚动条槽/滚动条重叠。
    let btn_x = right_edge;
    let btn_y = origin_y;
    let inset = (copy - icon_size) * 0.5;
    out.chrome.push(super::types::BlockChrome {
        kind: super::types::ActionKind::TableCopy,
        rect: Rect::new(btn_x, btn_y, copy, copy),
        radius: super::media_card::BTN_RADIUS,
        icon,
        icon_rect: Rect::new(btn_x + inset, btn_y + inset, icon_size, icon_size),
        text: String::new(),
        text_x: 0.0,
        baseline_y: 0.0,
        font: Font::chrome(typo.code.pill_font),
        fill: Some(fill),
        hover_fill,
        ink,
        visible: ui.copied,
        hover_only: false,
        payload: super::table::tsv(table, row_limit),
    });
}
