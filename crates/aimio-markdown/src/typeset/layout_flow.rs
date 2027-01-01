//! L3 段落/HTML 展开分组排版（Phase-12 M3，自 `typeset/layout.rs` 拆出守单文件 600 行）。
//!
//! 统一分段策略：段落内连续图片（含徽标链/HTML 内联图）共用横向可换行图片流，
//! 可见文字/公式走 InlineFlow，段间 6z；HTML 块展开组按同对齐连续图片成流。

use crate::document::{BlockId, DocPos, PlacePath};
use crate::scene::{FontSpec as Font, Rect};
use crate::semantic::image::ImageNode;
use crate::semantic::source::{InlineSource, LayoutBlock, LayoutFamily};

use super::images::layout_image_row;
use super::inline::{self};
use super::inline_flat::{FlatInline, FlatNode, flatten_inlines};
use super::layout::{BlockEnv, BuiltBlock, Ctx, append_inline_at, layout_block_into, linear_color};
use super::math_inline;
use super::text::TextEngineExt;
use super::types::Item;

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
    let z = typo.z();
    let gap = 6.0 * z;
    let atoms = flatten_inlines(&block.inlines, ctx.ui);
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
    // 段落原文中的图片片段按出现顺序映射到图片槽（行内徽标/图片只读源码卡）。
    let paragraph_sources = ctx
        .source
        .get(block.source.clone())
        .map(super::source_scan::markdown_image_sources)
        .unwrap_or_default();
    let mut source_cursor = 0usize;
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
                let mut owned: Vec<ImageNode> = Vec::new();
                let mut anchors: Vec<Option<(DocPos, u32)>> = Vec::new();
                for atom in &group {
                    if let Some(image) = atom.image() {
                        let mut node = image.clone();
                        // 外层链接在混合/多徽标段落里挂在 FlatInline 上，补回图片节点供链接按钮识别。
                        if node.link.is_none()
                            && let Some(url) = &atom.link
                        {
                            node.link = Some(crate::semantic::LinkTarget::Url {
                                url: url.clone(),
                                title: None,
                            });
                        }
                        owned.push(node);
                        let anchor = source_anchor(out.id, &block.path, &atom.source).map(|pos| {
                            let next = inline_links.entry(pos.offset).or_insert(0);
                            let index = *next;
                            *next += 1;
                            (pos, index)
                        });
                        anchors.push(anchor);
                    }
                }
                let images: Vec<&ImageNode> = owned.iter().collect();
                let image_sources: Vec<Option<super::images::RowSource>> = (0..images.len())
                    .map(|_| {
                        let source = paragraph_sources.get(source_cursor).cloned();
                        source_cursor += 1;
                        source.map(|text| super::images::RowSource {
                            text,
                            offset: 0,
                            editable: false,
                        })
                    })
                    .collect();
                y += layout_image_row(
                    ctx,
                    out,
                    &images,
                    &anchors,
                    &image_sources,
                    align,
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

/// HTML 块展开：连续同对齐图片按统一图片流（不显题注），其余语义子块按 6z 间距竖排。
/// 编辑态始终按渲染外观显示；原始 HTML 默认折叠在内容下方（块级源码卡）。
pub(super) fn layout_html_group(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    blocks: &[LayoutBlock],
    group_source: Option<&str>,
    env: BlockEnv,
) -> f32 {
    let block_source = group_source.map(|_| super::layout::BlockSource);
    let typo = &ctx.style.typo;
    let z = typo.z();
    let gap = 6.0 * z;
    let image_gap = 8.0 * z;
    let mut y = 0.0;
    let mut first = true;
    let mut index = 0usize;
    while index < blocks.len() {
        let block = &blocks[index];
        if let LayoutFamily::ImageBlock(image) = &block.family {
            let align = block.align.unwrap_or(env.align);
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
            let tag_source = |block: &LayoutBlock| {
                block.image_tag.clone().map(|tag| super::images::RowSource {
                    text: tag,
                    offset: block.image_tag_offset.unwrap_or(0),
                    editable: true,
                })
            };
            let mut image_sources = vec![tag_source(block)];
            let mut next = index + 1;
            while next < blocks.len() {
                match &blocks[next].family {
                    LayoutFamily::ImageBlock(next_image)
                        if blocks[next].align.unwrap_or(env.align) == align =>
                    {
                        images.push(next_image);
                        anchors.push(html_anchor(&blocks[next]));
                        image_sources.push(tag_source(&blocks[next]));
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
                ctx,
                out,
                &images,
                &anchors,
                &image_sources,
                align,
                ctx.width,
                image_gap,
                true,
                0.0,
                y,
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
    // 渲染外观（所见即所得预览）不可落光标：模型映射只留给源码卡追加的 raw spans
    // 与 HTML 表格单元格文字（直接映射整块 raw，可原地编辑单元格文字）。
    let table_ranges: Vec<std::ops::Range<usize>> = out
        .lines
        .iter()
        .filter(|line| line.html_table)
        .map(|line| line.range.clone())
        .collect();
    for span in &mut out.spans {
        // 折行会把同一段文本切成跨多行的 span；逐行覆盖判断，不能因跨行整段退化 Synthetic。
        let mut at = span.range.start;
        let mut covered = true;
        while at < span.range.end {
            match table_ranges
                .iter()
                .find(|range| at >= range.start && at < range.end)
            {
                Some(range) => at = range.end.min(span.range.end),
                None => {
                    covered = false;
                    break;
                }
            }
        }
        if !covered {
            span.model = super::types::ModelMap::Synthetic;
        }
    }
    out.block_source = block_source;
    y
}

/// `[TOC]` 大纲列表块（Phase-30 M3）：按文档大纲逐条排版；条目为内部锚点链接（`#slug`），
/// 点击走现有链接通道（`resolve_link("#slug")` → `jump_to_anchor`）。
pub(super) fn layout_toc(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    entries: &[crate::heading::TocEntry],
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let typo = &ctx.style.typo;
    let colors = ctx.style.colors;
    let body = typo.body;
    let font = Font::ui(body.size);
    let line_h = body.line_height;
    let metrics = ctx.engine.font_metrics(font);
    let thickness = (body.size / 16.0).max(1.0);
    let indent_unit = body.size;
    let max_indent = (width * 0.5).max(0.0);
    let mut y = origin_y;
    for entry in entries {
        let indent = (entry.depth.saturating_sub(1) as f32 * indent_unit).min(max_indent);
        let x = origin_x + indent;
        let baseline = y + metrics.ascent;
        let text_w = ctx.engine.width(font, &entry.text).max(1.0);
        out.items.push(Item::Text {
            x,
            baseline_y: baseline,
            text: entry.text.clone(),
            font,
            color: colors.link,
        });
        out.items.push(Item::Link {
            rect: Rect::new(x, y, text_w, line_h),
            url: format!("#{}", entry.slug),
            label: entry.text.clone(),
            underline_y: baseline + (metrics.descent * 0.4).max(1.0) - y,
            thickness,
            color: colors.link,
        });
        y += line_h;
    }
    y - origin_y
}
