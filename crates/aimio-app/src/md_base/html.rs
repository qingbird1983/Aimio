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
    let mut index = 0usize;
    while index < blocks.len() {
        let block = &blocks[index];
        if let HtmlBlock::Image(image) = block {
            // 连续同对齐图片按流式换行排布（预览 `render_images` 的 flow 口径）。
            let align = image.align;
            let mut end = index + 1;
            while end < blocks.len() {
                match &blocks[end] {
                    HtmlBlock::Image(next) if next.align == align => end += 1,
                    _ => break,
                }
            }
            if !first {
                y += gap;
            }
            first = false;
            y += layout_image_flow(ctx, out, &blocks[index..end], align, origin_x, y, width);
            index = end;
            continue;
        }
        index += 1;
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
                super::html_table::layout_html_table(ctx, out, chain, table, origin_x, y, width)
            }
            HtmlBlock::Image(_) => unreachable!("image blocks are grouped above"),
        };
        y += height;
    }
    y - origin_y
}

/// 段落是否含 HTML 内联图片（`<img>`/`<picture>` 等解析出图片块的 raw 片段）。
pub(super) fn has_inline_html_image(rich: &aimio_richtext::RichText, ctx: &Ctx<'_>) -> bool {
    let dark = ctx.style.colors.is_dark;
    let mut cache = ctx.html.borrow_mut();
    rich.runs.iter().any(|run| {
        let Some(aimio_richtext::InlineObject::RawHtml { raw }) = &run.marks.inline else {
            return false;
        };
        crate::preview::html::html_blocks(raw, dark, &mut cache)
            .iter()
            .any(|block| matches!(block, HtmlBlock::Image(_)))
    })
}

/// 含 HTML 内联图片的段落：Markdown 富文本片段与图片按顺序堆叠，连续图片流式一行。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_mixed_paragraph(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    rich: &aimio_richtext::RichText,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: super::layout::BlockEnv,
) -> f32 {
    use crate::preview::html::{HtmlAlign, HtmlImageSpec};
    use aimio_richtext::InlineObject;

    enum Part {
        Text(std::ops::Range<usize>),
        Images(Vec<HtmlBlock>),
    }
    let len = rich.text.len();
    let dark = ctx.style.colors.is_dark;
    let mut parts: Vec<Part> = Vec::new();
    let mut pending: Vec<HtmlBlock> = Vec::new();
    let mut text_from = 0usize;
    let flush_images = |parts: &mut Vec<Part>, pending: &mut Vec<HtmlBlock>| {
        if !pending.is_empty() {
            parts.push(Part::Images(std::mem::take(pending)));
        }
    };
    for run in &rich.runs {
        let Some(object) = &run.marks.inline else {
            continue;
        };
        let start = run.range.start.min(len);
        let end = run.range.end.min(len);
        let mut images: Vec<HtmlImageSpec> = Vec::new();
        match object {
            InlineObject::Image { url, alt, .. } => images.push(HtmlImageSpec {
                src: url.clone(),
                alt: alt.clone(),
                width: None,
                align: HtmlAlign::Center,
            }),
            InlineObject::ImageRef {
                identifier, alt, ..
            } => {
                if let Some(url) = ctx
                    .meta
                    .definitions
                    .get(&aimio_richtext::meta::normalize_label(identifier))
                {
                    images.push(HtmlImageSpec {
                        src: url.clone(),
                        alt: alt.clone(),
                        width: None,
                        align: HtmlAlign::Center,
                    });
                }
            }
            InlineObject::RawHtml { raw } => {
                let blocks = {
                    let mut cache = ctx.html.borrow_mut();
                    crate::preview::html::html_blocks(raw, dark, &mut cache)
                };
                images.extend(blocks.iter().filter_map(|block| match block {
                    HtmlBlock::Image(spec) => Some(spec.clone()),
                    _ => None,
                }));
            }
            _ => {}
        }
        if images.is_empty() {
            continue;
        }
        let before = text_from.min(start)..start;
        if super::images::has_visible_text(rich, before.clone()) {
            flush_images(&mut parts, &mut pending);
            parts.push(Part::Text(before));
        }
        pending.extend(images.into_iter().map(HtmlBlock::Image));
        text_from = end;
    }
    if text_from < len && super::images::has_visible_text(rich, text_from..len) {
        flush_images(&mut parts, &mut pending);
        parts.push(Part::Text(text_from..len));
    }
    flush_images(&mut parts, &mut pending);

    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let gap = 6.0 * z;
    let mut y = origin_y;
    let mut first = true;
    for part in parts {
        match part {
            Part::Text(range) => {
                if range.start >= range.end {
                    continue;
                }
                let piece = super::images::slice_rich(rich, range);
                if piece.text.trim().is_empty() {
                    continue;
                }
                if !first {
                    y += gap;
                }
                first = false;
                let laid = super::layout::append_inline(
                    ctx,
                    out,
                    chain,
                    &piece,
                    Font::ui(typo.body.size),
                    typo.body.size,
                    super::layout::linear_color(ctx, env),
                    typo.body.line_height,
                    origin_x,
                    y,
                    width,
                    env.task_done,
                    super::layout::align_from_cpui(env.align),
                );
                y += laid.height;
            }
            Part::Images(blocks) => {
                if !first {
                    y += gap;
                }
                first = false;
                let align = blocks
                    .first()
                    .and_then(|block| match block {
                        HtmlBlock::Image(spec) => Some(spec.align),
                        _ => None,
                    })
                    .unwrap_or(HtmlAlign::Center);
                y += layout_image_flow(ctx, out, &blocks, align, origin_x, y, width);
            }
        }
    }
    y - origin_y
}

