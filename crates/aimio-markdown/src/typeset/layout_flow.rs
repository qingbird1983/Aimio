//! L3 段落/HTML 展开分组排版（Phase-12 M3，自 `typeset/layout.rs` 拆出守单文件 600 行）。
//!
//! 统一分段策略：段落内连续图片（含徽标链/HTML 内联图）共用横向可换行图片流，
//! 可见文字/公式走 InlineFlow，段间 6z；HTML 块展开组按同对齐连续图片成流。

use crate::document::{BlockId, DocPos, PlacePath};
use crate::scene::{Align, FontSpec as Font, Rect};
use crate::semantic::image::ImageNode;
use crate::semantic::source::{InlineSource, LayoutBlock, LayoutFamily};

use super::images::layout_image_row;
use super::inline::{self};
use super::inline_flat::{FlatInline, FlatNode, flatten_inlines};
use super::layout::{BlockEnv, BuiltBlock, Ctx, append_inline_at, layout_block_into, linear_color};
use super::math_inline;

enum ParagraphSegment {
    Text(Vec<FlatInline>),
    Images(Vec<FlatInline>),
}

/// 行内图片原子 → 模型对象锚点（`InlineSource::Anchor` 为对象 run 起点偏移）。
fn source_anchor(block: BlockId, path: &PlacePath, source: &InlineSource) -> Option<DocPos> {
    match source {
        InlineSource::Anchor(offset) => Some(DocPos {
            block,
            path: path.clone(),
            offset: *offset,
        }),
        _ => None,
    }
}

