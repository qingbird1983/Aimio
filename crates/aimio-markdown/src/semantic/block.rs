//! L1 块级语义归一：`RichDoc` 块 + HTML 片段 → `SemanticDoc`（纯语义）与
//! `LayoutGroup`（带源偏移/模型路径/HTML 分组，供 L3 排版）。
//!
//! 顶层循环同时维护跨块 HTML 对齐状态栈（`<div align="center">` 开、`</div>` 闭），
//! 规则与旧预览 `preview/html/align.rs` 同源；`HtmlBlock` 经纯 HTML 解析拆为内部子块。

use crate::document::callout::{CalloutFold, CalloutKind, parse_head};
use crate::document::meta::{self, DocMeta, normalize_label};
use crate::document::{
    Align as DocAlign, Block as DocBlock, BlockKind, InlineObject, OBJECT_CHAR, PlacePath, RichDoc,
    RichText,
};

use super::html;
use super::image::{ImageNode, ImagePresentation, ImageSizing};
use super::inline::{InlineCtx, is_blank_text, normalize_inlines_sourced};
use super::source::{
    LayoutBlock, LayoutCell, LayoutFamily, LayoutGroup, LayoutRow, LayoutTable, SourcedInline,
};
use super::{Align, InlineNode, SemanticDoc};

/// 纯语义归一入口（M1 契约：`RichDoc + DocMeta → SemanticDoc`）。
pub fn normalize(doc: &RichDoc, meta: &DocMeta) -> SemanticDoc {
    let mut blocks = Vec::new();
    for group in normalize_layout(doc, meta, false) {
        for block in group.blocks {
            blocks.push(block.to_semantic());
        }
    }
    SemanticDoc { blocks }
}

/// 整篇布局投影（带跨块对齐继承与亮暗 `<picture>` 源选择）。
pub fn normalize_layout(doc: &RichDoc, meta: &DocMeta, dark: bool) -> Vec<LayoutGroup> {
    let mut stack = Vec::new();
    let mut groups = Vec::with_capacity(doc.blocks.len());
    for block in doc.blocks.iter() {
        let inherited = step_align(block, &mut stack);
        let mut group = normalize_group(block, meta, inherited, dark);
        fill_toc_entries(doc, &mut group);
        groups.push(group);
    }
    groups
}

/// 给 `[TOC]` 块填入整篇文档大纲条目（整篇投影与缓存单块路径共用的后处理）。
pub(crate) fn fill_toc_entries(doc: &RichDoc, group: &mut LayoutGroup) {
    if !group
        .blocks
        .iter()
        .any(|block| matches!(block.family, LayoutFamily::TableOfContents { .. }))
    {
        return;
    }
    let entries = crate::document::toc::doc_toc_entries(doc);
    for block in &mut group.blocks {
        if let LayoutFamily::TableOfContents { entries: slot } = &mut block.family {
            *slot = entries.clone();
        }
    }
}

/// 跨块 HTML 对齐栈步进（L1 唯一读取 `HtmlBlock.raw` 做对齐追踪的位置）。
pub fn step_align(block: &DocBlock, stack: &mut Vec<(String, Option<Align>)>) -> Option<Align> {
    if let BlockKind::HtmlBlock { raw } = &block.kind {
        html::track_align(raw, stack)
    } else {
        stack.iter().rev().find_map(|(_, align)| *align)
    }
}

/// 单个顶层块的布局投影（L3 缓存未命中时调用）。
pub fn normalize_group(
    block: &DocBlock,
    meta: &DocMeta,
    inherited: Option<Align>,
    dark: bool,
) -> LayoutGroup {
    let mut blocks = Vec::new();
    let (from_html, edit_source) = match &block.kind {
        BlockKind::HtmlBlock { raw } => (true, Some(raw.clone())),
        _ => (false, None),
    };
    let chain: &[u32] = &[];
    normalize_block_layout(block, meta, inherited, dark, chain, &mut blocks);
    LayoutGroup {
        id: block.id,
        from_html,
        source: block.source.clone(),
        edit_source,
        blocks,
    }
}

fn inline_ctx<'a>(meta: &'a DocMeta, presentation: ImagePresentation) -> InlineCtx<'a> {
    InlineCtx {
        definitions: &meta.definitions,
        footnotes: &meta.footnote_numbers,
        image_presentation: presentation,
    }
}

