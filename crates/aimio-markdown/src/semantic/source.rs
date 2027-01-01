//! L1 源位置伴随模型（Phase-12 M3）：语义节点的源偏移/模型路径映射与块级布局投影。
//!
//! `SemanticDoc` 本身只保留纯语义（等价断言比较它）；本模块把同一归一结果连同源偏移、
//! `PlacePath` 与 HTML 展开分组交给 L3，L3 不再读取 `RawHtml`/`OBJECT_CHAR`/`HtmlBlock.raw`。

use std::ops::Range;

use crate::document::{BlockId, PlacePath};

use super::{
    Align, BlockFamily, CalloutFold, CalloutKind, DiagramKind, ImageNode, ImageSizing, InlineNode,
};

/// 语义文本片段在源 `RichText.text` 中的连续偏移（`None` = 合成/HTML 无模型位置）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcePiece {
    /// 展示文字字节长度（对应所属 `InlineNode::Text/InlineCode` 的一段）。
    pub len: usize,
    /// 源文本起始字节偏移；`None` 表示合成内容。
    pub offset: Option<usize>,
    /// 源文本字节长度（HTML 实体解码后 ≠ `len`；等长文本片段恒等于 `len`）。
    pub raw_len: usize,
}

impl SourcePiece {
    /// 等长片段（展示字节与源字节一一对应；`offset=None` 为合成片段）。
    pub(crate) fn even(len: usize, offset: Option<usize>) -> Self {
        Self {
            len,
            offset,
            raw_len: len,
        }
    }
}

/// 追加一个等长源片段：相邻且映射连续的片段合并，避免碎片膨胀。
pub(crate) fn push_source_piece(dst: &mut Vec<SourcePiece>, len: usize, offset: Option<usize>) {
    push_source_piece_raw(dst, len, len, offset);
}

/// 追加源片段（含非等长实体片段）；非等长片段保持独立以保留一对多映射。
pub(crate) fn push_source_piece_raw(
    dst: &mut Vec<SourcePiece>,
    len: usize,
    raw_len: usize,
    offset: Option<usize>,
) {
    if len == 0 {
        return;
    }
    if let Some(last) = dst.last_mut() {
        let equal = last.len == last.raw_len && len == raw_len;
        let contiguous = match (last.offset, offset) {
            (Some(a), Some(b)) => a + last.raw_len == b,
            (None, None) => true,
            _ => false,
        };
        if equal && contiguous {
            last.len += len;
            last.raw_len += raw_len;
            return;
        }
    }
    dst.push(SourcePiece {
        len,
        offset,
        raw_len,
    });
}

/// 把一组源片段合并追加到目标序列。
pub(crate) fn append_source_pieces(dst: &mut Vec<SourcePiece>, src: &[SourcePiece]) {
    for piece in src {
        push_source_piece_raw(dst, piece.len, piece.raw_len, piece.offset);
    }
}

/// 行内语义节点的源位置映射（结构跟随 `InlineNode`：容器节点用 `Children` 与子节点等长）。
#[derive(Clone, Debug, PartialEq)]
pub enum InlineSource {
    /// Text/InlineCode：按展示文字顺序列出的连续源片段。
    Text(Vec<SourcePiece>),
    /// 原子对象/换行/脚注：源文本中对象 run 的起始偏移。
    Anchor(usize),
    /// Link/Kbd/Sub/Sup 子节点的源映射（与 `InlineNode` children 等长）。
    Children(Vec<InlineSource>),
    /// 由 HTML/合成内容派生，无模型位置。
    Synthetic,
}

/// 带源映射的行内语义节点。
#[derive(Clone, Debug, PartialEq)]
pub struct SourcedInline {
    pub node: InlineNode,
    pub source: InlineSource,
}

impl SourcedInline {
    pub fn new(node: InlineNode, source: InlineSource) -> Self {
        Self { node, source }
    }

    /// 容器子节点的源映射（与 `node` 的 children 顺序对应）。
    pub fn child_sources(&self) -> Option<&[InlineSource]> {
        match &self.source {
            InlineSource::Children(children) => Some(children),
            _ => None,
        }
    }
}