/// 段落分段（唯一分组实现）：连续图片（忽略空白/软换行/非图原子）成一组，可见文字/公式才打断。
fn split_paragraph_segments(atoms: &[FlatInline]) -> Vec<ParagraphSegment> {
    let mut segments = Vec::new();
    let mut images: Vec<FlatInline> = Vec::new();
    let mut text_buf: Vec<FlatInline> = Vec::new();
    let flush_images = |segments: &mut Vec<ParagraphSegment>, images: &mut Vec<FlatInline>| {
        if !images.is_empty() {
            segments.push(ParagraphSegment::Images(std::mem::take(images)));
        }
    };
    let text_has_visible = |part: &[FlatInline]| part.iter().any(FlatInline::is_visible);
    for atom in atoms {
        if atom.is_image() {
            if !text_buf.is_empty() && text_has_visible(&text_buf) {
                flush_images(&mut segments, &mut images);
                segments.push(ParagraphSegment::Text(std::mem::take(&mut text_buf)));
            } else {
                text_buf.clear();
            }
            images.push(atom.clone());
        } else {
            if atom.is_visible() && !images.is_empty() {
                flush_images(&mut segments, &mut images);
            }
            text_buf.push(atom.clone());
        }
    }
    if !text_buf.is_empty() && text_has_visible(&text_buf) {
        flush_images(&mut segments, &mut images);
        segments.push(ParagraphSegment::Text(text_buf));
    } else if !images.is_empty() {
        flush_images(&mut segments, &mut images);
    }
    segments
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_paragraph(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let gap = 6.0 * z;
    let atoms = flatten_inlines(&block.inlines);
    if atoms.is_empty() {
        return typo.body.line_height;
    }
    if atoms
        .iter()
        .all(|atom| matches!(atom.node, FlatNode::Break))
    {
        return 4.0 * z;
    }
    let align = block.align.unwrap_or(env.align);
    let size = if inline::has_inline_math(&atoms) {
        typo.math.inline_size
    } else {
        typo.body.size
    };
    let line_h = typo.body.line_height;
    let color = linear_color(ctx, env);
    let mut y = origin_y;
    let mut first = true;
    // 同一 RawHtml run 内多张 `<img>` 共享锚点：按出现顺序分配图序（Markdown 图各自独立 run，图序恒 0）。
    let mut inline_links: std::collections::HashMap<usize, u32> = std::collections::HashMap::new();
    for segment in split_paragraph_segments(&atoms) {
        match segment {
            ParagraphSegment::Text(part) => {
                if !first {
                    y += gap;
                }
                first = false;
                let items_before = out.items.len();
                let laid = append_inline_at(
                    ctx,
                    out,
                    &block.path,
                    &part,
                    Font::ui(size),
                    size,
                    color,
                    line_h,
                    origin_x,
                    y,
                    width,
                    env.task_done,
                    align,
                );
                if inline::has_inline_math(&part) {
                    math_inline::paragraph_fallback_a11y(
                        ctx,
                        out,
                        items_before,
                        block,
                        &part,
                        Rect::new(origin_x, y, width, laid.height),
                    );
                }
                y += laid.height;
            }
            ParagraphSegment::Images(group) => {
                if !first {
                    y += gap;
                }
                first = false;
                let mut images: Vec<&ImageNode> = Vec::new();
                let mut anchors: Vec<Option<(DocPos, u32)>> = Vec::new();
                for atom in &group {
                    if let Some(image) = atom.image() {
                        images.push(image);
                        let anchor = source_anchor(out.id, &block.path, &atom.source).map(|pos| {
                            let next = inline_links.entry(pos.offset).or_insert(0);
                            let index = *next;
                            *next += 1;
                            (pos, index)
                        });
                        anchors.push(anchor);
                    }
                }
                let flow_align = block.align.unwrap_or(Align::Center);
                y += layout_image_row(
                    ctx,
                    out,
                    &images,
                    &anchors,
                    flow_align,
                    width,
                    8.0 * z,
                    true,
                    origin_x,
                    y,
                );
            }
        }
    }
    y - origin_y
}

/// HTML 展开块组是否含图片（独占图片块、行内图片或表格单元图片）——图片类编辑另开版，
/// 编辑态保持图片渲染不退化源码。
fn html_blocks_have_image(blocks: &[LayoutBlock]) -> bool {
    let inline_image = |inlines: &[crate::semantic::SourcedInline]| {
        inlines
            .iter()
            .any(|inline| matches!(&inline.node, crate::semantic::InlineNode::Image(_)))
    };
    blocks.iter().any(|block| match &block.family {
        LayoutFamily::ImageBlock(_) => true,
        LayoutFamily::Table(table) => table
            .rows
            .iter()
            .any(|row| row.cells.iter().any(|cell| inline_image(&cell.inlines))),
        _ => inline_image(&block.inlines),
    })
}

/// HTML 块展开：连续同对齐图片按统一图片流（不显题注），其余语义子块按 6z 间距竖排。
pub(super) fn layout_html_group(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    blocks: &[LayoutBlock],
    env: BlockEnv,
) -> f32 {
    // 编辑态纯文本 HTML 块显示源码框（保留原文可编辑，不展开子块）；含图片的 HTML 块保持
    // 原图片渲染（图片类编辑另开版，不退化源码）。智能标记模式下平时按渲染外观，仅光标
    // 落入该 HTML 块（点击渲染态由覆盖层把光标放到块首）时显示源码框。
    if ctx.options.editing
        && !html_blocks_have_image(blocks)
        && (ctx.options.mark_visibility != super::types::MarkVisibility::Smart
            || ctx.ui.of(out.id).caret.is_some())
        && let Some((path, source)) = blocks
            .first()
            .and_then(|block| Some((block.path.clone(), block.edit_source.clone()?)))
    {
        return super::source_box::layout_editable_source(
            ctx, out, &path, &source, 0.0, 0.0, ctx.width,
        );
    }
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let gap = 6.0 * z;
    let image_gap = 8.0 * z;
    let mut y = 0.0;
    let mut first = true;
    let mut index = 0usize;
    while index < blocks.len() {
        let block = &blocks[index];
        if let LayoutFamily::ImageBlock(image) = &block.family {
            let align = block.align.unwrap_or(Align::Center);
            let html_anchor = |block: &LayoutBlock| {
                block.object_anchor.map(|ordinal| {
                    (
                        crate::document::DocPos {
                            block: out.id,
                            path: crate::document::PlacePath::Text,
                            offset: 0,
                        },
                        ordinal as u32,
                    )
                })
            };
            let mut images: Vec<&ImageNode> = vec![image];
            let mut anchors: Vec<Option<(crate::document::DocPos, u32)>> = vec![html_anchor(block)];
            let mut next = index + 1;
            while next < blocks.len() {
                match &blocks[next].family {
                    LayoutFamily::ImageBlock(next_image)
                        if blocks[next].align.unwrap_or(Align::Center) == align =>
                    {
                        images.push(next_image);
                        anchors.push(html_anchor(&blocks[next]));
                        next += 1;
                    }
                    _ => break,
                }
            }
            if !first {
                y += gap;
            }
            first = false;
            y += layout_image_row(
                ctx, out, &images, &anchors, align, ctx.width, image_gap, true, 0.0, y,
            );
            index = next;
            continue;
        }
        index += 1;
        if !first {
            y += gap;
        }
        first = false;
        let height = layout_block_into(ctx, out, block, 0.0, y, ctx.width, env);
        y += height;
    }
    y
}
