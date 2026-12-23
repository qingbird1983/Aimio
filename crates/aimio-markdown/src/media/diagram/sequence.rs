//! 时序图布局与绘制项：参与者框/生命线、消息/激活条、注释、loop/alt 框与分隔线。
//!
//! 布局思路参考 plinth-typeset `diagram/sequence.rs`（Apache-2.0，见 licenses/plinth/）；实现自研。

use crate::ports::TextEngine;
use crate::render::diagram::DiagramStyle;
use crate::scene::Color;

use super::layout::{DrawItem, TextBlock, push_centered_block, shift_to_margin, wrap_text};
use super::parse::{Event, Sequence, Side};
use crate::render::diagram::DiagramSpec;

/// 拆分文件：消息/注释/参与者框/背景层的绘制辅助（审计 28·13，守单文件 600 行）。
#[path = "sequence_parts.rs"]
mod parts;

use parts::Frame;
use parts::{draw_back_layer, draw_message, draw_note, frame_label, push_actor_boxes, single};

pub(super) fn layout_sequence(
    seq: &Sequence,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
    page_bg: Color,
) -> (Vec<DrawItem>, f32, f32) {
    let spec = &colors.typo.diagram;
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

    // 事件文字（消息/注释/框标签）与列 x 布局（提取子函数，审计 28·13）。
    let texts = event_texts(seq, spec, system);
    let x = column_x(seq, &texts, &boxes, n);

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
    push_actor_boxes(
        &mut items, seq, &labels, &boxes, &x, box_top, colors, system,
    );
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
                touch(&mut frames, (*from).min(*to), (*from).max(*to));
                let row = draw_message(
                    &mut items,
                    &x,
                    block.as_ref(),
                    spec,
                    colors,
                    system,
                    *from,
                    *to,
                    *dotted,
                    *arrow,
                    *both,
                    y,
                );
                // 激活状态变化：`A->>+B` / `A->>-B`。
                if let Some(on) = activate {
                    let actor = *to;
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
                y += draw_note(
                    &mut items, &x, block, spec, colors, system, *side, *a, *b, y,
                );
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

    // 背景层：生命线、激活条、框（提取子函数，审计 28·13）。
    draw_back_layer(
        &mut back,
        &x,
        &bars,
        &completed_frames,
        lifeline_top,
        footer_top,
        spec,
        colors,
        page_bg,
    );
    // 底部参与者框(与顶部一致;生命线终点落在框顶)。
    push_actor_boxes(
        &mut items, seq, &labels, &boxes, &x, footer_top, colors, system,
    );
    back.extend(items);
    let (width, height) = shift_to_margin(&mut back, spec.margin, system);
    (back, width, height)
}

/// 事件文字预排（消息编号/注释/框标签/分隔线；原 `layout_sequence` 内联段）。
fn event_texts(
    seq: &Sequence,
    spec: &DiagramSpec,
    system: &dyn TextEngine,
) -> Vec<Option<TextBlock>> {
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
    texts
}

/// 列 x：先按参与者框宽排，再按跨列消息/注释文本宽度向右扩张（原内联段）。
fn column_x(
    seq: &Sequence,
    texts: &[Option<TextBlock>],
    boxes: &[(f32, f32)],
    n: usize,
) -> Vec<f32> {
    let mut x = vec![0.0f32; n];
    x[0] = boxes[0].0 / 2.0;
    for i in 1..n {
        x[i] = x[i - 1] + boxes[i - 1].0 / 2.0 + 20.0 + boxes[i].0 / 2.0;
    }
    let mut needs: Vec<(usize, usize, f32)> = Vec::new();
    for (event, block) in seq.events.iter().zip(texts) {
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
    x
}
