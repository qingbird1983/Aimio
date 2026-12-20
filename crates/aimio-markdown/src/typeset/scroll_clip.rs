//! 横向滚动区的绘制项平移与裁剪（Phase-12 W2：宽表 / 不折行代码）。
//!
//! 只处理完全落在 `ScrollRegion` 内的项（跨越区域外的卡片底/表头保持原位）；
//! 文本按整字裁到可视区，矩形项与可视区求交，位图/公式部分出界时整体隐藏。

use super::text::TextEngineExt;
use crate::ports::TextEngine;
use crate::scene::{FontSpec as Font, Rect};

use super::types::{Item, ScrollRegion};

fn in_region_y(item: &Item, y0: f32, y1: f32) -> bool {
    match item {
        Item::Text { baseline_y, .. } | Item::Math { baseline_y, .. } => {
            *baseline_y >= y0 && *baseline_y <= y1
        }
        Item::Mermaid { y, .. } => *y >= y0 && *y <= y1,
        Item::Ring { center, .. } => center.1 >= y0 && center.1 <= y1,
        Item::Fill { rect, .. }
        | Item::FillCorners { rect, .. }
        | Item::Border { rect, .. }
        | Item::Image { rect, .. }
        | Item::Link { rect, .. }
        | Item::Task { rect, .. }
        | Item::Checkbox { rect, .. }
        | Item::Icon { rect, .. }
        | Item::NativeIcon { rect, .. }
        | Item::Label { rect, .. }
        | Item::A11yImage { rect, .. }
        | Item::Action { rect, .. } => rect.y >= y0 - 0.5 && rect.y + rect.height <= y1 + 0.5,
    }
}

fn fully_inside(rect: &Rect, min_x: f32, max_x: f32) -> bool {
    rect.x >= min_x - 0.5 && rect.x + rect.width <= max_x + 0.5
}

fn move_rect(rect: &mut Rect, dx: f32) {
    rect.x -= dx;
}

/// 与可视区求交；返回是否仍有可见部分。
fn clip_rect(rect: &mut Rect, min_x: f32, max_x: f32) -> bool {
    let x0 = rect.x.max(min_x);
    let x1 = (rect.x + rect.width).min(max_x);
    if x1 - x0 <= 0.05 {
        return false;
    }
    rect.x = x0;
    rect.width = x1 - x0;
    true
}

/// 整字裁剪文本到 `[min_x, max_x]`：返回新的绘制 x 与可见文字。
fn clip_text(
    text: &str,
    x: f32,
    font: Font,
    min_x: f32,
    max_x: f32,
    engine: &dyn TextEngine,
) -> Option<(f32, String)> {
    if x >= min_x && x + engine.width(font, text) <= max_x {
        return Some((x, text.to_owned()));
    }
    let mut start: Option<usize> = None;
    let mut end = 0usize;
    for (index, ch) in text.char_indices() {
        let next = index + ch.len_utf8();
        let w = engine.width(font, &text[..next]);
        if start.is_none() && x + w > min_x {
            start = Some(index);
        }
        if x + w <= max_x {
            end = next;
        }
    }
    let start = start?;
    if end <= start {
        return None;
    }
    let lead = engine.width(font, &text[..start]);
    Some((x + lead, text[start..end].to_owned()))
}

/// 滚动区内的无障碍叶矩形随横向滚动平移（只移动 x，保留节点供读屏跟踪）。
pub(super) fn apply_leaves(
    leaves: &mut [super::types::LeafBox],
    scrolls: &[ScrollRegion],
    dx: f32,
) {
    if dx == 0.0 || scrolls.is_empty() {
        return;
    }
    for leaf in leaves {
        let inside = scrolls.iter().any(|region| {
            leaf.rect.y >= region.rect.y - 0.5
                && leaf.rect.y + leaf.rect.height <= region.rect.y + region.rect.height + 0.5
        });
        if inside {
            leaf.rect.x -= dx;
        }
    }
}

/// 对已排版绘制项应用横向滚动位移 `dx` 并按各滚动区裁剪。
pub(super) fn apply(
    items: &mut Vec<Item>,
    scrolls: &[ScrollRegion],
    dx: f32,
    engine: &dyn TextEngine,
) {
    if dx == 0.0 || scrolls.is_empty() {
        return;
    }
    for region in scrolls {
        let min_x = region.rect.x;
        let max_x = region.rect.x + region.rect.width;
        let y0 = region.rect.y;
        let y1 = region.rect.y + region.rect.height;
        items.retain_mut(|item| {
            if !in_region_y(item, y0, y1) {
                return true;
            }
            match item {
                Item::Text { x, text, font, .. } => {
                    let nx = *x - dx;
                    match clip_text(text, nx, *font, min_x, max_x, engine) {
                        Some((cx, clipped)) => {
                            *x = cx;
                            *text = clipped;
                            true
                        }
                        None => false,
                    }
                }
                Item::Fill { rect, .. }
                | Item::FillCorners { rect, .. }
                | Item::Border { rect, .. } => {
                    move_rect(rect, dx);
                    clip_rect(rect, min_x, max_x)
                }
                Item::Image { rect, .. } => {
                    move_rect(rect, dx);
                    fully_inside(rect, min_x, max_x)
                }
                Item::Checkbox { rect, .. }
                | Item::Icon { rect, .. }
                | Item::NativeIcon { rect, .. }
                | Item::Label { rect, .. }
                | Item::A11yImage { rect, .. }
                | Item::Task { rect, .. }
                | Item::Action { rect, .. } => {
                    move_rect(rect, dx);
                    fully_inside(rect, min_x, max_x)
                }
                Item::Link { rect, .. } => {
                    move_rect(rect, dx);
                    rect.x < max_x && rect.x + rect.width > min_x
                }
                Item::Ring { center, radius, .. } => {
                    center.0 -= dx;
                    center.0 + *radius > min_x && center.0 - *radius < max_x
                }
                Item::Math { x, rect, .. } => {
                    *x -= dx;
                    move_rect(rect, dx);
                    *x >= min_x - 1.0 && *x <= max_x
                }
                Item::Mermaid { x, .. } => {
                    *x -= dx;
                    *x >= min_x - 1.0 && *x <= max_x
                }
            }
        });
    }
}