fn leaf_path(chain: &[u32], leaf: PlacePath) -> PlacePath {
    let mut path = leaf;
    for &index in chain.iter().rev() {
        path = PlacePath::child(index, path);
    }
    path
}

fn normalize_children(
    children: &[DocBlock],
    meta: &DocMeta,
    inherited: Option<Align>,
    dark: bool,
    chain: &[u32],
) -> Vec<LayoutBlock> {
    let mut out = Vec::new();
    for (index, child) in children.iter().enumerate() {
        let mut child_chain = chain.to_vec();
        child_chain.push(index as u32);
        normalize_block_layout(child, meta, inherited, dark, &child_chain, &mut out);
    }
    out
}

fn normalize_block_layout(
    block: &DocBlock,
    meta: &DocMeta,
    inherited: Option<Align>,
    dark: bool,
    chain: &[u32],
    out: &mut Vec<LayoutBlock>,
) {
    let ctx = inline_ctx(meta, ImagePresentation::Inline);
    let source = block.source.clone();
    let text_path = leaf_path(chain, PlacePath::Text);
    match &block.kind {
        BlockKind::Paragraph => {
            if crate::document::toc::is_toc_text(&block.text) {
                out.push(LayoutBlock::empty(
                    text_path,
                    LayoutFamily::TableOfContents {
                        entries: Vec::new(),
                    },
                    inherited,
                    source,
                ));
                return;
            }
            let inlines = normalize_inlines_sourced(&block.text, &ctx);
            out.extend(paragraph_blocks(inlines, inherited, text_path, source));
        }
        BlockKind::Heading { level } => {
            let mut laid = LayoutBlock::empty(
                text_path,
                LayoutFamily::Heading { level: *level },
                inherited,
                source,
            );
            laid.inlines = normalize_inlines_sourced(&block.text, &ctx);
            out.push(laid);
        }
        BlockKind::Blockquote { callout } => {
            let family = match callout {
                Some(head) => {
                    let (kind, fold, title) = parse_head(&head.raw).unwrap_or((
                        CalloutKind::Note,
                        CalloutFold::None,
                        Some(head.raw.trim().to_owned()),
                    ));
                    LayoutFamily::Callout { kind, title, fold }
                }
                None => LayoutFamily::Blockquote,
            };
            let mut laid = LayoutBlock::empty(text_path, family, inherited, source);
            laid.children = normalize_children(&block.children, meta, inherited, dark, chain);
            out.push(laid);
        }
        BlockKind::List { ordered, start } => {
            let mut laid = LayoutBlock::empty(
                text_path,
                LayoutFamily::List {
                    ordered: *ordered,
                    start: *start,
                },
                inherited,
                source,
            );
            laid.children = normalize_children(&block.children, meta, inherited, dark, chain);
            out.push(laid);
        }
        BlockKind::ListItem { checked } => {
            let mut laid = LayoutBlock::empty(
                text_path,
                LayoutFamily::ListItem { checked: *checked },
                inherited,
                source,
            );
            laid.children = normalize_children(&block.children, meta, inherited, dark, chain);
            out.push(laid);
        }
        BlockKind::CodeBlock { lang } => {
            let source_text = block.text.text.clone();
            let family = match lang {
                Some(lang) if lang.eq_ignore_ascii_case("mermaid") => LayoutFamily::Diagram {
                    kind: super::DiagramKind::Mermaid,
                    source: source_text,
                },
                _ => LayoutFamily::CodeBlock {
                    lang: lang.clone(),
                    source: source_text,
                },
            };
            out.push(LayoutBlock::empty(text_path, family, inherited, source));
        }
        BlockKind::Table {
            align,
            header,
            rows,
        } => {
            let table = normalize_gfm_table(align, header, rows, meta, chain);
            out.push(LayoutBlock::empty(
                text_path,
                LayoutFamily::Table(table),
                inherited,
                source,
            ));
        }
        BlockKind::MathBlock { tex } => {
            out.push(LayoutBlock::empty(
                text_path,
                LayoutFamily::MathBlock { tex: tex.clone() },
                inherited,
                source,
            ));
        }
        BlockKind::Image {
            source: image_source,
        } => {
            let family = image_block_family(image_source, meta);
            let mut laid = LayoutBlock::empty(text_path, family, inherited, source);
            laid.edit_source = Some(image_source.clone());
            out.push(laid);
        }
        BlockKind::HtmlBlock { raw } => {
            let mut blocks = super::html_bridge::html_blocks_to_layout(raw, inherited, dark);
            for laid in &mut blocks {
                laid.path = leaf_path(chain, PlacePath::Text);
            }
            // 空渲染 HTML 块（注释/空 div/纯 script）保持空块列表：布局层仍保留零高
            // 占位 `LaidBlock` 与块源码入口，不插入额外语义块打乱对齐投影。
            out.extend(blocks);
        }
        BlockKind::ThematicBreak => {
            out.push(LayoutBlock::empty(
                text_path,
                LayoutFamily::ThematicBreak,
                inherited,
                source,
            ));
        }
        BlockKind::FootnoteDefinition { identifier, label } => {
            let mut laid = LayoutBlock::empty(
                text_path,
                LayoutFamily::FootnoteDef {
                    identifier: identifier.clone(),
                    label: label.clone(),
                    number: meta.footnote_numbers.get(identifier).copied(),
                },
                inherited,
                source,
            );
            laid.children = normalize_children(&block.children, meta, inherited, dark, chain);
            out.push(laid);
        }
        BlockKind::Frontmatter { raw } => {
            out.push(LayoutBlock::empty(
                text_path,
                LayoutFamily::Frontmatter { raw: raw.clone() },
                inherited,
                source,
            ));
        }
        BlockKind::Definition { raw } => {
            out.push(LayoutBlock::empty(
                text_path,
                LayoutFamily::Definition { raw: raw.clone() },
                inherited,
                source,
            ));
        }
        BlockKind::Raw { raw } => {
            out.push(LayoutBlock::empty(
                text_path,
                LayoutFamily::RawFallback { raw: raw.clone() },
                inherited,
                source,
            ));
        }
    }
}

