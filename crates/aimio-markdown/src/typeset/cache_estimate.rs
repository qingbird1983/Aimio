//! 窗口化/离屏块的估算高度（仅作占位；实测进入视口后替换）。
//!
//! 估算规则与旧预览 `BlockWindow::estimate` 同口径，按统一块视图字段直接计算。

use crate::document::{Block, BlockKind, RichText};

use crate::render::typography::Typography;

use super::images::is_single_image_text;
use super::types::DisplayOptions;

/// 估算顶层块自身高度（不含块间间距）。
pub(super) fn estimate_block(
    block: &Block,
    index: usize,
    typo: &Typography,
    width: f32,
    _options: DisplayOptions,
) -> f32 {
    let z = typo.body.size / 16.0;
    let body = typo.body;
    match &block.kind {
        BlockKind::Definition { .. } => 0.0,
        BlockKind::Paragraph => {
            if is_single_image_text(&block.text) {
                140.0 * z
            } else {
                text_lines(&block.text.text, width, body.size) * body.line_height
            }
        }
        BlockKind::Heading { level } => {
            let spec = typo.heading_at(*level, index == 0);
            text_lines(&block.text.text, width, spec.size) * spec.line_height
        }
        BlockKind::CodeBlock { lang } => {
            let spec = &typo.code;
            let lines = block.text.text.lines().count().max(1) as f32;
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
            {
                (120.0 + lines * 28.0).clamp(200.0 * z, 640.0 * z)
            } else {
                spec.header_height + spec.body_pad_top + spec.code_bottom + lines * spec.line_height
            }
        }
        BlockKind::MathBlock { .. } => typo.math.display_size * 1.6 + typo.math.pad_y * 2.0,
        BlockKind::Table { rows, .. } => {
            let spec = &typo.table;
            let count = 1 + rows.len();
            spec.pad_y * 2.0 + count as f32 * spec.row_height()
        }
        BlockKind::List { .. } => {
            let spec = &typo.list;
            let children: f32 = block
                .children
                .iter()
                .enumerate()
                .map(|(i, child)| estimate_block(child, i, typo, width, _options))
                .sum();
            children + spec.item_gap * block.children.len().saturating_sub(1) as f32
        }
        BlockKind::ListItem { .. } => block
            .children
            .iter()
            .enumerate()
            .map(|(i, child)| estimate_block(child, i, typo, width, _options))
            .sum(),
        BlockKind::Blockquote { callout: Some(_) } => {
            let pad = 16.0 * z;
            let gap = 8.0 * z;
            let title_h = body.line_height;
            let children: f32 = block
                .children
                .iter()
                .enumerate()
                .map(|(i, child)| estimate_block(child, i, typo, width - 64.0 * z, _options))
                .sum();
            pad * 2.0 + title_h + block.children.len().max(1) as f32 * gap + children
        }
        BlockKind::Blockquote { callout: None } => {
            let child_w = (width - typo.quote.bar_width - typo.quote.gap).max(20.0);
            let children: f32 = block
                .children
                .iter()
                .enumerate()
                .map(|(i, child)| estimate_block(child, i, typo, child_w, _options))
                .sum();
            children + typo.block_gap * block.children.len().saturating_sub(1) as f32
        }
        BlockKind::FootnoteDefinition { .. } => {
            let indent = 36.0 * z;
            let child_w = (width - indent).max(20.0);
            let children: f32 = block
                .children
                .iter()
                .enumerate()
                .map(|(i, child)| estimate_block(child, i, typo, child_w, _options))
                .sum();
            children + typo.block_gap * block.children.len().saturating_sub(1) as f32
        }
        BlockKind::HtmlBlock { raw } => {
            if raw.contains("<img") || raw.contains("<picture") {
                180.0 * z
            } else {
                24.0 * z
            }
        }
        BlockKind::Frontmatter { .. } => 24.0,
        BlockKind::Image { .. } => 140.0 * z,
        BlockKind::ThematicBreak => 25.0 * z,
        BlockKind::Raw { raw } => text_lines(raw, width, body.size) * body.line_height,
    }
}

fn text_lines(text: &str, width: f32, size: f32) -> f32 {
    let chars = text.chars().count() as f32;
    let per_line = (width / (size * 0.9).max(1.0)).max(4.0);
    (chars / per_line).ceil().max(1.0)
}

#[allow(dead_code)]
fn _rich_chars(text: &RichText) -> usize {
    text.text.chars().count()
}
