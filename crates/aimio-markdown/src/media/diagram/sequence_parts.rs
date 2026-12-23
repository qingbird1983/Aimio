//! 时序图绘制辅助（自 `sequence.rs` 拆出守 600 行，审计 28·13）：
//! 消息行、注释框、参与者框、背景层与帧标签。数值与行为与原内联实现完全一致。

use crate::media::diagram::Rect;
use crate::ports::TextEngine;
use crate::render::diagram::DiagramStyle;
use crate::scene::Color;

use super::super::layout::{
    DrawItem, TextBlock, dashed_lines, push_centered_block, push_sequence_head, segments,
};
use super::super::parse::{Arrow, Sequence, Side};
use crate::render::diagram::DiagramSpec;

/// loop/alt 框（布局期栈状态，绘制前收口成 completed_frames）。
pub(super) struct Frame {
    pub(super) kind: String,
    pub(super) label: String,
    pub(super) top: f32,
    pub(super) bottom: f32,
    pub(super) dividers: Vec<(f32, String)>,
    pub(super) min_actor: usize,
    pub(super) max_actor: usize,
    pub(super) touched: bool,
}

/// 一条消息行（自环或跨列：线 + 箭头 + 文本），返回该行推进的高度。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_message(
    items: &mut Vec<DrawItem>,
    x: &[f32],
    block: Option<&TextBlock>,
    spec: &DiagramSpec,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
    from: usize,
    to: usize,
    dotted: bool,
    arrow: Arrow,
    both: bool,
    y: f32,
) -> f32 {
    let dc = &colors.diagram;
    let block_h = block.map_or(0.0, |b| b.height);
    let row = spec.message_row.max(block_h + 18.0);
    let line_y = y + if block_h > 0.0 { block_h + 6.0 } else { 14.0 };
    let (x1, x2) = (x[from], x[to]);
    if from == to {
        let left = x1 + 6.0;
        let loop_points = vec![
            (left, y + 2.0),
            (left + 26.0, y + 2.0),
            (left + 26.0, y + 18.0),
            (left + 8.0, y + 18.0),
        ];
        let lines = if dotted {
            dashed_lines(&loop_points, 3.0, 2.0)
        } else {
            segments(&loop_points, false)
        };
        items.push(DrawItem::Lines {
            lines,
            width: 1.25,
            color: dc.edge,
        });
        push_sequence_head(
            items,
            (left + 6.0, y + 18.0),
            (left + 12.0, y + 18.0),
            6.0,
            arrow,
            dc.edge,
            1.25,
        );
        if let Some(block) = block {
            let cy = y + 12.0;
            items.push(DrawItem::Text {
                x: left + 34.0,
                baseline: cy + block.line_height * 0.35,
                text: block
                    .lines
                    .iter()
                    .map(|(line, _)| line.clone())
                    .collect::<Vec<_>>()
                    .join(" "),
                size: block.size,
                color: colors.text,
                bold: false,
                background: None,
            });
        }
    } else {
        let (tip, from_point) = ((x2, line_y), (x1, line_y));
        let lines = if dotted {
            dashed_lines(&[(x1, line_y), (x2, line_y)], 5.0, 3.0)
        } else {
            segments(&[(x1, line_y), (x2, line_y)], false)
        };
        items.push(DrawItem::Lines {
            lines,
            width: 1.25,
            color: dc.edge,
        });
        push_sequence_head(items, tip, from_point, 7.0, arrow, dc.edge, 1.25);
        if both {
            push_sequence_head(items, (x1, line_y), (x2, line_y), 7.0, arrow, dc.edge, 1.25);
        }
        if let Some(block) = block {
            push_centered_block(
                items,
                block,
                (x1 + x2) / 2.0,
                y + block_h / 2.0,
                colors.text,
                false,
                None,
                system,
            );
        }
    }
    row
}

/// 一条注释框，返回该行推进的高度（原 Note 分支；空文本已由调用方跳过）。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_note(
    items: &mut Vec<DrawItem>,
    x: &[f32],
    block: &TextBlock,
    spec: &DiagramSpec,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
    side: Side,
    a: usize,
    b: usize,
    y: f32,
) -> f32 {
    let dc = &colors.diagram;
    let (bw, bh) = (block.width + 16.0, block.height + 10.0);
    let cx = match side {
        Side::Over => (x[a] + x[b]) / 2.0,
        Side::Left => x[a] - 8.0 - bw / 2.0,
        Side::Right => x[a] + 8.0 + bw / 2.0,
    };
    let rect = Rect::new(cx - bw / 2.0, y, bw, bh);
    items.push(DrawItem::Fill {
        rect,
        radius: 4.0,
        color: dc.note_fill,
    });
    items.push(DrawItem::Outline {
        rect,
        radius: 4.0,
        width: 1.0,
        color: dc.note_border,
    });
    push_centered_block(
        items,
        block,
        cx,
        y + bh / 2.0,
        colors.text,
        false,
        None,
        system,
    );
    bh.max(spec.note_row) + 8.0
}

