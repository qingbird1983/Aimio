//! 大文档（≥ [`HEAVY_DOC_BYTES`]）编辑页降级：离屏块用估算高度占位，滚入视口附近
//! 或光标所在块再真实排版（只布局可见区，避免打开 1MB 文档时全量排版卡顿）。

use super::display::{DisplayBlock, DisplayKind};
use super::layout::BlockLayout;
use crate::preview::document_theme::ReadingStyle;

/// 大文档降级阈值：512KB（W5 定）。
pub(crate) const HEAVY_DOC_BYTES: usize = 512 * 1024;

/// 估算块高与基础字段（不可绘制：spans/lines 为空，滚入视口后替换为真实布局）。
pub(crate) fn estimate_layout(
    block: &DisplayBlock,
    style: &ReadingStyle,
    width: f32,
    first: bool,
) -> BlockLayout {
    let typo = style.typo;
    let body = typo.body;
    let gap = typo.block_gap;
    let base_x = block.quote_depth as f32 * (typo.quote.bar_width + typo.quote.gap)
        + block.list_depth as f32 * typo.list.indent;
    let chars = block.text.chars().count();
    let z = (body.size / 16.0).max(0.75);
    let (size, line_h, text_x, top, bottom, lines) = match block.kind {
        DisplayKind::Heading(level) => {
            let spec = typo.heading_at(level.clamp(1, 6), first);
            let inner = (width - base_x).max(40.0);
            let lines = estimate_lines(chars, inner, spec.size);
            (
                spec.size,
                spec.line_height,
                base_x,
                spec.top,
                spec.bottom,
                lines,
            )
        }
        DisplayKind::Code => {
            let lines = block.text.matches('\n').count() + 1;
            let top = 20.0 * z + 12.0 * z;
            (
                typo.code.size,
                typo.code.line_height,
                base_x + 14.0 * z,
                top,
                12.0 * z,
                lines,
            )
        }
        DisplayKind::Source(_) => {
            let lines = block.text.matches('\n').count() + 1;
            let pad = 10.0 * z;
            (
                typo.code.size * 0.95,
                typo.code.line_height,
                base_x + 12.0 * z,
                pad,
                pad,
                lines,
            )
        }
        DisplayKind::Raw => {
            let inner = (width - base_x - 4.0).max(40.0);
            let size = typo.code.size * 0.95;
            let lines = estimate_lines(chars, inner, size);
            (size, typo.code.line_height, base_x + 2.0, 2.0, 0.0, lines)
        }
        DisplayKind::TableCell => {
            let spec = typo.table;
            let layout = BlockLayout {
                height: spec.min_row_height,
                top_pad: 0.0,
                text_x: base_x + spec.pad_x,
                content_h: 0.0,
                font_size: spec.size,
                line_h: spec.line_height,
                spans: Vec::new(),
                lines: Vec::new(),
                card: false,
                card_x: 0.0,
                card_w: 0.0,
                card_pad_y: 0.0,
                cell_h: spec.min_row_height,
                preview_h: 0.0,
                preview_top: 0.0,
                preview_text: String::new(),
                preview_spans: Vec::new(),
                preview_lines: Vec::new(),
                image: None,
            };
            return layout;
        }
        DisplayKind::ThematicBreak => (body.size, 24.0, base_x, 12.0, 12.0, 0),
        DisplayKind::Paragraph => {
            let inner = (width - base_x).max(40.0);
            let lines = estimate_lines(chars, inner, body.size);
            (body.size, body.line_height, base_x, 0.0, 0.0, lines)
        }
    };
    BlockLayout {
        height: top + lines as f32 * line_h + bottom + gap,
        top_pad: top,
        text_x,
        content_h: lines as f32 * line_h,
        font_size: size,
        line_h,
        spans: Vec::new(),
        lines: Vec::new(),
        card: false,
        card_x: 0.0,
        card_w: 0.0,
        card_pad_y: 0.0,
        cell_h: 0.0,
        preview_h: 0.0,
        preview_top: 0.0,
        preview_text: String::new(),
        preview_spans: Vec::new(),
        preview_lines: Vec::new(),
        image: None,
    }
}

fn estimate_lines(chars: usize, inner_w: f32, size: f32) -> usize {
    let per_line = (inner_w / (size * 0.85).max(1.0)).max(1.0);
    ((chars as f32) / per_line).ceil().max(1.0) as usize
}
