//! L1 块级语义归一：`RichDoc` 块 + HTML 片段 → `SemanticBlock` 列表。
//!
//! 顶层循环同时维护跨块 HTML 对齐状态栈（`<div align="center">` 开、`</div>` 闭），
//! 规则与旧预览 `preview/html/align.rs` 同源；`HtmlBlock` 经纯 HTML 解析拆为内部子块。

use crate::document::callout::{CalloutKind, parse_head};
use crate::document::meta::{self, DocMeta, normalize_label};
use crate::document::{Align as DocAlign, Block as DocBlock, BlockKind, RichDoc, RichText};

use super::html::{self, Block as HtmlBlock, HtmlTable, ImageSpec as HtmlImageSpec, Piece};
use super::image::{ImageNode, ImagePresentation, ImageSizing};
use super::inline::{InlineCtx, is_blank_text, normalize_inlines, push_inline};
use super::{
    Align, BlockFamily, DiagramKind, InlineNode, LinkTarget, SemanticBlock, SemanticDoc, TableCell,
    TableData, TableRow, TextStyle,
};

pub(super) fn normalize(doc: &RichDoc, meta: &DocMeta) -> SemanticDoc {
    let mut blocks = Vec::new();
    let mut align_stack = Vec::new();
    let mut inherited: Option<Align> = None;
    for block in &doc.blocks {
        if let BlockKind::HtmlBlock { raw } = &block.kind {
            inherited = html::track_align(raw, &mut align_stack);
        }
        normalize_block(block, meta, inherited, &mut blocks);
    }
    SemanticDoc { blocks }
}

fn inline_ctx<'a>(meta: &'a DocMeta, presentation: ImagePresentation) -> InlineCtx<'a> {
    InlineCtx {
        definitions: &meta.definitions,
        footnotes: &meta.footnote_numbers,
        image_presentation: presentation,
    }
}

fn normalize_children(
    children: &[DocBlock],
    meta: &DocMeta,
    inherited: Option<Align>,
) -> Vec<SemanticBlock> {
    let mut out = Vec::new();
    for child in children {
        normalize_block(child, meta, inherited, &mut out);
    }
    out
}

fn normalize_block(
    block: &DocBlock,
    meta: &DocMeta,
    inherited: Option<Align>,
    out: &mut Vec<SemanticBlock>,
) {
    let ctx = inline_ctx(meta, ImagePresentation::Inline);
    match &block.kind {
        BlockKind::Paragraph => {
            let inlines = normalize_inlines(&block.text, &ctx);
            out.push(paragraph_block(inlines, inherited));
        }
        BlockKind::Heading { level } => {
            let mut semantic = SemanticBlock::new(BlockFamily::Heading { level: *level });
            semantic.align = inherited;
            semantic.inlines = normalize_inlines(&block.text, &ctx);
            out.push(semantic);
        }
        BlockKind::Blockquote { callout } => {
            let family = match callout {
                Some(head) => {
                    let (kind, title) = parse_head(&head.raw).unwrap_or((CalloutKind::Note, None));
                    BlockFamily::Callout { kind, title }
                }
                None => BlockFamily::Blockquote,
            };
            let mut semantic = SemanticBlock::new(family);
            semantic.align = inherited;
            semantic.children = normalize_children(&block.children, meta, inherited);
            out.push(semantic);
        }
        BlockKind::List { ordered, start } => {
            let mut semantic = SemanticBlock::new(BlockFamily::List {
                ordered: *ordered,
                start: *start,
            });
            semantic.align = inherited;
            semantic.children = normalize_children(&block.children, meta, inherited);
            out.push(semantic);
        }
        BlockKind::ListItem { checked } => {
            let mut semantic = SemanticBlock::new(BlockFamily::ListItem { checked: *checked });
            semantic.align = inherited;
            semantic.children = normalize_children(&block.children, meta, inherited);
            out.push(semantic);
        }
        BlockKind::CodeBlock { lang } => {
            let source = block.text.text.clone();
            let family = match lang {
                Some(lang) if lang.eq_ignore_ascii_case("mermaid") => BlockFamily::Diagram {
                    kind: DiagramKind::Mermaid,
                    source,
                },
                _ => BlockFamily::CodeBlock {
                    lang: lang.clone(),
                    source,
                },
            };
            let mut semantic = SemanticBlock::new(family);
            semantic.align = inherited;
            out.push(semantic);
        }
        BlockKind::Table {
            align,
            header,
            rows,
        } => {
            let data = normalize_gfm_table(align, header, rows, meta);
            let mut semantic = SemanticBlock::new(BlockFamily::Table(data));
            semantic.align = inherited;
            out.push(semantic);
        }
        BlockKind::MathBlock { tex } => {
            let mut semantic = SemanticBlock::new(BlockFamily::MathBlock { tex: tex.clone() });
            semantic.align = inherited;
            out.push(semantic);
        }
        BlockKind::Image { source } => {
            let mut semantic = SemanticBlock::new(image_block_family(source, meta));
            semantic.align = inherited;
            out.push(semantic);
        }
        BlockKind::HtmlBlock { raw } => {
            let mut blocks = html_blocks_to_semantic(raw, inherited);
            out.append(&mut blocks);
        }
        BlockKind::ThematicBreak => {
            let mut semantic = SemanticBlock::new(BlockFamily::ThematicBreak);
            semantic.align = inherited;
            out.push(semantic);
        }
        BlockKind::FootnoteDefinition { identifier, label } => {
            let mut semantic = SemanticBlock::new(BlockFamily::FootnoteDef {
                identifier: identifier.clone(),
                label: label.clone(),
                number: meta.footnote_numbers.get(identifier).copied(),
            });
            semantic.align = inherited;
            semantic.children = normalize_children(&block.children, meta, inherited);
            out.push(semantic);
        }
        BlockKind::Frontmatter { raw } => {
            out.push(SemanticBlock::new(BlockFamily::Frontmatter {
                raw: raw.clone(),
            }));
        }
        BlockKind::Definition { raw } => {
            out.push(SemanticBlock::new(BlockFamily::Definition {
                raw: raw.clone(),
            }));
        }
        BlockKind::Raw { raw } => {
            out.push(SemanticBlock::new(BlockFamily::RawFallback {
                raw: raw.clone(),
            }));
        }
    }
}

