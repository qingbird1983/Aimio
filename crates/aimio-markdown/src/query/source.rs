//! 源字节坐标查询与块源码展开路由（Phase-29 M2）。
//!
//! 所有页面只在此处把视图命中/绘制换算成整篇源字节；展开入口按块类统一路由，
//! 核心不按单个块类写特例。

#[path = "markers.rs"]
mod markers;
pub use markers::marker_reveal_ranges;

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

pub(super) fn next_char_boundary(text: &str, at: usize) -> Option<usize> {
    if at >= text.len() {
        return None;
    }
    text[at..].chars().next().map(|ch| at + ch.len_utf8())
}

pub(super) fn prev_char_boundary(text: &str, at: usize) -> Option<usize> {
    if at == 0 {
        return None;
    }
    text[..at.min(text.len())]
        .chars()
        .next_back()
        .map(|ch| at - ch.len_utf8())
}

/// 命中是否落在统一块级源码卡文本范围。
pub fn in_source_card(laid: &LaidDoc, hit: &Hit) -> bool {
    let Some(block) = laid.blocks.get(hit.block) else {
        return false;
    };
    let Some(map) = block.source_card.as_ref() else {
        return false;
    };
    hit.text_offset
        .is_some_and(|offset| map.text_range.start <= offset && offset <= map.text_range.end)
}

/// 命中统一块级源码卡：返回块 id、整篇源字节位置与块源范围。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceCardHit {
    pub block: BlockId,
    /// 光标对应的整篇源文本字节位置。
    pub source: usize,
    /// 该源码卡覆盖的整篇源文本字节范围。
    pub range: Range<usize>,
}

/// 鼠标命中源码卡或命中测试落在卡内文字时，换算到整篇源字节；未命中返回 `None`。
pub fn source_card_hit(
    laid: &LaidDoc,
    engine: &dyn TextEngine,
    point: Point,
) -> Option<SourceCardHit> {
    let index = block_at(laid, point)?;
    let block = laid.blocks.get(index)?;
    let map = block.source_card.as_ref()?;
    let top = *laid.tops.get(index)?;
    let block_y = point.y - top;
    // 只认源码卡自身的可视行：命中媒体/其它内容区时不误落源码光标。
    let line = block
        .lines
        .iter()
        .filter(|line| line.source_card)
        .find(|line| block_y >= line.top - 0.5 && block_y <= line.top + line.line_h + 0.5)?;
    let local_x = (point.x - line.left).max(0.0);
    let offset = match block.text.get(line.range.clone()) {
        Some(slice) if !slice.is_empty() => inline_query::hit_line(
            engine,
            &block.text,
            &block.spans,
            &super::as_inline_line(line),
            local_x,
        ),
        _ => line.range.start,
    };
    if offset < map.text_range.start || offset > map.text_range.end {
        return None;
    }
    let source = (map.source_range.start + offset - map.text_range.start).min(map.source_range.end);
    Some(SourceCardHit {
        block: block.id,
        source,
        range: map.source_range.clone(),
    })
}

fn source_card_text_offset(
    block: &crate::typeset::types::LaidBlock,
    source: usize,
) -> Option<usize> {
    let map = block.source_card.as_ref()?;
    let clamped = source.clamp(map.source_range.start, map.source_range.end);
    Some(map.text_range.start + clamped - map.source_range.start)
}

/// 源码卡内源码字节位置 → 内容坐标光标矩形（编辑页覆盖层直接绘制，不依赖模型选区）。
pub fn source_card_caret_rect(
    laid: &LaidDoc,
    engine: &dyn TextEngine,
    block_id: BlockId,
    source: usize,
) -> Option<Rect> {
    let index = laid.blocks.iter().position(|block| block.id == block_id)?;
    let block = laid.blocks.get(index)?;
    let top = *laid.tops.get(index)?;
    let offset = source_card_text_offset(block, source)?;
    let measure = |font, s: &str| engine.width(font, s);
    let line = block
        .lines
        .iter()
        .find(|line| offset <= line.range.end)
        .or_else(|| block.lines.last())?;
    let clamped = offset.clamp(line.range.start, line.range.end);
    let x = line.left
        + crate::typeset::inline::measure_range(
            &measure,
            &block.spans,
            &block.text,
            line.range.start..clamped,
        );
    Some(Rect::new(x, top + line.top, 2.0, line.line_h))
}

/// 源码卡内源字节选区 → 内容坐标矩形列表（跨视觉行）。
pub fn source_card_selection_rects(
    laid: &LaidDoc,
    engine: &dyn TextEngine,
    block_id: BlockId,
    selection: SourceSelection,
) -> Vec<Rect> {
    if selection.is_empty() {
        return Vec::new();
    }
    let Some(index) = laid.blocks.iter().position(|block| block.id == block_id) else {
        return Vec::new();
    };
    let Some(block) = laid.blocks.get(index) else {
        return Vec::new();
    };
    let Some(map) = block.source_card.as_ref() else {
        return Vec::new();
    };
    let clamp = |byte: usize| {
        let clipped = byte.clamp(map.source_range.start, map.source_range.end);
        map.text_range.start + clipped - map.source_range.start
    };
    let range = selection.range();
    let from = clamp(range.start);
    let to = clamp(range.end);
    if from >= to {
        return Vec::new();
    }
    super::lines_between(laid, engine, index, from, to, None)
}
