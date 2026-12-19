//! 大文档（≥ [`HEAVY_DOC_BYTES`]）编辑页降级：离屏块用估算高度占位（只含块自身高度，
//! 不含块外间距），滚入视口附近或光标所在块再真实排版。

use super::display::{DisplayBlock, DisplayKind};
use super::layout::{BlockLayout, base_x, blank_layout};
use crate::preview::document_theme::ReadingStyle;

/// 大文档降级阈值：512KB（W5 定）。
pub(crate) const HEAVY_DOC_BYTES: usize = 512 * 1024;

/// 估算块自身高度与基础字段（不可绘制：spans/lines 为空，滚入视口后替换为真实布局）。
pub(crate) fn estimate_layout(
    block: &DisplayBlock,
    style: &ReadingStyle,
    width: f32,
    _first_doc: bool,
) -> BlockLayout {
    let typo = style.typo;
    let body = typo.body;
    let z = (body.size / 16.0).max(0.75);
    let base = base_x(block, &typo);
    let right_pad = block.extra_right * z;
    let avail = (width - base - right_pad).max(20.0);
    let chars = block.text.chars().count();
    let mut layout = match block.kind {
        DisplayKind::Heading(level) => {
            let spec = typo.heading_at(level.clamp(1, 6), block.first_doc);
            let lines = estimate_lines(chars, avail, spec.size);
            let mut layout = blank_layout(spec.size, spec.line_height);
            layout.content_h = lines as f32 * spec.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout
        }
        DisplayKind::Code => {
            let spec = typo.code;
            let lines = block.text.matches('\n').count() + 1;
            let top = spec.header_height + spec.body_pad_top;
            let mut layout = blank_layout(spec.size, spec.line_height);
            layout.top_pad = top;
            layout.content_h = lines as f32 * spec.line_height;
            layout.height =
                spec.header_height + spec.body_pad_top + layout.content_h + spec.code_bottom;
            layout.text_x = base + spec.code_left;
            layout.inner_w = (avail - spec.code_left - spec.code_right).max(1.0);
            layout
        }
        DisplayKind::Source(_) => {
            let spec = typo.code;
            let lines = block.text.matches('\n').count() + 1;
            let mut layout = blank_layout(spec.size, spec.line_height);
            layout.top_pad = spec.fallback_pad_y;
            layout.content_h = lines as f32 * spec.line_height;
            layout.height = spec.fallback_pad_y * 2.0 + layout.content_h;
            layout.text_x = base + spec.fallback_pad_x;
            layout.inner_w = (avail - spec.fallback_pad_x * 2.0).max(1.0);
            layout
        }
        DisplayKind::TableCell => {
            let spec = typo.table;
            let mut layout = blank_layout(spec.size, spec.line_height);
            layout.height = spec.min_row_height;
            layout.cell_h = spec.min_row_height;
            layout.cell_pad_y = spec.pad_y;
            layout.top_pad = spec.pad_y;
            layout.text_x = base + spec.pad_x;
            layout.inner_w = avail;
            layout
        }
        DisplayKind::CalloutHead => {
            let lines = estimate_lines(chars, avail, body.size);
            let mut layout = blank_layout(body.size, body.line_height);
            layout.content_h = lines as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout
        }
        DisplayKind::FootnoteHead => {
            let size = 12.0 * z;
            let inner_w = 36.0 * z;
            let lines = estimate_lines(chars, inner_w, size);
            let mut layout = blank_layout(size, body.line_height);
            layout.content_h = lines as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = inner_w;
            layout
        }
        DisplayKind::Frontmatter | DisplayKind::Raw => {
            let size = if matches!(block.kind, DisplayKind::Frontmatter) {
                body.size * 0.875
            } else {
                body.size
            };
            let lines = estimate_lines(chars, avail, size);
            let mut layout = blank_layout(size, body.line_height);
            layout.content_h = lines as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout
        }
        DisplayKind::ThematicBreak => {
            let height = 25.0 * z;
            let mut layout = blank_layout(body.size, height);
            layout.height = height;
            layout.top_pad = 12.5 * z;
            layout.text_x = base;
            layout.inner_w = avail;
            layout
        }
        DisplayKind::Paragraph => {
            if block.image.is_some() {
                let h = 120.0
                    + if block.image.as_ref().is_some_and(|m| !m.alt.is_empty()) {
                        8.0 * z + body.line_height
                    } else {
                        0.0
                    };
                let mut layout = blank_layout(body.size, body.line_height);
                layout.height = h;
                layout.content_h = h;
                layout.text_x = base;
                layout.inner_w = avail;
                layout
            } else {
                let lines = estimate_lines(chars, avail, body.size);
                let mut layout = blank_layout(body.size, body.line_height);
                layout.content_h = lines as f32 * body.line_height;
                layout.height = layout.content_h;
                layout.text_x = base;
                layout.inner_w = avail;
                layout
            }
        }
    };
    layout.font_size = layout.font_size.max(1.0);
    layout
}

fn estimate_lines(chars: usize, inner_w: f32, size: f32) -> usize {
    let per_line = (inner_w / (size * 0.85).max(1.0)).max(1.0);
    ((chars as f32) / per_line).ceil().max(1.0) as usize
}