pub(super) fn paragraph_blocks(
    mut inlines: Vec<SourcedInline>,
    align: Option<Align>,
    path: PlacePath,
    source: std::ops::Range<usize>,
) -> Vec<LayoutBlock> {
    // 段落首尾只裁掉含换行的空白边界；尾随空格保留供统一光标/映射定位。
    let edge_blank = |node: &super::source::SourcedInline| {
        is_blank_text(&node.node)
            && matches!(
                &node.node,
                InlineNode::Text { text, .. } if text.contains('\n') || text.contains('\r')
            )
    };
    while inlines.first().is_some_and(edge_blank) {
        inlines.remove(0);
    }
    while inlines.last().is_some_and(edge_blank) {
        inlines.pop();
    }
    if inlines.is_empty() {
        let laid = LayoutBlock::empty(path, LayoutFamily::EmptyParagraph, align, source);
        return vec![laid];
    }
    if inlines.len() == 1 && matches!(inlines[0].node, InlineNode::Image(_)) {
        let anchor = match &inlines[0].source {
            crate::semantic::source::InlineSource::Anchor(offset) => Some(*offset),
            _ => None,
        };
        let InlineNode::Image(mut image) = inlines.remove(0).node else {
            unreachable!();
        };
        image.presentation = ImagePresentation::Block;
        let mut laid = LayoutBlock::empty(path, LayoutFamily::ImageBlock(image), align, source);
        laid.object_anchor = anchor;
        return vec![laid];
    }
    derive_badge_chains(&mut inlines);
    let mut laid = LayoutBlock::empty(path, LayoutFamily::Paragraph, align, source);
    laid.inlines = inlines;
    vec![laid]
}

fn derive_badge_chains(inlines: &mut [SourcedInline]) {
    let is_gap =
        |node: &InlineNode| is_blank_text(node) || matches!(node, InlineNode::Break { .. });
    let mut index = 0;
    while index < inlines.len() {
        if !matches!(inlines[index].node, InlineNode::Image(_)) {
            index += 1;
            continue;
        }
        let start = index;
        let mut end = index + 1;
        while end < inlines.len() {
            if matches!(inlines[end].node, InlineNode::Image(_)) {
                end += 1;
                continue;
            }
            if is_gap(&inlines[end].node) {
                let mut next = end + 1;
                while next < inlines.len() && is_gap(&inlines[next].node) {
                    next += 1;
                }
                if next < inlines.len() && matches!(inlines[next].node, InlineNode::Image(_)) {
                    end = next;
                    continue;
                }
            }
            break;
        }
        let images = inlines[start..end]
            .iter()
            .filter(|node| matches!(node.node, InlineNode::Image(_)))
            .count();
        if images >= 2 {
            for node in &mut inlines[start..end] {
                if let InlineNode::Image(image) = &mut node.node {
                    image.presentation = ImagePresentation::BadgeChain;
                }
            }
            index = end;
        } else {
            index = start + 1;
        }
    }
}

