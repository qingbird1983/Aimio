//! 基座表格与列表排版（Phase-12 M3）：GFM/HTML 统一 `LayoutTable`；列表消费 L1 投影块。

use super::text::TextEngineExt;
use crate::scene::{Align, FontSpec as Font, Rect};
use crate::semantic::image::ImageNode;
use crate::semantic::source::{LayoutBlock, LayoutFamily, LayoutTable};

use super::inline::{self, InlineLayout, Leaf};
use super::inline_flat::{FlatInline, flatten_inlines};
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx};
use super::types::{Item, ScrollRegion};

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
        | Item::Action { rect, .. }
        | Item::ImageLinkAction { rect, .. } => rect.y += delta,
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
    let row_limit = match ctx.options.max_table_rows {
        Some(max) => table.rows.len().min(max.max(1)),
        None => table.rows.len(),
    };
    let (widths, scroll) =
        super::table_width::column_widths(table, columns, width.max(1.0), ctx.style);
    let total = crate::typeset::table::total_width(&widths, spec.border);
    let ui = ctx.ui.of(out.id);
    let smart_caret = (ctx.options.mark_visibility == crate::typeset::types::MarkVisibility::Smart)
        .then_some(ui.caret.clone())
        .flatten();
    let gap = 4.0 * z;
    let mut y = origin_y;
    for (row_index, row) in table.rows.iter().take(row_limit).enumerate() {
        let mut laid_cells: Vec<Option<LaidCell>> = Vec::with_capacity(columns);
        let mut max_content = 0.0f32;
        let mut col_x = origin_x;
        for (column, &col_w) in widths.iter().enumerate() {
            let inner_w = (col_w - spec.pad_x * 2.0).max(1.0);
            let laid = row.cells.get(column).map(|cell| {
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
                    } else if let crate::semantic::source::InlineSource::Anchor(offset) =
                        &atom.source
                    {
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
                        false,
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
                let text_atoms: Vec<FlatInline> =
                    atoms.into_iter().filter(|atom| !atom.is_image()).collect();
                let pieces = if text_atoms.is_empty() {
                    if images.is_empty() && env.editing && !table.from_html {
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
                    let font = if !table.from_html && row.header {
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
                        env.editing,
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
            });
            if let Some(cell) = &laid {
                max_content = max_content.max(cell.content_h);
            }
            laid_cells.push(laid);
            col_x += col_w + spec.border;
        }
        let row_h = (max_content + spec.pad_y * 2.0).max(spec.min_row_height);
        if row.header {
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
                if table.from_html {
                    for line in &mut out.lines[first_line..] {
                        line.html_table = true;
                    }
                }
            }
        }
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
    let height = y - origin_y;
    out.items.push(Item::Border {
        rect: Rect::new(origin_x, origin_y, total, height),
        color: colors.table_line,
        width: spec.border,
        radius: spec.radius,
        inside: true,
    });
    // 表格复制图标（纯图标、无文字）：移到表格右上边外侧，悬停显隐与底色由场景按瞬时 UiState 消费。
    // HTML 表格的块级源码按钮由 finish_block_chrome 在同一列正下方堆叠。
    {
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
            font: Font::ui(typo.code.pill_font),
            fill,
            hover_fill,
            ink,
            visible: ui.copied,
            payload: super::table::tsv(table, row_limit),
        });
    }
    if scroll {
        out.scrolls.push(ScrollRegion {
            rect: Rect::new(origin_x, origin_y, width, height),
            content_w: total,
        });
    }
    height
}

/// 任务标记 `[ ]`/`[x]` 在模型源码中的字节偏移（首行内最早出现者；对不上源码时为 `None`）。
fn task_marker_start(source: &str, range: std::ops::Range<usize>) -> Option<usize> {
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
fn task_label(item: &LayoutBlock) -> String {
    item.children
        .iter()
        .find_map(|child| {
            let text = child.plain_text();
            let text = text.trim();
            (!text.is_empty()).then(|| text.to_owned())
        })
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_list(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    ordered: bool,
    start: Option<u32>,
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
    let smart_caret = (ctx.options.mark_visibility == crate::typeset::types::MarkVisibility::Smart)
        .then(|| ctx.ui.of(out.id).caret)
        .flatten();
    let mut y = origin_y;
    for (item_index, item) in block.children.iter().enumerate() {
        if item_index > 0 {
            y += spec.item_gap;
        }
        let checked = match &item.family {
            LayoutFamily::ListItem { checked } => *checked,
            _ => None,
        };
        let mut item_env = env;
        item_env.list_depth = depth;
        if checked == Some(true) {
            item_env.task_done = true;
        }
        let marker_x = text_x - indent;
        let line_top = y;
        let head_revealed = smart_caret.as_ref().is_some_and(|caret| {
            caret.offset == 0
                && item
                    .children
                    .first()
                    .is_some_and(|child| caret.path == child.path)
        });
        let marker_baseline = || {
            let font = Font::ui(spec.marker_size);
            line_top + inline::baseline_in(&ctx.engine.font_metrics(font), typo.body.line_height)
        };
        let caption = ctx.style.colors.caption;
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
                color: if head_revealed {
                    caption
                } else {
                    ctx.style.colors.marker
                },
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
                start: task_marker_start(ctx.source, item.source.clone()),
                label: task_label(item),
            });
            if head_revealed {
                let font = Font::ui(spec.marker_size);
                out.items.push(Item::Text {
                    x: marker_x,
                    baseline_y: marker_baseline(),
                    text: if checked { "[x]" } else { "[ ]" }.to_owned(),
                    font,
                    color: caption,
                });
            } else {
                out.items.push(Item::Checkbox {
                    rect,
                    checked,
                    radius: 4.0 * z,
                    stroke: 1.0f32.max(z),
                    tick: 1.75 * z,
                    checked_fill: ctx.style.colors.link,
                    border: ctx.style.colors.task_border,
                });
            }
        } else if head_revealed {
            let font = Font::ui(spec.marker_size);
            out.items.push(Item::Text {
                x: text_x - spec.marker_offset,
                baseline_y: marker_baseline(),
                text: "-".to_owned(),
                font,
                color: caption,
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
            let (child_origin, child_width) = match &child.family {
                LayoutFamily::List { .. } => (origin_x, width),
                _ => (text_x, avail),
            };
            let h = super::layout::layout_block_into(
                ctx,
                out,
                child,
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
