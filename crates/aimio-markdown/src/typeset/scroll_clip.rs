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
///
/// 宽度按单字符逐个累加（与 `inline_query::hit_line` 同口径，一次 O(n)）；
/// 审计 27·2：此前对每个字符测量整个前缀，横向滚动的长行每帧 O(n²)。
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
    let mut acc = 0.0f32;
    let mut start: Option<(usize, f32)> = None;
    let mut end = 0usize;
    for (index, ch) in text.char_indices() {
        let mut buf = [0u8; 4];
        let w = engine.measure(ch.encode_utf8(&mut buf), &font);
        acc += w;
        if start.is_none() && x + acc > min_x {
            start = Some((index, acc - w));
        }
        if x + acc <= max_x {
            end = index + ch.len_utf8();
        }
    }
    let (start, lead) = start?;
    if end <= start {
        return None;
    }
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

/// 滚动区内的行盒随横向滚动平移（x），使 `query` 命中/光标与裁剪后的绘制一致。
pub(super) fn apply_lines(lines: &mut [super::types::LaidLine], scrolls: &[ScrollRegion], dx: f32) {
    if dx == 0.0 || scrolls.is_empty() {
        return;
    }
    for line in lines {
        let inside = scrolls.iter().any(|region| {
            line.top >= region.rect.y - 0.5
                && line.top + line.line_h <= region.rect.y + region.rect.height + 0.5
        });
        if inside {
            line.left -= dx;
        }
    }
}

/// 滚动区内的媒体槽随横向滚动平移（矩形/焦点环/按钮/命中盒），使悬停与命中跟绘制一致。
pub(super) fn apply_media(
    media: &mut [super::types::MediaSlot],
    scrolls: &[ScrollRegion],
    dx: f32,
) {
    if dx == 0.0 || scrolls.is_empty() {
        return;
    }
    for slot in media {
        let inside = scrolls.iter().any(|region| {
            slot.rect.y >= region.rect.y - 0.5
                && slot.rect.y + slot.rect.height <= region.rect.y + region.rect.height + 0.5
        });
        if !inside {
            continue;
        }
        for rect in [
            &mut slot.rect,
            &mut slot.chrome_rect,
            &mut slot.hit_rect,
            &mut slot.ring_rect,
        ] {
            rect.x -= dx;
        }
        for button in &mut slot.buttons {
            button.rect.x -= dx;
        }
    }
}

/// 滚动区内完全位于区域中的块级 chrome 随横向滚动平移（表右上复制钮等贴边 chrome 保持原位）。
pub(super) fn apply_chrome(
    chrome: &mut [super::types::BlockChrome],
    scrolls: &[ScrollRegion],
    dx: f32,
) {
    if dx == 0.0 || scrolls.is_empty() {
        return;
    }
    for entry in chrome {
        let rect = entry.rect;
        let inside = scrolls.iter().any(|region| {
            rect.x >= region.rect.x - 0.5
                && rect.x + rect.width <= region.rect.x + region.rect.width + 0.5
                && rect.y >= region.rect.y - 0.5
                && rect.y + rect.height <= region.rect.y + region.rect.height + 0.5
        });
        if inside {
            entry.rect.x -= dx;
            entry.icon_rect.x -= dx;
            entry.text_x -= dx;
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
                Item::Fill { rect, .. } | Item::FillCorners { rect, .. } => {
                    move_rect(rect, dx);
                    clip_rect(rect, min_x, max_x)
                }
                // 视口框（横滚表/卡片外框，宽恰等于滚动区）不随内容平移，否则右边线滚丢。
                Item::Border { rect, .. }
                    if (rect.x - min_x).abs() < 0.5
                        && (rect.width - (max_x - min_x)).abs() < 0.5 =>
                {
                    true
                }
                Item::Border { rect, .. } => {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::FontMetrics;

    struct Monospace {
        /// 累计被测量的字符数（区分 O(n) 与 O(n²)，避免计时抖动）
        counted: std::cell::Cell<usize>,
    }

    impl TextEngine for Monospace {
        fn measure(&self, text: &str, font: &Font) -> f32 {
            let unit = font.size * 0.6;
            self.counted.set(self.counted.get() + text.chars().count());
            text.chars()
                .map(|ch| if ch.is_ascii() { unit } else { unit * 2.0 })
                .sum()
        }

        fn metrics(&self, font: &Font) -> FontMetrics {
            FontMetrics {
                ascent: font.size * 0.8,
                descent: font.size * 0.2,
                line_gap: 0.0,
                x_height: font.size * 0.5,
                cap_height: font.size * 0.7,
                cell: font.size * 0.6,
            }
        }
    }

    /// 审计 27·2：长行横向裁剪按单字符宽度累加（一次 O(n)）；此前逐字符测量
    /// 整个前缀为 O(n²)（10k 字符行 ≈ 5×10⁷ 次字符测量/帧）。同时校验多字节
    /// 边界：裁剪切点必须落在字符边界上。
    #[test]
    fn clip_text_long_line_is_linear_and_multibyte_safe() {
        let font = Font::ui(14.0);
        // ASCII 单字宽 8.4：视口 [60, 120] → 可见第 8~14 个字符（7 个），新 x = 58.8
        let engine = Monospace {
            counted: std::cell::Cell::new(0),
        };
        let line = "x".repeat(10_000);
        let (x, visible) = clip_text(&line, 0.0, font, 60.0, 120.0, &engine).expect("visible");
        // 线性口径 ≈ 快路径整行一次 + 慢路径每字符一次（约 2 万字符）；
        // 平方级口径为 10k 次前缀测量 ≈ 5×10⁷ 字符。
        assert!(
            engine.counted.get() < 100_000,
            "clip must measure O(n) characters, got {}",
            engine.counted.get()
        );
        assert_eq!(visible.chars().count(), 7);
        assert!((x - 58.8).abs() < 0.01);

        // CJK 单字宽 16.8（3 字节）：视口 [20, 40] → 只见第 2 个字符，切在字符边界
        let (x, visible) =
            clip_text(&"中".repeat(100), 0.0, font, 20.0, 40.0, &engine).expect("visible");
        assert_eq!(visible, "中");
        assert!((x - 16.8).abs() < 0.01);
    }
}