fn normalize_gfm_table(
    align: &[DocAlign],
    header: &[RichText],
    rows: &[Vec<RichText>],
    meta: &DocMeta,
    chain: &[u32],
) -> LayoutTable {
    let ctx = inline_ctx(meta, ImagePresentation::TableCell);
    let cols = header.len();
    let cell_index = |row: usize, column: usize| -> u32 { (row * cols + column) as u32 };
    let mut table_rows = Vec::with_capacity(rows.len() + 1);
    let header_cells = header
        .iter()
        .enumerate()
        .map(|(column, rich)| LayoutCell {
            path: leaf_path(chain, PlacePath::Cell(cell_index(0, column))),
            inlines: normalize_inlines_sourced(rich, &ctx),
            width: None,
            align: align.get(column).copied().and_then(doc_align),
            image_ordinals: Vec::new(),
            image_tags: Vec::new(),
        })
        .collect();
    table_rows.push(LayoutRow {
        header: true,
        cells: header_cells,
    });
    for (row_offset, row) in rows.iter().enumerate() {
        let cells = row
            .iter()
            .enumerate()
            .map(|(column, rich)| LayoutCell {
                path: leaf_path(chain, PlacePath::Cell(cell_index(row_offset + 1, column))),
                inlines: normalize_inlines_sourced(rich, &ctx),
                width: None,
                align: align.get(column).copied().and_then(doc_align),
                image_ordinals: Vec::new(),
                image_tags: Vec::new(),
            })
            .collect();
        table_rows.push(LayoutRow {
            header: false,
            cells,
        });
    }
    LayoutTable {
        rows: table_rows,
        from_html: false,
    }
}

fn doc_align(align: DocAlign) -> Option<Align> {
    match align {
        DocAlign::None => None,
        DocAlign::Left => Some(Align::Left),
        DocAlign::Right => Some(Align::Right),
        DocAlign::Center => Some(Align::Center),
    }
}

fn image_block_family(source: &str, meta: &DocMeta) -> LayoutFamily {
    if let Some(image) = meta::image_source_meta(source, &meta.definitions) {
        let node = ImageNode::pending(
            &image.url,
            &image.alt,
            image.title,
            ImagePresentation::Block,
            ImageSizing::Natural,
            None,
        );
        return LayoutFamily::ImageBlock(node);
    }
    if let Some((identifier, alt)) = unresolved_image_ref(source) {
        return LayoutFamily::ImageBlock(ImageNode::unresolved_ref(
            &identifier,
            &alt,
            ImagePresentation::Block,
        ));
    }
    LayoutFamily::RawFallback {
        raw: source.to_owned(),
    }
}

fn unresolved_image_ref(source: &str) -> Option<(String, String)> {
    let trimmed = source.trim();
    let rest = trimmed.strip_prefix("![")?;
    let (alt, after) = rest.split_once(']')?;
    let remaining = after.strip_prefix('[')?;
    let (label, _) = remaining.split_once(']')?;
    let identifier = if label.trim().is_empty() { alt } else { label };
    Some((normalize_label(identifier), alt.to_owned()))
}

/// 诊断/估算辅助：某块是否是独占单图段落（L1 唯一读取 `OBJECT_CHAR` 形状的位置）。
pub fn is_single_image_paragraph(block: &DocBlock) -> bool {
    matches!(block.kind, BlockKind::Paragraph)
        && block.text.text.chars().count() == 1
        && block.text.text.starts_with(OBJECT_CHAR)
        && block.text.runs.iter().any(|run| {
            matches!(
                run.marks.inline,
                Some(InlineObject::Image { .. } | InlineObject::ImageRef { .. })
            )
        })
}

/// 诊断/估算辅助：HTML 块原始片段是否含图片标签（避免 L3 直接检查 raw 字符串）。
pub fn html_block_has_image(raw: &str) -> bool {
    raw.contains("<img") || raw.contains("<picture")
}
