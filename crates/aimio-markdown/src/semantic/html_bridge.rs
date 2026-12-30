//! L1 HTML 块展开（Phase-12 M3，自 `semantic/block.rs` 拆出守单文件 600 行）。
//!
//! 把 `semantic::html::blocks_of` 的片段转为带源投影语义的 `LayoutBlock`：
//! `Rich` 段落/标题、`Image`（含 `<picture>` 暗色选源与链接）、分割线、硬换行、表格。

use super::block::paragraph_blocks;
use super::html::{self, Block as HtmlBlock, HtmlTable, ImageSpec as HtmlImageSpec, Piece};
use super::image::{ImageNode, ImagePresentation, ImageSizing};
use super::inline::push_inline;
use super::source::{
    InlineSource, LayoutBlock, LayoutCell, LayoutFamily, LayoutRow, LayoutTable, SourcePiece,
    SourcedInline,
};
use super::{Align, InlineNode, LinkTarget, TextStyle};

use crate::document::PlacePath;

pub(super) fn html_blocks_to_layout(
    raw: &str,
    inherited: Option<Align>,
    dark: bool,
) -> Vec<LayoutBlock> {
    let mut out = Vec::new();
    let mut image_ordinal = 0usize;
    for block in html::blocks_of(raw, dark) {
        match block {
            HtmlBlock::Rich { pieces, align } => {
                let inlines = pieces_to_sourced(&pieces);
                let align = align.or(inherited);
                out.extend(paragraph_blocks(
                    inlines,
                    align,
                    PlacePath::Text,
                    0..0,
                    false,
                ));
            }
            HtmlBlock::Heading {
                level,
                pieces,
                align,
            } => {
                let mut laid = LayoutBlock::empty(
                    PlacePath::Text,
                    LayoutFamily::Heading { level },
                    align.or(inherited),
                    0..0,
                );
                laid.inlines = pieces_to_sourced(&pieces);
                out.push(laid);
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
                let mut laid = LayoutBlock::empty(
                    PlacePath::Text,
                    LayoutFamily::ImageBlock(node),
                    align.or(inherited),
                    0..0,
                );
                // HTML 图序（与 raw 中有效 `<img>` 顺序一致）：链接编辑与此处媒体源码据此定位原始标签。
                if let Some((tag, offset)) = crate::document::html_image_tag_at(raw, image_ordinal)
                {
                    laid.image_tag = Some(tag);
                    laid.image_tag_offset = Some(offset);
                }
                laid.object_anchor = Some(image_ordinal);
                image_ordinal += 1;
                out.push(laid);
            }
            HtmlBlock::Divider => out.push(LayoutBlock::empty(
                PlacePath::Text,
                LayoutFamily::ThematicBreak,
                inherited,
                0..0,
            )),
            HtmlBlock::Break => {
                // 独占 `<br>` 保留段落语义，按硬换行块处理。
                let mut laid =
                    LayoutBlock::empty(PlacePath::Text, LayoutFamily::Paragraph, inherited, 0..0);
                laid.inlines = vec![SourcedInline::new(
                    InlineNode::Break { hard: true },
                    InlineSource::Synthetic,
                )];
                out.push(laid);
            }
            HtmlBlock::Table(table) => out.push(LayoutBlock::empty(
                PlacePath::Text,
                LayoutFamily::Table(html_table_to_layout(raw, &table, &mut image_ordinal)),
                inherited,
                0..0,
            )),
        }
    }
    out
}

fn html_table_to_layout(raw: &str, table: &HtmlTable, image_ordinal: &mut usize) -> LayoutTable {
    let rows = table
        .rows
        .iter()
        .map(|row| LayoutRow {
            header: row.header,
            cells: row
                .cells
                .iter()
                .map(|cell| {
                    let mut inlines = Vec::new();
                    let mut image_ordinals = Vec::new();
                    let mut image_tags = Vec::new();
                    for image in &cell.images {
                        let node = ImageNode::pending(
                            &image.src,
                            &image.alt,
                            image.title.clone(),
                            ImagePresentation::TableCell,
                            image.width.unwrap_or(ImageSizing::Natural),
                            image.link.clone(),
                        );
                        let ordinal = *image_ordinal as u32;
                        image_ordinals.push(ordinal);
                        image_tags.push(crate::document::html_image_tag_at(raw, ordinal as usize));
                        *image_ordinal += 1;
                        super::inline::push_sourced(
                            &mut inlines,
                            InlineNode::Image(node),
                            InlineSource::Synthetic,
                        );
                    }
                    for sourced in table_pieces_to_sourced(&cell.pieces) {
                        super::inline::push_sourced(&mut inlines, sourced.node, sourced.source);
                    }
                    LayoutCell {
                        // HTML 表格文字直接映射整块 raw（PlacePath::Text 的字节偏移）；GFM 单元格仍走 Cell。
                        path: PlacePath::Text,
                        inlines,
                        width: cell.width,
                        align: cell.align,
                        image_ordinals,
                        image_tags,
                    }
                })
                .collect(),
        })
        .collect();
    LayoutTable {
        rows,
        from_html: true,
    }
}