/// 段落归一：修剪首尾空白文本；单图独占段落 → `ImageBlock`；连续图片组 → `BadgeChain`；
/// 空段落 → `EmptyParagraph`；其余 `Paragraph`。
fn paragraph_block(mut inlines: Vec<InlineNode>, align: Option<Align>) -> SemanticBlock {
    while inlines.first().is_some_and(is_blank_text) {
        inlines.remove(0);
    }
    while inlines.last().is_some_and(is_blank_text) {
        inlines.pop();
    }
    if inlines.is_empty() {
        let mut semantic = SemanticBlock::new(BlockFamily::EmptyParagraph);
        semantic.align = align;
        return semantic;
    }
    if inlines.len() == 1 && matches!(inlines[0], InlineNode::Image(_)) {
        let InlineNode::Image(mut image) = inlines.remove(0) else {
            unreachable!();
        };
        image.presentation = ImagePresentation::Block;
        let mut semantic = SemanticBlock::new(BlockFamily::ImageBlock(image));
        semantic.align = align;
        return semantic;
    }
    derive_badge_chains(&mut inlines);
    let mut semantic = SemanticBlock::new(BlockFamily::Paragraph);
    semantic.align = align;
    semantic.inlines = inlines;
    semantic
}

fn derive_badge_chains(inlines: &mut [InlineNode]) {
    let is_gap =
        |node: &InlineNode| is_blank_text(node) || matches!(node, InlineNode::Break { .. });
    let mut index = 0;
    while index < inlines.len() {
        if !matches!(inlines[index], InlineNode::Image(_)) {
            index += 1;
            continue;
        }
        let start = index;
        let mut end = index + 1;
        while end < inlines.len() {
            if matches!(inlines[end], InlineNode::Image(_)) {
                end += 1;
                continue;
            }
            if is_gap(&inlines[end]) {
                let mut next = end + 1;
                while next < inlines.len() && is_gap(&inlines[next]) {
                    next += 1;
                }
                if next < inlines.len() && matches!(inlines[next], InlineNode::Image(_)) {
                    end = next;
                    continue;
                }
            }
            break;
        }
        let images = inlines[start..end]
            .iter()
            .filter(|node| matches!(node, InlineNode::Image(_)))
            .count();
        if images >= 2 {
            for node in &mut inlines[start..end] {
                if let InlineNode::Image(image) = node {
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
) -> TableData {
    let ctx = inline_ctx(meta, ImagePresentation::TableCell);
    let cell = |rich: &RichText, column: usize| TableCell {
        inlines: normalize_inlines(rich, &ctx),
        width: None,
        align: align.get(column).copied().and_then(doc_align),
    };
    let mut table_rows = Vec::with_capacity(rows.len() + 1);
    table_rows.push(TableRow {
        header: true,
        cells: header
            .iter()
            .enumerate()
            .map(|(column, rich)| cell(rich, column))
            .collect(),
    });
    for row in rows {
        table_rows.push(TableRow {
            header: false,
            cells: row
                .iter()
                .enumerate()
                .map(|(column, rich)| cell(rich, column))
                .collect(),
        });
    }
    TableData { rows: table_rows }
}

fn doc_align(align: DocAlign) -> Option<Align> {
    match align {
        DocAlign::None => None,
        DocAlign::Left => Some(Align::Left),
        DocAlign::Right => Some(Align::Right),
        DocAlign::Center => Some(Align::Center),
    }
}

fn image_block_family(source: &str, meta: &DocMeta) -> BlockFamily {
    if let Some(image) = meta::image_source_meta(source, &meta.definitions) {
        let node = ImageNode::pending(
            &image.url,
            &image.alt,
            image.title,
            ImagePresentation::Block,
            ImageSizing::Natural,
            None,
        );
        return BlockFamily::ImageBlock(node);
    }
    if let Some((identifier, alt)) = unresolved_image_ref(source) {
        return BlockFamily::ImageBlock(ImageNode::unresolved_ref(
            &identifier,
            &alt,
            ImagePresentation::Block,
        ));
    }
    BlockFamily::RawFallback {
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

fn html_blocks_to_semantic(raw: &str, inherited: Option<Align>) -> Vec<SemanticBlock> {
    let mut out = Vec::new();
    for block in html::blocks_of(raw, false) {
        match block {
            HtmlBlock::Rich { pieces, align } => {
                out.push(paragraph_block(
                    pieces_to_inlines(&pieces),
                    align.or(inherited),
                ));
            }
            HtmlBlock::Heading {
                level,
                pieces,
                align,
            } => {
                let mut semantic = SemanticBlock::new(BlockFamily::Heading { level });
                semantic.align = align.or(inherited);
                semantic.inlines = pieces_to_inlines(&pieces);
                out.push(semantic);
            }
            HtmlBlock::Image(spec) => {
                let HtmlImageSpec {
                    src,
                    alt,
                    title,
                    width,
                    link,
                    align,
                } = spec;
                let node = ImageNode::pending(
                    &src,
                    &alt,
                    title,
                    ImagePresentation::Block,
                    width.unwrap_or(ImageSizing::Natural),
                    link,
                );
                let mut semantic = SemanticBlock::new(BlockFamily::ImageBlock(node));
                semantic.align = align.or(inherited);
                out.push(semantic);
            }
            HtmlBlock::Divider => {
                let mut semantic = SemanticBlock::new(BlockFamily::ThematicBreak);
                semantic.align = inherited;
                out.push(semantic);
            }
            HtmlBlock::Break => {
                // 独占 `<br>` 保留段落语义，按硬换行块处理。
                let mut semantic = SemanticBlock::new(BlockFamily::Paragraph);
                semantic.align = inherited;
                semantic.inlines = vec![InlineNode::Break { hard: true }];
                out.push(semantic);
            }
            HtmlBlock::Table(table) => {
                let mut semantic =
                    SemanticBlock::new(BlockFamily::Table(html_table_to_semantic(&table)));
                semantic.align = inherited;
                out.push(semantic);
            }
        }
    }
    out
}

fn html_table_to_semantic(table: &HtmlTable) -> TableData {
    let rows = table
        .rows
        .iter()
        .map(|row| TableRow {
            header: row.header,
            cells: row
                .cells
                .iter()
                .map(|cell| {
                    let mut inlines = Vec::new();
                    for image in &cell.images {
                        let node = ImageNode::pending(
                            &image.src,
                            &image.alt,
                            image.title.clone(),
                            ImagePresentation::TableCell,
                            image.width.unwrap_or(ImageSizing::Natural),
                            image.link.clone(),
                        );
                        push_inline(&mut inlines, InlineNode::Image(node));
                    }
                    for node in pieces_to_inlines(&cell.pieces) {
                        push_inline(&mut inlines, node);
                    }
                    TableCell {
                        inlines,
                        width: cell.width,
                        align: cell.align,
                    }
                })
                .collect(),
        })
        .collect();
    TableData { rows }
}

fn pieces_to_inlines(pieces: &[Piece]) -> Vec<InlineNode> {
    let mut out = Vec::new();
    let mut index = 0;
    while index < pieces.len() {
        let piece = &pieces[index];
        if let Some(url) = &piece.link {
            let title = piece.link_title.clone();
            let mut children = Vec::new();
            let mut end = index;
            while end < pieces.len()
                && pieces[end].link.as_deref() == Some(url.as_str())
                && pieces[end].link_title == title
            {
                push_inline(&mut children, piece_node(&pieces[end]));
                end += 1;
            }
            push_inline(
                &mut out,
                InlineNode::Link {
                    target: LinkTarget::Url {
                        url: url.clone(),
                        title,
                    },
                    children,
                },
            );
            index = end;
        } else {
            push_inline(&mut out, piece_node(piece));
            index += 1;
        }
    }
    out
}

fn piece_node(piece: &Piece) -> InlineNode {
    let text_node = || InlineNode::Text {
        text: piece.text.clone(),
        style: TextStyle {
            bold: piece.bold,
            italic: piece.italic,
            delete: false,
            highlight: false,
        },
    };
    if piece.kbd {
        InlineNode::Kbd {
            children: vec![text_node()],
        }
    } else if piece.sub {
        InlineNode::Sub {
            children: vec![text_node()],
        }
    } else if piece.sup {
        InlineNode::Sup {
            children: vec![text_node()],
        }
    } else if piece.code {
        InlineNode::InlineCode {
            text: piece.text.clone(),
        }
    } else {
        text_node()
    }
}
