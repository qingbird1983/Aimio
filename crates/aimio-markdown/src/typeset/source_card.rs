//! 源码卡静态内容缓存与纵向平移辅助（动画帧只裁剪/平移缓存结果，不重排/重高亮）。

use std::collections::HashMap;
use std::hash::Hash;

use crate::document::PlacePath;
use crate::ports::TextEngine;
use crate::scene::{Color, FontSpec as Font};

use super::layout::{BlockSource, BuiltBlock, Ctx};
use super::text::TextEngineExt;
use super::types::{BlockUiState, Item};

/// HTML 顶层块级源码卡：贴在块内容下方，沿用统一源卡（复制/关闭/行号）。
pub(super) fn layout_block_source_chrome(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    source: &BlockSource,
    height: f32,
    ui: &BlockUiState,
) -> f32 {
    let card_y = height + super::media_card::source_gap(ctx);
    let first_line = Some(line_number_at(ctx.source, out.source_start));
    let visible = super::media_card::layout_source_card(
        ctx,
        out,
        &PlacePath::Text,
        &source.text,
        crate::render::highlight::resolve_fence("html"),
        0,
        0.0,
        card_y,
        ctx.width,
        1000,
        source.editable,
        ui,
        false,
        first_line,
    );
    if visible > 0.0 {
        card_y + visible
    } else {
        height
    }
}

/// 源字节位置对应的 1-based 全文行号（按 `\n` 计数，CRLF 与源码页一致）。
pub(super) fn line_number_at(source: &str, byte: usize) -> usize {
    let byte = byte.min(source.len());
    1 + source.as_bytes()[..byte]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
}

/// 行号 gutter 宽度；未启用行号时为 0。
pub(super) fn gutter_width(
    engine: &dyn TextEngine,
    font: Font,
    first_line: Option<usize>,
    source: &str,
) -> f32 {
    let Some(first) = first_line else {
        return 0.0;
    };
    let last = first + source.bytes().filter(|&b| b == b'\n').count();
    let digits = last.to_string().len();
    engine.width(font, "0") * digits as f32 + 12.0
}

/// 为源码卡补行号（每个逻辑源码行只标首个可视行；换行折行不重复标号）。
pub(super) fn push_line_numbers(
    temp: &mut BuiltBlock,
    engine: &dyn TextEngine,
    font: Font,
    color: Color,
    text_x: f32,
    first_line: Option<usize>,
    source: &str,
) {
    let Some(first) = first_line else {
        return;
    };
    let mut numbers = Vec::new();
    let mut prev = 0usize;
    for line in &temp.lines {
        let at = line.range.start.min(source.len());
        let logical = first
            + source.as_bytes()[..at]
                .iter()
                .filter(|&&b| b == b'\n')
                .count();
        if logical == prev {
            continue;
        }
        prev = logical;
        let text = logical.to_string();
        let width = engine.width(font, &text);
        numbers.push(Item::Text {
            x: text_x - 8.0 - width,
            baseline_y: line.baseline_y,
            text,
            font,
            color,
        });
    }
    temp.items.extend(numbers);
}

/// 源码卡静态内容缓存（按内容/宽度/样式键）。
#[derive(Default)]
pub(super) struct SourceCardCache {
    pub(super) entries: HashMap<u64, CachedSourceCard>,
}

impl SourceCardCache {
    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
}

#[derive(Clone)]
pub(super) struct CachedSourceCard {
    pub(super) temp: BuiltBlock,
    pub(super) full_h: f32,
    pub(super) btn_top: f32,
}

pub(super) fn perf_key_tail(
    ctx: &Ctx<'_>,
    ui: &BlockUiState,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    ctx.options.mark_visibility.hash(hasher);
    if let Some(caret) = &ui.caret {
        caret.block.hash(hasher);
        caret.offset.hash(hasher);
    }
}

pub(super) fn shift_item_y(item: &mut Item, delta: f32) {
    if delta == 0.0 {
        return;
    }
    match item {
        Item::Text { baseline_y, .. } => *baseline_y += delta,
        Item::Fill { rect, .. }
        | Item::FillCorners { rect, .. }
        | Item::Border { rect, .. }
        | Item::Link { rect, .. }
        | Item::Image { rect, .. }
        | Item::Task { rect, .. }
        | Item::Checkbox { rect, .. }
        | Item::Icon { rect, .. }
        | Item::NativeIcon { rect, .. }
        | Item::Label { rect, .. }
        | Item::A11yImage { rect, .. }
        | Item::Action { rect, .. } => rect.y += delta,
        Item::Math {
            baseline_y, rect, ..
        } => {
            *baseline_y += delta;
            rect.y += delta;
        }
        Item::Mermaid { y, .. } => *y += delta,
        Item::Ring { center, .. } => center.1 += delta,
    }
}