/// 连续同对齐 HTML 图片的流式排布（换行 + 行内垂直居中 + 行对齐）。
pub(super) fn layout_image_flow(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    blocks: &[HtmlBlock],
    align: HtmlAlign,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let gap = 8.0 * z;
    let still_z = if ctx.style.still { z } else { 1.0 };
    enum FlowItem {
        Image {
            content: std::rc::Rc<crate::preview::md_image::ImageContent>,
            w: f32,
            h: f32,
            radius: f32,
            alt: String,
            source: Option<std::path::PathBuf>,
        },
        Missing {
            text: String,
            w: f32,
            h: f32,
        },
    }
    let mut items: Vec<FlowItem> = Vec::with_capacity(blocks.len());
    for block in blocks {
        let HtmlBlock::Image(image) = block else {
            continue;
        };
        let max_width = match image.width {
            Some(HtmlWidthSpec::Px(px)) => Some((px * still_z).min(width)),
            Some(HtmlWidthSpec::Pct(fraction)) => Some((width * fraction).min(width)),
            None => None,
        };
        match super::images::load_html_image(ctx, &image.src, width, max_width) {
            Some((content, display, radius, source)) => items.push(FlowItem::Image {
                content,
                w: display.0,
                h: display.1,
                radius,
                alt: image.alt.clone(),
                source,
            }),
            None => {
                let font = Font::ui(typo.body.size);
                let w = ctx.fonts.measure(font, &image.alt).min(width).max(1.0);
                items.push(FlowItem::Missing {
                    text: image.alt.clone(),
                    w,
                    h: typo.body.line_height,
                });
            }
        }
    }
    if items.is_empty() {
        return 0.0;
    }
    // 换行：与 cpui flex-wrap 同口径（used + gap + w > width + 0.5 才换行）。
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    let mut used = 0.0f32;
    for (index, item) in items.iter().enumerate() {
        let w = match item {
            FlowItem::Image { w, .. } | FlowItem::Missing { w, .. } => *w,
        };
        if index > start && used + gap + w > width + 0.5 {
            lines.push((start, index));
            start = index;
            used = 0.0;
        }
        used += if index == start { w } else { gap + w };
    }
    lines.push((start, items.len()));
    let mut y = origin_y;
    for (line_index, (from, to)) in lines.iter().enumerate() {
        if line_index > 0 {
            y += gap;
        }
        let mut row_w = 0.0f32;
        let mut row_h = 0.0f32;
        for (offset, item) in items[*from..*to].iter().enumerate() {
            let (w, h) = match item {
                FlowItem::Image { w, h, .. } | FlowItem::Missing { w, h, .. } => (*w, *h),
            };
            if offset > 0 {
                row_w += gap;
            }
            row_w += w;
            row_h = row_h.max(h);
        }
        let free = (width - row_w).max(0.0);
        let x_start = match align {
            HtmlAlign::Center => free * 0.5,
            HtmlAlign::Right => free,
            HtmlAlign::Left => 0.0,
        };
        let mut x = origin_x + x_start;
        for item in &items[*from..*to] {
            match item {
                FlowItem::Image {
                    content,
                    w,
                    h,
                    radius,
                    alt,
                    source,
                } => {
                    out.items.push(super::types::Item::Image {
                        content: content.clone(),
                        rect: Rect::new(x, y + (row_h - h) * 0.5, *w, *h),
                        radius: *radius,
                        alt: alt.clone(),
                        source: source.clone(),
                    });
                    x += *w + gap;
                }
                FlowItem::Missing { text, w, h } => {
                    let font = Font::ui(typo.body.size);
                    let top = y + (row_h - h) * 0.5;
                    out.items.push(super::types::Item::Text {
                        x,
                        baseline_y: top
                            + inline::baseline_in(&ctx.fonts.metrics(font), typo.body.line_height),
                        text: text.clone(),
                        font,
                        color: ctx.style.colors.caption,
                    });
                    x += *w + gap;
                }
            }
        }
        y += row_h;
    }
    y - origin_y
}

pub(super) fn map_align(align: HtmlAlign) -> Align {
    match align {
        HtmlAlign::Left => Align::Left,
        HtmlAlign::Center => Align::Center,
        HtmlAlign::Right => Align::Right,
    }
}

pub(super) fn marks(pieces: &[HtmlPiece]) -> Vec<(String, PieceMark)> {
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
pub(super) fn layout_pieces(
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
    out.push_inline(ctx.fonts, origin_x, origin_y, &laid);
    laid
}