/// 布局投影的块族（与 `BlockFamily` 一一对应；表格单元格保留带源映射的行内节点）。
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutFamily {
    Paragraph,
    /// `[TOC]` 独占段落（Phase-30）：条目由整篇文档大纲生成（M3 渲染为大纲列表块）。
    TableOfContents {
        entries: Vec<crate::heading::TocEntry>,
    },
    Heading {
        level: u8,
    },
    List {
        ordered: bool,
        start: Option<u32>,
    },
    ListItem {
        checked: Option<bool>,
    },
    Blockquote,
    Callout {
        kind: CalloutKind,
        title: Option<String>,
        /// 折叠标记（Obsidian 方言；阅读态标题栏点击切换，research 44·B1）。
        fold: CalloutFold,
    },
    CodeBlock {
        lang: Option<String>,
        source: String,
    },
    MathBlock {
        tex: String,
    },
    Diagram {
        kind: DiagramKind,
        source: String,
    },
    Table(LayoutTable),
    Frontmatter {
        raw: String,
    },
    FootnoteDef {
        identifier: String,
        label: Option<String>,
        number: Option<u32>,
    },
    Definition {
        raw: String,
    },
    ThematicBreak,
    ImageBlock(ImageNode),
    EmptyParagraph,
    RawFallback {
        raw: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutTable {
    pub rows: Vec<LayoutRow>,
    /// HTML `<table>`（表头不加粗、单元格 `width`/图片最小宽参与列宽；GFM 表头加粗）。
    pub from_html: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutRow {
    pub header: bool,
    pub cells: Vec<LayoutCell>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutCell {
    pub path: PlacePath,
    pub inlines: Vec<SourcedInline>,
    pub width: Option<ImageSizing>,
    pub align: Option<Align>,
    /// HTML `<table>` 单元格图片在整块 raw 中的 `<img>` 序号（非表格/GFM 为空）。
    pub image_ordinals: Vec<u32>,
    /// HTML `<table>` 单元格图片源码（与 `image_ordinals` 同序）：raw `<img>` 标签与起始字节。
    pub image_tags: Vec<Option<(String, usize)>>,
}

/// 带模型路径/源范围的语义块。
#[derive(Clone, Debug)]
pub struct LayoutBlock {
    /// 块内文本/单元格相对顶层块的模型路径。
    pub path: PlacePath,
    pub family: LayoutFamily,
    pub align: Option<Align>,
    pub inlines: Vec<SourcedInline>,
    pub children: Vec<LayoutBlock>,
    /// 原模型块源字节范围（任务标记定位用）。
    pub source: Range<usize>,
    /// 编辑显示态需要的原始源码文本（HTML 块/独占图片等的源码框；阅读态不读）。
    pub edit_source: Option<String>,
    /// HTML 独占图片的原始 `<img>` 标签文本（媒体级源码卡内容；阅读态不读）。
    pub image_tag: Option<String>,
    /// `image_tag` 在 HTML 块 raw 中的起始字节偏移（源码卡光标/编辑映射回整块 raw）。
    pub image_tag_offset: Option<usize>,
    /// 单个行内对象块的模型锚点（独占图片 `ImageBlock` 的源偏移；其余块为 `None`）。
    pub object_anchor: Option<usize>,
}

impl LayoutBlock {
    pub fn empty(
        path: PlacePath,
        family: LayoutFamily,
        align: Option<Align>,
        source: Range<usize>,
    ) -> Self {
        Self {
            path,
            family,
            align,
            inlines: Vec::new(),
            children: Vec::new(),
            source,
            edit_source: None,
            image_tag: None,
            image_tag_offset: None,
            object_anchor: None,
        }
    }

    /// 块内可见纯文本（任务无障碍名/表格字符计数同口径）。
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for inline in &self.inlines {
            collect_plain_inline(&inline.node, &mut out);
        }
        out
    }

    pub fn to_semantic(&self) -> super::SemanticBlock {
        let family = match &self.family {
            LayoutFamily::Paragraph => BlockFamily::Paragraph,
            LayoutFamily::TableOfContents { .. } => BlockFamily::TableOfContents,
            LayoutFamily::Heading { level } => BlockFamily::Heading { level: *level },
            LayoutFamily::List { ordered, start } => BlockFamily::List {
                ordered: *ordered,
                start: *start,
            },
            LayoutFamily::ListItem { checked } => BlockFamily::ListItem { checked: *checked },
            LayoutFamily::Blockquote => BlockFamily::Blockquote,
            LayoutFamily::Callout { kind, title, fold } => BlockFamily::Callout {
                kind: *kind,
                title: title.clone(),
                fold: *fold,
            },
            LayoutFamily::CodeBlock { lang, source } => BlockFamily::CodeBlock {
                lang: lang.clone(),
                source: source.clone(),
            },
            LayoutFamily::MathBlock { tex } => BlockFamily::MathBlock { tex: tex.clone() },
            LayoutFamily::Diagram { kind, source } => BlockFamily::Diagram {
                kind: *kind,
                source: source.clone(),
            },
            LayoutFamily::Table(table) => BlockFamily::Table(super::TableData {
                rows: table
                    .rows
                    .iter()
                    .map(|row| super::TableRow {
                        header: row.header,
                        cells: row
                            .cells
                            .iter()
                            .map(|cell| super::TableCell {
                                inlines: cell
                                    .inlines
                                    .iter()
                                    .map(|inline| semantic_node(&inline.node))
                                    .collect(),
                                width: cell.width,
                                align: cell.align,
                            })
                            .collect(),
                    })
                    .collect(),
            }),
            LayoutFamily::Frontmatter { raw } => BlockFamily::Frontmatter { raw: raw.clone() },
            LayoutFamily::FootnoteDef {
                identifier,
                label,
                number,
            } => BlockFamily::FootnoteDef {
                identifier: identifier.clone(),
                label: label.clone(),
                number: *number,
            },
            LayoutFamily::Definition { raw } => BlockFamily::Definition { raw: raw.clone() },
            LayoutFamily::ThematicBreak => BlockFamily::ThematicBreak,
            LayoutFamily::ImageBlock(image) => BlockFamily::ImageBlock(image.clone()),
            LayoutFamily::EmptyParagraph => BlockFamily::EmptyParagraph,
            LayoutFamily::RawFallback { raw } => BlockFamily::RawFallback { raw: raw.clone() },
        };
        super::SemanticBlock {
            family,
            align: self.align,
            inlines: self
                .inlines
                .iter()
                .map(|inline| semantic_node(&inline.node))
                .collect(),
            children: self.children.iter().map(LayoutBlock::to_semantic).collect(),
        }
    }
}

/// 语义节点视图：剥离仅布局编辑定位用的字段（HTML 链接锚点 / 行内 HTML 链接来源）。
fn semantic_node(node: &InlineNode) -> InlineNode {
    match node {
        InlineNode::Link {
            target, children, ..
        } => InlineNode::Link {
            target: target.clone(),
            children: children.iter().map(semantic_node).collect(),
            anchor: None,
            raw_html: false,
        },
        InlineNode::Kbd { children } => InlineNode::Kbd {
            children: children.iter().map(semantic_node).collect(),
        },
        InlineNode::Sub { children } => InlineNode::Sub {
            children: children.iter().map(semantic_node).collect(),
        },
        InlineNode::Sup { children } => InlineNode::Sup {
            children: children.iter().map(semantic_node).collect(),
        },
        other => other.clone(),
    }
}

/// 一个顶层源块归一后的分组（通常单块；`HtmlBlock` 展开为多个内部块，仍共享顶层 ID）。
#[derive(Clone, Debug)]
pub struct LayoutGroup {
    pub id: BlockId,
    pub from_html: bool,
    /// 顶层块在整篇源文本中的字节范围；统一源码展开层据此取块源码。
    pub source: Range<usize>,
    /// HTML 顶层块原文（编辑态块级源码卡内容；不依赖展开子块是否存在）。
    pub edit_source: Option<String>,
    pub blocks: Vec<LayoutBlock>,
}

/// 行内文本节选（表格纯文本/任务名用）：与旧 `rich_plain` 同口径。
pub fn collect_plain_inline(node: &InlineNode, out: &mut String) {
    match node {
        InlineNode::Text { text, .. } | InlineNode::InlineCode { text } => out.push_str(text),
        InlineNode::Link { children, .. }
        | InlineNode::Kbd { children }
        | InlineNode::Sub { children }
        | InlineNode::Sup { children } => {
            for child in children {
                collect_plain_inline(child, out);
            }
        }
        InlineNode::WikiLink {
            target,
            alias,
            anchor,
        } => out.push_str(&super::wiki_link_label(
            target,
            alias.as_deref(),
            anchor.as_deref(),
        )),
        InlineNode::Image(image) => out.push_str(&image.alt),
        InlineNode::Break { .. } => out.push(' '),
        InlineNode::Math { .. }
        | InlineNode::FootnoteRef { .. }
        | InlineNode::InlineUnknown { .. } => {}
    }
}
