//! 源字节坐标查询与块源码展开路由（Phase-29 M2）。
//!
//! 所有页面只在此处把视图命中/绘制换算成整篇源字节；展开入口按块类统一路由，
//! 核心不按单个块类写特例。

use serde::{Deserialize, Serialize};

use super::*;
use crate::document::{BlockId, BlockKind, RichDoc, SourceSelection};

/// 双击展开源码的块类清单（配置 `editor_expand_kinds` 与核心路由共用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceExpandKind {
    ParagraphHeading,
    List,
    QuoteCallout,
    Code,
    Table,
    MathDiagram,
    Image,
    Html,
    Frontmatter,
    Footnote,
}

impl SourceExpandKind {
    pub const ALL: [Self; 10] = [
        Self::ParagraphHeading,
        Self::List,
        Self::QuoteCallout,
        Self::Code,
        Self::Table,
        Self::MathDiagram,
        Self::Image,
        Self::Html,
        Self::Frontmatter,
        Self::Footnote,
    ];
}

/// 顶层块种类 → 双击展开设置类别。
pub fn source_expand_kind(kind: &BlockKind) -> SourceExpandKind {
    match kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::ThematicBreak => {
            SourceExpandKind::ParagraphHeading
        }
        BlockKind::List { .. } | BlockKind::ListItem { .. } => SourceExpandKind::List,
        BlockKind::Blockquote { .. } => SourceExpandKind::QuoteCallout,
        BlockKind::CodeBlock { .. } => SourceExpandKind::Code,
        BlockKind::Table { .. } => SourceExpandKind::Table,
        BlockKind::MathBlock { .. } => SourceExpandKind::MathDiagram,
        BlockKind::Image { .. } => SourceExpandKind::Image,
        BlockKind::HtmlBlock { .. } | BlockKind::Raw { .. } => SourceExpandKind::Html,
        BlockKind::Frontmatter { .. } => SourceExpandKind::Frontmatter,
        BlockKind::FootnoteDefinition { .. } | BlockKind::Definition { .. } => {
            SourceExpandKind::Footnote
        }
    }
}

/// 统一命中 → 源字节（渲染文本无模型映射时返回 `None`）。
pub fn hit_source(
    rich: &RichDoc,
    laid: &LaidDoc,
    engine: &dyn TextEngine,
    point: Point,
) -> Option<usize> {
    let hit = hit_test(laid, engine, point)?;
    if let Some(model) = hit.model {
        return Some(rich.source_map().to_source(rich, &model));
    }
    let block = laid.blocks.get(hit.block)?;
    let offset = hit.text_offset?;
    let model = inline_query::model_at(&block.spans, block.text.len(), offset)?;
    Some(rich.source_map().to_source(rich, &model))
}

/// 源字节 → 光标矩形（经 `SourceMap` 换算模型位置后走统一 `caret_rect`）。
pub fn caret_rect_for_source(
    rich: &RichDoc,
    laid: &LaidDoc,
    engine: &dyn TextEngine,
    byte: usize,
) -> Option<Rect> {
    let pos = rich.source_map().from_source(rich, byte);
    caret_rect(laid, engine, &pos)
}

/// 源选区 → 选中矩形列表（方向保留，跨块经 `SourceMap` 换算）。
pub fn selection_rects_for_source(
    rich: &RichDoc,
    laid: &LaidDoc,
    engine: &dyn TextEngine,
    selection: SourceSelection,
) -> Vec<Rect> {
    let selection = selection.snapped(&rich.source);
    let doc_selection = rich.source_map().source_selection_to_doc(rich, selection);
    selection_rects(laid, engine, &doc_selection)
}

/// 源选区对应原文文本（规范字节边界内直接切片）。
pub fn selection_text_source(
    rich: &RichDoc,
    _laid: &LaidDoc,
    selection: SourceSelection,
) -> String {
    let selection = selection.snapped(&rich.source);
    rich.source[selection.range()].to_owned()
}

/// 双击渲染区统一路由：命中顶层块 → 块类准入 → 返回可展开块 id。
pub fn double_click_expand_target(
    rich: &RichDoc,
    laid: &LaidDoc,
    point: Point,
    allowed: impl Fn(SourceExpandKind) -> bool,
) -> Option<BlockId> {
    let index = block_at(laid, point)?;
    let source = *laid.sources.get(index)?;
    let source_block = rich.blocks.get(source)?;
    let laid_block = laid.blocks.get(index)?;
    let kind = source_expand_kind(&source_block.kind);
    allowed(kind).then_some(laid_block.id)
}