/// 参与者框（顶部与底部同一份绘制；原 `layout_sequence` 两处内联循环）。
#[allow(clippy::too_many_arguments)]
pub(super) fn push_actor_boxes(
    items: &mut Vec<DrawItem>,
    seq: &Sequence,
    labels: &[TextBlock],
    boxes: &[(f32, f32)],
    x: &[f32],
    top: f32,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
) {
    for (i, &(bw, bh)) in boxes.iter().enumerate() {
        let rect = Rect::new(x[i] - bw / 2.0, top, bw, bh);
        let radius = if seq.actors[i].person {
            rect.h / 2.0
        } else {
            6.0
        };
        items.push(DrawItem::Fill {
            rect,
            radius,
            color: colors.diagram.node_fill,
        });
        items.push(DrawItem::Outline {
            rect,
            radius,
            width: 1.25,
            color: colors.diagram.node_border,
        });
        push_centered_block(
            items,
            &labels[i],
            x[i],
            top + bh / 2.0,
            colors.text,
            false,
            None,
            system,
        );
    }
}

/// 背景层：生命线、激活条、loop/alt 框与分隔线（原内联段）。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_back_layer(
    back: &mut Vec<DrawItem>,
    x: &[f32],
    bars: &[(usize, f32, f32)],
    completed_frames: &[Frame],
    lifeline_top: f32,
    footer_top: f32,
    spec: &DiagramSpec,
    colors: &DiagramStyle,
    page_bg: Color,
) {
    let dc = &colors.diagram;
    let n = x.len();
    for &column_x in x {
        let lifeline = dashed_lines(
            &[(column_x, lifeline_top), (column_x, footer_top)],
            4.0,
            3.0,
        );
        back.push(DrawItem::Lines {
            lines: lifeline,
            width: 1.0,
            color: dc.edge,
        });
    }
    for &(actor, top, end) in bars {
        let rect = Rect::new(
            x[actor] - spec.activation_width / 2.0,
            top,
            spec.activation_width,
            (end - top).max(8.0),
        );
        back.push(DrawItem::Fill {
            rect,
            radius: 2.0,
            color: dc.node_fill,
        });
        back.push(DrawItem::Outline {
            rect,
            radius: 2.0,
            width: 1.0,
            color: dc.node_border,
        });
    }
    for frame in completed_frames {
        let (left_actor, right_actor) = if frame.touched {
            (frame.min_actor.min(n - 1), frame.max_actor.min(n - 1))
        } else {
            (0, n - 1)
        };
        let left = x[left_actor] - 34.0;
        let right = x[right_actor] + 34.0;
        let top = frame.top;
        let end = frame.bottom.max(top + 20.0);
        let rect = Rect::new(left, top, (right - left).max(60.0), end - top);
        let lines = dashed_lines(
            &[
                (rect.x, rect.y),
                (rect.x + rect.w, rect.y),
                (rect.x + rect.w, rect.y + rect.h),
                (rect.x, rect.y + rect.h),
                (rect.x, rect.y),
            ],
            5.0,
            3.0,
        );
        back.push(DrawItem::Lines {
            lines,
            width: 1.0,
            color: dc.frame,
        });
        let label = frame_label(&frame.kind, &frame.label);
        if !label.is_empty() {
            back.push(DrawItem::Text {
                x: rect.x + 8.0,
                baseline: rect.y + 14.0,
                text: label,
                size: spec.edge_label_size,
                color: colors.caption,
                bold: true,
                background: Some(page_bg),
            });
        }
        for (divider_y, text) in &frame.dividers {
            if !text.is_empty() {
                back.push(DrawItem::Lines {
                    lines: dashed_lines(
                        &[(rect.x, *divider_y), (rect.x + rect.w, *divider_y)],
                        5.0,
                        3.0,
                    ),
                    width: 1.0,
                    color: dc.frame,
                });
                back.push(DrawItem::Text {
                    x: rect.x + 8.0,
                    baseline: *divider_y + 14.0,
                    text: format!("[{text}]"),
                    size: spec.edge_label_size,
                    color: colors.caption,
                    bold: false,
                    background: Some(page_bg),
                });
            }
        }
    }
}

pub(super) fn single(text: &str, size: f32, system: &dyn TextEngine) -> TextBlock {
    super::super::layout::single_line(text, size, system)
}

pub(super) fn frame_label(kind: &str, label: &str) -> String {
    if label.is_empty() {
        format!("[{kind}]")
    } else {
        format!("[{kind} {label}]")
    }
}
