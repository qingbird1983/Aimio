//! 窗口化/离屏块的估算高度（仅作占位；实测进入视口后替换）。
//!
//! 估算基于 L1 `LayoutGroup` 投影（消费 `LayoutFamily`，不读取 `HtmlBlock.raw`）。

use crate::render::typography::Typography;
use crate::semantic::source::{LayoutBlock, LayoutFamily, LayoutGroup};

/// 估算顶层分组高度（不含块间间距）。
pub(super) fn estimate_group(
    group: &LayoutGroup,
    index: usize,
    typo: &Typography,
    width: f32,
) -> f32 {
    let z = typo.z();
    if group.from_html {
        if group
            .blocks
            .iter()
            .all(|block| matches!(block.family, LayoutFamily::EmptyParagraph))
        {
            return 0.0;
        }
        let has_image = group
            .blocks
            .iter()
            .any(|block| matches!(block.family, LayoutFamily::ImageBlock(_)));
        return if has_image { 180.0 * z } else { 24.0 * z };
    }
    group
        .blocks
        .iter()
        .map(|block| estimate_block(block, index, typo, width))
        .sum()
}

fn estimate_block(block: &LayoutBlock, index: usize, typo: &Typography, width: f32) -> f32 {
    let z = typo.z();
    let body = typo.body;
    match &block.family {
        LayoutFamily::Definition { raw } => {
            // Definition 源码框在预览/编辑同一基座显示：按单行等宽源码卡粗估。
            let lines = raw.lines().count().max(1) as f32;
            let spec = &typo.code;
            spec.fallback_pad_y * 2.0 + lines * spec.line_height
        }
        LayoutFamily::Paragraph => {
            let text = block.plain_text();
            text_lines(&text, width, body.size) * body.line_height
        }
        LayoutFamily::TableOfContents => {
            let text = block.plain_text();
            text_lines(&text, width, body.size) * body.line_height
        }
        LayoutFamily::EmptyParagraph => body.line_height,
        LayoutFamily::Heading { level } => {
            let spec = typo.heading_at(*level, index == 0);
            text_lines(&block.plain_text(), width, spec.size) * spec.line_height
        }
        LayoutFamily::CodeBlock { source, .. } => {
            let spec = &typo.code;
            let lines = source.lines().count().max(1) as f32;
            spec.header_height + spec.body_pad_top + spec.code_bottom + lines * spec.line_height
        }
        LayoutFamily::Diagram { .. } => {
            let lines = match &block.family {
                LayoutFamily::Diagram { source, .. } => source.lines().count(),
                _ => 1,
            }
            .max(1) as f32;
            (120.0 + lines * 28.0).clamp(200.0 * z, 640.0 * z)
        }
        LayoutFamily::MathBlock { .. } => typo.math.display_size * 1.6 + typo.math.pad_y * 2.0,
        LayoutFamily::Table(table) => {
            let spec = &typo.table;
            let count = table.rows.len().max(1);
            spec.pad_y * 2.0 + count as f32 * spec.row_height()
        }
        LayoutFamily::List { .. } => {
            let spec = &typo.list;
            let children: f32 = block
                .children
                .iter()
                .enumerate()
                .map(|(i, child)| estimate_block(child, i, typo, width))
                .sum();
            children + spec.item_gap * block.children.len().saturating_sub(1) as f32
        }
        LayoutFamily::ListItem { .. } => block
            .children
            .iter()
            .enumerate()
            .map(|(i, child)| estimate_block(child, i, typo, width))
            .sum(),
        LayoutFamily::Callout { .. } => {
            let pad = 16.0 * z;
            let gap = 8.0 * z;
            let title_h = body.line_height;
            let children: f32 = block
                .children
                .iter()
                .enumerate()
                .map(|(i, child)| estimate_block(child, i, typo, width - 64.0 * z))
                .sum();
            pad * 2.0 + title_h + block.children.len().max(1) as f32 * gap + children
        }
        LayoutFamily::Blockquote => {
            let child_w = (width - typo.quote.bar_width - typo.quote.gap).max(20.0);
            let children: f32 = block
                .children
                .iter()
                .enumerate()
                .map(|(i, child)| estimate_block(child, i, typo, child_w))
                .sum();
            children + typo.block_gap * block.children.len().saturating_sub(1) as f32
        }
        LayoutFamily::FootnoteDef { .. } => {
            let indent = 36.0 * z;
            let child_w = (width - indent).max(20.0);
            let children: f32 = block
                .children
                .iter()
                .enumerate()
                .map(|(i, child)| estimate_block(child, i, typo, child_w))
                .sum();
            children + typo.block_gap * block.children.len().saturating_sub(1) as f32
        }
        LayoutFamily::Frontmatter { .. } => 24.0,
        LayoutFamily::ImageBlock(_) => 140.0 * z,
        LayoutFamily::ThematicBreak => 25.0 * z,
        LayoutFamily::RawFallback { raw } => text_lines(raw, width, body.size) * body.line_height,
    }
}

fn text_lines(text: &str, width: f32, size: f32) -> f32 {
    let chars = text.chars().count() as f32;
    let per_line = (width / (size * 0.9).max(1.0)).max(4.0);
    (chars / per_line).ceil().max(1.0)
}
