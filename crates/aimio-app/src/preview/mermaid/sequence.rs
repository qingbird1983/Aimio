//! 时序图布局与绘制项：参与者框/生命线、消息/激活条、注释、loop/alt 框与分隔线。
//!
//! 布局思路参考 plinth-typeset `diagram/sequence.rs`（Apache-2.0，见 licenses/plinth/）；实现自研。

use cpui::{Color, FontSystem, Rect};

use super::layout::{
    DrawItem, TextBlock, dashed_lines, push_centered_block, push_sequence_head, segments,
    shift_to_margin, wrap_text,
};
use super::parse::{Event, Sequence, Side};
use crate::preview::document_theme::{DocumentColors, TYPOGRAPHY};

struct Frame {
    kind: String,
    label: String,
    top: f32,
    bottom: f32,
    dividers: Vec<(f32, String)>,
    min_actor: usize,
    max_actor: usize,
    touched: bool,
}

pub(super) fn layout_sequence(
    seq: &Sequence,
    colors: &DocumentColors,
    system: &FontSystem,
    page_bg: Color,
) -> (Vec<DrawItem>, f32, f32) {
    let spec = &TYPOGRAPHY.diagram;
    let dc = &colors.diagram;
    let n = seq.actors.len();
    if n == 0 {
        return (Vec::new(), 1.0, 1.0);
    }
    // 参与者框尺寸。
    let labels: Vec<TextBlock> = seq
        .actors
        .iter()
        .map(|actor| wrap_text(&actor.label, spec.font_size, spec.message_label_max, system))
        .collect();
    let boxes: Vec<(f32, f32)> = labels
        .iter()
        .zip(&seq.actors)
        .map(|(label, actor)| {
            let w = (label.width + 24.0).max(72.0);
            let h = if actor.person {
                spec.actor_box_height + 6.0
            } else {
                spec.actor_box_height
            }
            .max(label.height + 16.0);
            (w, h)
        })
        .collect();
    let box_h = boxes.iter().map(|(_, h)| *h).fold(0.0f32, f32::max);

    // 事件文字（消息/注释/框标签）。
    let mut number = 0usize;
    let mut texts: Vec<Option<TextBlock>> = Vec::with_capacity(seq.events.len());
    for event in &seq.events {
        let block = match event {
            Event::Message { text, .. } => {
                number += 1;
                let shown = if seq.numbered && !text.is_empty() {
                    format!("{number}. {text}")
                } else if seq.numbered {
                    format!("{number}.")
                } else {
                    text.clone()
                };
                if shown.is_empty() {
                    None
                } else {
                    Some(wrap_text(
                        &shown,
                        spec.font_size,
                        spec.message_label_max,
                        system,
                    ))
                }
            }
            Event::Note { text, .. } => {
                if text.is_empty() {
                    None
                } else {
                    Some(wrap_text(
                        text,
                        spec.font_size,
                        spec.message_label_max,
                        system,
                    ))
                }
            }
            Event::Begin(kind, label) => Some(single(
                &frame_label(kind, label),
                spec.edge_label_size,
                system,
            )),
            Event::Divide(label) => {
                if label.is_empty() {
                    None
                } else {
                    Some(single(&format!("[{label}]"), spec.edge_label_size, system))
                }
            }
            _ => None,
        };
        texts.push(block);
    }

    // 列 x：先按参与者框宽排，再按跨列消息/注释文本宽度向右扩张。
    let mut x = vec![0.0f32; n];
    x[0] = boxes[0].0 / 2.0;
    for i in 1..n {
        x[i] = x[i - 1] + boxes[i - 1].0 / 2.0 + 20.0 + boxes[i].0 / 2.0;
    }
    let mut needs: Vec<(usize, usize, f32)> = Vec::new();
    for (event, block) in seq.events.iter().zip(&texts) {
        let width = block.as_ref().map_or(0.0, |b| b.width);
        match event {
            Event::Message { from, to, .. } if from != to => {
                let (a, b) = ((*from).min(*to), (*from).max(*to));
                needs.push((a, b, width + 24.0));
            }
            Event::Note {
                side: Side::Right,
                actors: (a, _),
                ..
            } if a + 1 < n => needs.push((*a, *a + 1, width + 28.0)),
            Event::Note {
                side: Side::Left,
                actors: (a, _),
                ..
            } if *a > 0 => needs.push((*a - 1, *a, width + 28.0)),
            Event::Note {
                side: Side::Over,
                actors: (a, b),
                ..
            } if a != b => {
                let (a, b) = ((*a).min(*b), (*a).max(*b));
                needs.push((a, b, width + 24.0));
            }
            _ => {}
        }
    }
    needs.sort_by_key(|&(a, b, _)| (b, a));
    for &(a, b, need) in &needs {
        if b >= n {
            continue;
        }
        let short = need - (x[b] - x[a]);
        if short > 0.0 {
            for value in &mut x[b..] {
                *value += short;
            }
        }
    }

    let mut back: Vec<DrawItem> = Vec::new();
    let mut items: Vec<DrawItem> = Vec::new();
    let mid_actor = (x[0] + x[n - 1]) / 2.0;
    let mut y = 0.0f32;
    if let Some(title) = &seq.title {
        let block = single(title, spec.font_size * 1.1, system);
        push_centered_block(
            &mut items,
            &block,
            mid_actor,
            block.height / 2.0,
            colors.text,
            true,
            None,
            system,
        );
        y = block.height + 12.0;
    }
    // 参与者框。
    let box_top = y;
    for i in 0..n {
        let (bw, bh) = boxes[i];
        let rect = Rect::new(x[i] - bw / 2.0, box_top, bw, bh);
        let radius = if seq.actors[i].person {
            rect.h / 2.0
        } else {
            6.0
        };
        items.push(DrawItem::Fill {
            rect,
            radius,
            color: dc.node_fill,
        });
        items.push(DrawItem::Outline {
            rect,
            radius,
            width: 1.25,
            color: dc.node_border,
        });
        push_centered_block(
            &mut items,
            &labels[i],
            x[i],
            box_top + bh / 2.0,
            colors.text,
            false,
            None,
            system,
        );
    }
    let lifeline_top = box_top + box_h;
    y = lifeline_top + 18.0;

    let mut frames: Vec<Frame> = Vec::new();
    let mut completed_frames: Vec<Frame> = Vec::new();
    let mut activation_starts: Vec<Vec<f32>> = vec![Vec::new(); n];
    let mut bars: Vec<(usize, f32, f32)> = Vec::new();
    let touch = |frames: &mut Vec<Frame>, a: usize, b: usize| {
        for frame in frames.iter_mut() {
            if !frame.touched {
                frame.min_actor = a;
                frame.max_actor = b;
                frame.touched = true;
            } else {
                frame.min_actor = frame.min_actor.min(a);
                frame.max_actor = frame.max_actor.max(b);
            }
        }
    };

    for (event, block) in seq.events.iter().zip(texts.iter()) {
        match event {
            Event::Message {
                from,
                to,
                dotted,
                arrow,
                both,
                activate,
                ..
            } => {
                let from = *from;
                let to = *to;
                touch(&mut frames, from.min(to), from.max(to));
                let block_h = block.as_ref().map_or(0.0, |b| b.height);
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
                    let lines = if *dotted {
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
                        &mut items,
                        (left + 6.0, y + 18.0),
                        (left + 12.0, y + 18.0),
                        6.0,
                        *arrow,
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
                    let lines = if *dotted {
                        dashed_lines(&[(x1, line_y), (x2, line_y)], 5.0, 3.0)
                    } else {
                        segments(&[(x1, line_y), (x2, line_y)], false)
                    };
                    items.push(DrawItem::Lines {
                        lines,
                        width: 1.25,
                        color: dc.edge,
                    });
                    push_sequence_head(&mut items, tip, from_point, 7.0, *arrow, dc.edge, 1.25);
                    if *both {
                        push_sequence_head(
                            &mut items,
                            (x1, line_y),
                            (x2, line_y),
                            7.0,
                            *arrow,
                            dc.edge,
                            1.25,
                        );
                    }
                    if let Some(block) = block {
                        push_centered_block(
                            &mut items,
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
                // 激活状态变化：`A->>+B` / `A->>-B`。
                if let Some(on) = activate {
                    let actor = to;
                    if *on {
                        activation_starts[actor].push(y);
                    } else if let Some(start) = activation_starts[actor].pop() {
                        bars.push((actor, start, y + row));
                    }
                }
                y += row;
            }
            Event::Note {
                side,
                actors: (a, b),
                ..
            } => {
                touch(&mut frames, (*a).min(*b), (*a).max(*b));
                let Some(block) = block else {
                    y += 8.0;
                    continue;
                };
                let (bw, bh) = (block.width + 16.0, block.height + 10.0);
                let cx = match side {
                    Side::Over => (x[*a] + x[*b]) / 2.0,
                    Side::Left => x[*a] - 8.0 - bw / 2.0,
                    Side::Right => x[*a] + 8.0 + bw / 2.0,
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
                    &mut items,
                    block,
                    cx,
                    y + bh / 2.0,
                    colors.text,
                    false,
                    None,
                    system,
                );
                y += bh.max(spec.note_row) + 8.0;
            }
            Event::Begin(kind, label) => {
                frames.push(Frame {
                    kind: kind.clone(),
                    label: label.clone(),
                    top: y,
                    bottom: y,
                    dividers: Vec::new(),
                    min_actor: usize::MAX,
                    max_actor: 0,
                    touched: false,
                });
                y += 22.0;
            }
            Event::Divide(label) => {
                if let Some(frame) = frames.last_mut() {
                    frame.dividers.push((y, label.clone()));
                }
                y += 18.0;
            }
            Event::End => {
                if let Some(mut frame) = frames.pop() {
                    frame.bottom = y + 4.0;
                    completed_frames.push(frame);
                }
                y += 8.0;
            }
            Event::Activate(actor, on) => {
                if *on {
                    activation_starts[*actor].push(y);
                } else if let Some(start) = activation_starts[*actor].pop() {
                    bars.push((*actor, start, y + 6.0));
                }
            }
        }
    }
    let bottom = y;
    // 未关闭的框补底。
    for mut frame in frames {
        frame.bottom = bottom;
        completed_frames.push(frame);
    }
    // 未闭合的激活条延伸到图底。
    for (actor, stack) in activation_starts.iter_mut().enumerate() {
        while let Some(start) = stack.pop() {
            bars.push((actor, start, bottom));
        }
    }
    let footer_top = bottom + 14.0;

    // 背景层：生命线、激活条、框。
    for &column_x in &x {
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
    for &(actor, top, end) in &bars {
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
    for frame in &completed_frames {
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
    // 底部参与者框(与顶部一致;生命线终点落在框顶)。
    for i in 0..n {
        let (bw, bh) = boxes[i];
        let rect = Rect::new(x[i] - bw / 2.0, footer_top, bw, bh);
        let radius = if seq.actors[i].person {
            rect.h / 2.0
        } else {
            6.0
        };
        items.push(DrawItem::Fill {
            rect,
            radius,
            color: dc.node_fill,
        });
        items.push(DrawItem::Outline {
            rect,
            radius,
            width: 1.25,
            color: dc.node_border,
        });
        push_centered_block(
            &mut items,
            &labels[i],
            x[i],
            footer_top + bh / 2.0,
            colors.text,
            false,
            None,
            system,
        );
    }
    back.extend(items);
    let (width, height) = shift_to_margin(&mut back, spec.margin, system);
    (back, width, height)
}

fn single(text: &str, size: f32, system: &FontSystem) -> TextBlock {
    super::layout::single_line(text, size, system)
}

fn frame_label(kind: &str, label: &str) -> String {
    if label.is_empty() {
        format!("[{kind}]")
    } else {
        format!("[{kind} {label}]")
    }
}
