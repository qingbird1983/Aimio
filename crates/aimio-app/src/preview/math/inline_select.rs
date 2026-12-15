//! 自绘行内段落的选区状态与命中测试（按原文偏移存储，复制时回到源 Markdown）。

use std::ops::Range;

use cpui::Rect;

use super::layout::{Line, PlacedKind};

#[derive(Clone, Debug)]
pub(super) struct SelectionState {
    pub(super) anchor: usize,
    pub(super) focus: usize,
    pub(super) dragging: bool,
    pub(super) rect: Rect,
    pub(super) focused: bool,
}

impl Default for SelectionState {
    fn default() -> Self {
        Self {
            anchor: 0,
            focus: 0,
            dragging: false,
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            focused: false,
        }
    }
}

impl SelectionState {
    pub(super) fn range(&self) -> Option<(usize, usize)> {
        let (start, end) = if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        };
        (start < end).then_some((start, end))
    }
}

#[derive(Clone, Copy)]
pub(super) struct PointerInput {
    pub(super) pointer: Option<(f32, f32)>,
    pub(super) pressed: bool,
    pub(super) down: bool,
    pub(super) released: bool,
    pub(super) shift: bool,
}

/// 在绘制前根据指针事件更新选区；返回选区是否变化（供调用方决定重绘）。
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    state: &mut SelectionState,
    input: PointerInput,
    lines: &[Line],
    line_height: f32,
    block_start: usize,
    block_end: usize,
) -> bool {
    let inside = |point: (f32, f32)| {
        state.rect.w > 0.0
            && state.rect.h > 0.0
            && point.0 >= state.rect.x
            && point.0 <= state.rect.right()
            && point.1 >= state.rect.y
            && point.1 <= state.rect.bottom()
    };
    if input.pressed {
        let Some(point) = input.pointer.filter(|&point| inside(point)) else {
            return false;
        };
        let at = hit_test(
            lines,
            line_height,
            point.0 - state.rect.x,
            point.1 - state.rect.y,
            block_start,
            block_end,
        );
        let previous = state.range();
        if input.shift {
            state.focus = at;
        } else {
            state.anchor = at;
            state.focus = at;
        }
        state.dragging = true;
        return previous != state.range();
    }
    if input.released {
        let mut changed = false;
        if state.dragging
            && let Some(point) = input.pointer
        {
            let at = hit_test(
                lines,
                line_height,
                point.0 - state.rect.x,
                point.1 - state.rect.y,
                block_start,
                block_end,
            );
            if at != state.focus {
                state.focus = at;
                changed = true;
            }
        }
        state.dragging = false;
        return changed;
    }
    if input.down && state.dragging {
        let Some(point) = input.pointer else {
            return false;
        };
        let at = hit_test(
            lines,
            line_height,
            point.0 - state.rect.x,
            point.1 - state.rect.y,
            block_start,
            block_end,
        );
        if at != state.focus {
            state.focus = at;
            return true;
        }
    }
    false
}

/// 指针（画布坐标）→ 原文偏移。公式/代码作为不可分割单元，取其中点决定前后。
pub(super) fn hit_test(
    lines: &[Line],
    line_height: f32,
    x: f32,
    y: f32,
    block_start: usize,
    block_end: usize,
) -> usize {
    if lines.is_empty() {
        return block_start;
    }
    let line_height = line_height.max(1.0);
    let index = ((y / line_height).floor().max(0.0) as usize).min(lines.len() - 1);
    let line = &lines[index];
    let last_line = index + 1 == lines.len();
    if line.placed.is_empty() {
        return if last_line { block_end } else { block_start };
    }
    for placed in &line.placed {
        match &placed.kind {
            PlacedKind::Text { text, bounds, .. } => {
                let count = text.chars().count();
                for char_index in 0..count {
                    let x0 = placed.x + bounds.get(char_index).copied().unwrap_or(0.0);
                    let x1 = placed.x + bounds.get(char_index + 1).copied().unwrap_or(placed.w);
                    let range = placed.srcs.get(char_index);
                    let (start, end) = range_bounds(range, block_start);
                    if x < x0 {
                        return if index == 0
                            && line.placed.first().is_some_and(|p| std::ptr::eq(p, placed))
                            && char_index == 0
                        {
                            block_start
                        } else {
                            start
                        };
                    }
                    if x < x1 {
                        return if x < (x0 + x1) * 0.5 { start } else { end };
                    }
                }
            }
            _ => {
                let (start, end) = range_bounds(placed.srcs.first(), block_start);
                if x < placed.x {
                    return if index == 0
                        && line.placed.first().is_some_and(|p| std::ptr::eq(p, placed))
                    {
                        block_start
                    } else {
                        start
                    };
                }
                if x < placed.x + placed.w {
                    return if x < placed.x + placed.w * 0.5 {
                        start
                    } else {
                        end
                    };
                }
            }
        }
    }
    let last = line.placed.last();
    let tail = last
        .and_then(|placed| match &placed.kind {
            PlacedKind::Text { .. } => placed.srcs.last(),
            _ => placed.srcs.first(),
        })
        .map_or(if last_line { block_end } else { block_start }, |range| {
            range.end
        });
    if last_line { block_end } else { tail }
}

fn range_bounds(range: Option<&Range<usize>>, fallback: usize) -> (usize, usize) {
    range.map_or((fallback, fallback), |range| (range.start, range.end))
}