fn piece_text_source(piece: &Piece) -> InlineSource {
    if piece.text.is_empty() {
        return InlineSource::Text(Vec::new());
    }
    if piece.source.iter().map(|part| part.len).sum::<usize>() == piece.text.len() {
        InlineSource::Text(piece.source.clone())
    } else {
        InlineSource::Text(vec![SourcePiece::even(piece.text.len(), None)])
    }
}

fn sourced_piece_node(piece: &Piece) -> SourcedInline {
    let text_node = || InlineNode::Text {
        text: piece.text.clone(),
        style: TextStyle {
            bold: piece.bold,
            italic: piece.italic,
            delete: false,
            highlight: false,
            sub: false,
            sup: false,
            underline: piece.underline,
            color: piece.color,
        },
    };
    let text_source = piece_text_source(piece);
    let (node, source) = if piece.kbd {
        (
            InlineNode::Kbd {
                children: vec![text_node()],
            },
            InlineSource::Children(vec![text_source]),
        )
    } else if piece.sub {
        (
            InlineNode::Sub {
                children: vec![text_node()],
            },
            InlineSource::Children(vec![text_source]),
        )
    } else if piece.sup {
        (
            InlineNode::Sup {
                children: vec![text_node()],
            },
            InlineSource::Children(vec![text_source]),
        )
    } else if piece.code {
        (
            InlineNode::InlineCode {
                text: piece.text.clone(),
            },
            text_source,
        )
    } else {
        (text_node(), text_source)
    };
    SourcedInline::new(node, source)
}

/// HTML 表格单元格文字/链接按 Piece 源片段转换为可映射 raw 的行内节点。
fn table_pieces_to_sourced(pieces: &[Piece]) -> Vec<SourcedInline> {
    let mut out = Vec::new();
    let mut index = 0;
    while index < pieces.len() {
        let piece = &pieces[index];
        if let Some(url) = &piece.link {
            let title = piece.link_title.clone();
            let mut child_sourced = Vec::new();
            let mut end = index;
            while end < pieces.len()
                && pieces[end].link.as_deref() == Some(url.as_str())
                && pieces[end].link_title == title
            {
                child_sourced.push(sourced_piece_node(&pieces[end]));
                end += 1;
            }
            let sources = child_sourced.iter().map(|c| c.source.clone()).collect();
            let children = child_sourced.into_iter().map(|c| c.node).collect();
            out.push(SourcedInline::new(
                InlineNode::Link {
                    target: LinkTarget::Url {
                        url: url.clone(),
                        title,
                    },
                    children,
                    anchor: pieces[index].link_anchor,
                    raw_html: false,
                },
                InlineSource::Children(sources),
            ));
            index = end;
        } else {
            out.push(sourced_piece_node(piece));
            index += 1;
        }
    }
    out
}

fn sourced_from_plain_nodes(nodes: Vec<InlineNode>) -> Vec<SourcedInline> {
    let mut out = Vec::new();
    for node in nodes {
        let sourced = sourced_from_node(node);
        super::inline::push_sourced(&mut out, sourced.node, sourced.source);
    }
    out
}

fn sourced_from_node(node: InlineNode) -> SourcedInline {
    let source = match &node {
        InlineNode::Text { text, .. } | InlineNode::InlineCode { text } => {
            InlineSource::Text(vec![SourcePiece::even(text.len(), None)])
        }
        InlineNode::Link { children, .. }
        | InlineNode::Kbd { children }
        | InlineNode::Sub { children }
        | InlineNode::Sup { children } => InlineSource::Children(
            children
                .iter()
                .map(|child| sourced_from_node(child.clone()).source)
                .collect(),
        ),
        _ => InlineSource::Synthetic,
    };
    SourcedInline::new(node, source)
}

fn pieces_to_sourced(pieces: &[Piece]) -> Vec<SourcedInline> {
    sourced_from_plain_nodes(pieces_to_inlines(pieces))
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
                    anchor: pieces[index].link_anchor,
                    raw_html: false,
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
    sourced_piece_node(piece).node
}
