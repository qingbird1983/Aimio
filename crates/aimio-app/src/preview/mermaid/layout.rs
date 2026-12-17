//! Mermaid 布局公共层：绘制项、文本折行/测量、图宽自适应缩放与分派。
//!
//! 布局算法参考 plinth-typeset `diagram` 思路自研（单位逻辑像素，坐标原点在图左上）。

use cpui::{Color, Font, FontSystem, Rect};

use super::parse::{Arrow, Diagram, Head};
use crate::preview::document_theme::ReadingStyle;

/// 要画的一项（绘制层只消费本枚举；不含任何可交互状态）。
#[derive(Clone, Debug)]
pub(crate) enum DrawItem {
    /// 圆角填充矩形（圆角为 0 时就是矩形）。
    Fill {
        rect: Rect,
        radius: f32,
        color: Color,
    },
    /// 圆角描边矩形。
    Outline {
        rect: Rect,
        radius: f32,
        width: f32,
        color: Color,
    },
    /// 填充多边形（实心箭头、菱形、圆形节点等）。
    Polygon {
        points: Vec<(f32, f32)>,
        color: Color,
    },
    /// 线段集合（折线/虚线/边框）。
    Lines {
        lines: Vec<((f32, f32), (f32, f32))>,
        width: f32,
        color: Color,
    },
    /// 圆角折线（正交连线等）：转角按 `radius` 二次曲线倒圆；`dash` 给定时为 (实, 虚) 虚线。
    Polyline {
        points: Vec<(f32, f32)>,
        radius: f32,
        width: f32,
        color: Color,
        dash: Option<(f32, f32)>,
    },
    /// 单行文字；`background` 给定时画圆角底（如连线标签压在线上）。
    Text {
        x: f32,
        baseline: f32,
        text: String,
        size: f32,
        color: Color,
        bold: bool,
        background: Option<Color>,
    },
}

/// 一张图排好后的全部绘制项（自然尺寸 + 自适应缩放系数）。
#[derive(Clone)]
pub(crate) struct DiagramLayout {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) scale: f32,
    pub(crate) items: Vec<DrawItem>,
}

impl DiagramLayout {
    /// 画布尺寸（已乘缩放）。
    pub(crate) fn canvas_size(&self) -> (f32, f32) {
        (
            (self.width * self.scale).max(1.0),
            (self.height * self.scale).max(1.0),
        )
    }
}

/// 折行后的文字块。
#[derive(Clone)]
pub(crate) struct TextBlock {
    /// (行文字, 行宽)。
    pub(crate) lines: Vec<(String, f32)>,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) line_height: f32,
    pub(crate) size: f32,
}

impl TextBlock {
    pub(crate) fn empty(size: f32) -> TextBlock {
        TextBlock {
            lines: Vec::new(),
            width: 0.0,
            height: 0.0,
            line_height: size * 1.4,
            size,
        }
    }
}

/// 文字折行：按 `max_width` 贪心断行（空格/CJK 可断点；ASCII 单词尽量不拆）。
pub(crate) fn wrap_text(text: &str, size: f32, max_width: f32, system: &FontSystem) -> TextBlock {
    let font = Font::ui(size);
    let line_height = (size * 1.4).max(size + 4.0);
    let mut lines: Vec<(String, f32)> = Vec::new();
    for paragraph in text.split('\n') {
        let paragraph = paragraph.trim_end();
        if paragraph.is_empty() {
            continue;
        }
        let widths: Vec<(char, f32)> = paragraph
            .chars()
            .map(|c| (c, system.measure(font, &c.to_string())))
            .collect();
        let mut current = String::new();
        let mut current_w = 0.0f32;
        let mut last_break: Option<usize> = None;
        for (index, (c, cw)) in widths.iter().enumerate() {
            if c.is_whitespace() {
                // 空格是断点；不放在行尾。
                if !current.is_empty() {
                    last_break = Some(current.len());
                }
                current.push(' ');
                current_w += cw;
                continue;
            }
            let breakable = is_cjk(*c) || is_punct(*c);
            if breakable && !current.is_empty() && !current.ends_with(' ') {
                // 断点记录在当前字符之前（该字符会落到下一行开头）。
                last_break = Some(current.len());
            }
            current.push(*c);
            current_w += cw;
            let overflow = current_w > max_width && current.chars().count() > 1;
            if overflow {
                let split_at = last_break
                    .filter(|&at| at > 0 && at < current.len())
                    .unwrap_or_else(|| {
                        // 没有断点：在最后一个字符前硬切。
                        current
                            .char_indices()
                            .next_back()
                            .map(|(at, _)| at)
                            .unwrap_or(0)
                    });
                let head = current[..split_at].trim_end().to_owned();
                let tail = current[split_at..].trim_start().to_owned();
                if !head.is_empty() {
                    let w = system.measure(font, &head);
                    lines.push((head, w));
                }
                current_w = system.measure(font, &tail);
                current = tail;
                last_break = None;
                let _ = index;
                // 新行若仍超宽（断点远早于溢出点的超长词）：用单字符宽累积一次性
                // 定位每行切点。不再「每切一个字符重测整个尾巴」——那对 64KB 级
                // 无断点词是 O(n²) shaping，首次布局单帧假死数十秒（审计 16·4）。
                if current_w > max_width && current.chars().count() > 1 {
                    let mut line = String::new();
                    let mut line_w = 0.0f32;
                    for c in current.chars() {
                        let cw = system.measure(font, &c.to_string());
                        if line_w + cw > max_width && !line.is_empty() {
                            let w = system.measure(font, &line);
                            lines.push((std::mem::take(&mut line), w));
                            line_w = 0.0;
                        }
                        line.push(c);
                        line_w += cw;
                    }
                    current = line;
                    current_w = system.measure(font, &current);
                }
            }
        }
        let rest = current.trim().to_owned();
        if !rest.is_empty() {
            let w = system.measure(font, &rest);
            lines.push((rest, w));
        }
    }
    if lines.is_empty() {
        return TextBlock::empty(size);
    }
    let width = lines.iter().map(|(_, width)| *width).fold(0.0f32, f32::max);
    let height = lines.len() as f32 * line_height;
    TextBlock {
        lines,
        width,
        height,
        line_height,
        size,
    }
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0x3040..=0x30ff)
}

fn is_punct(c: char) -> bool {
    matches!(
        c,
        ',' | '.' | ';' | ':' | ')' | ']' | '}' | '，' | '。' | '；' | '：' | '）'
    )
}

/// 单行文本块（不折行）。
pub(crate) fn single_line(text: &str, size: f32, system: &FontSystem) -> TextBlock {
    if text.trim().is_empty() {
        return TextBlock::empty(size);
    }
    wrap_text(text, size, f32::MAX, system)
}

/// 文字块的基线在行内的偏移（用字体 ascent/descent 在行高里垂直居中）。
pub(crate) fn baseline_offset(size: f32, line_height: f32, system: &FontSystem) -> f32 {
    let metrics = system.metrics(Font::ui(size));
    (line_height - (metrics.ascent + metrics.descent)) / 2.0 + metrics.ascent
}

/// 把文字块居中画在 `(cx, cy)` 周围（可选底色）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_centered_block(
    items: &mut Vec<DrawItem>,
    block: &TextBlock,
    cx: f32,
    cy: f32,
    color: Color,
    bold: bool,
    background: Option<Color>,
    system: &FontSystem,
) {
    if block.lines.is_empty() {
        return;
    }
    let legend_offset = baseline_offset(block.size, block.line_height, system);
    let top = cy - block.height / 2.0;
    for (index, (line, width)) in block.lines.iter().enumerate() {
        let baseline = top + index as f32 * block.line_height + legend_offset;
        items.push(DrawItem::Text {
            x: cx - width / 2.0,
            baseline,
            text: line.clone(),
            size: block.size,
            color,
            bold,
            background,
        });
    }
}

/// 整张图布局：分派到三种图，按可用宽度统一缩放（只缩小不放大）。
pub(crate) fn layout(
    diagram: &Diagram,
    colors: &ReadingStyle,
    available_width: f32,
    page_bg: Color,
    system: &FontSystem,
) -> DiagramLayout {
    let (items, width, height) = match diagram {
        Diagram::Flow(flow) => super::flow::layout_flow(flow, colors, system, page_bg),
        Diagram::Sequence(seq) => super::sequence::layout_sequence(seq, colors, system, page_bg),
        Diagram::Pie(pie) => super::pie::layout_pie(pie, colors, system),
        Diagram::Class(class) => super::class::layout_class(class, colors, system, page_bg),
        Diagram::State(state) => super::state::layout_state(state, colors, system, page_bg),
        Diagram::Er(er) => super::er::layout_er(er, colors, system, page_bg),
    };
    let width = width.max(1.0);
    let height = height.max(1.0);
    let scale = if available_width > 1.0 && width > available_width {
        (available_width / width).min(1.0)
    } else {
        1.0
    };
    DiagramLayout {
        width,
        height,
        scale,
        items,
    }
}

/// 把折线点列转成线段集合。
pub(crate) fn segments(points: &[(f32, f32)], closed: bool) -> Vec<((f32, f32), (f32, f32))> {
    let mut lines: Vec<((f32, f32), (f32, f32))> =
        points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if closed && points.len() > 2 {
        lines.push((points[points.len() - 1], points[0]));
    }
    lines
}

/// 虚线：把折线切成 dash/gap 线段。
pub(crate) fn dashed_lines(
    points: &[(f32, f32)],
    dash: f32,
    gap: f32,
) -> Vec<((f32, f32), (f32, f32))> {
    let mut out = Vec::new();
    let mut drawing = true;
    let mut remaining = dash;
    for pair in points.windows(2) {
        let (mut x0, mut y0) = pair[0];
        let (x1, y1) = pair[1];
        let (dx, dy) = (x1 - x0, y1 - y0);
        let mut length = (dx * dx + dy * dy).sqrt();
        if length <= f32::EPSILON {
            continue;
        }
        let (ux, uy) = (dx / length, dy / length);
        while length > 0.0 {
            let step = remaining.min(length);
            let (nx, ny) = (x0 + ux * step, y0 + uy * step);
            if drawing {
                out.push(((x0, y0), (nx, ny)));
            }
            x0 = nx;
            y0 = ny;
            length -= step;
            remaining -= step;
            if remaining <= f32::EPSILON {
                drawing = !drawing;
                remaining = if drawing { dash } else { gap };
            }
        }
    }
    out
}

/// 线头绘制（`tip` 在目标端，`from` 是靠近目标的上一个点）。
pub(crate) fn push_head(
    items: &mut Vec<DrawItem>,
    tip: (f32, f32),
    from: (f32, f32),
    size: f32,
    head: Head,
    color: Color,
    width: f32,
) {
    if head == Head::None {
        return;
    }
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length <= f32::EPSILON {
        return;
    }
    let (ux, uy) = (dx / length, dy / length);
    let (px, py) = (-uy, ux);
    let base = (tip.0 - ux * size, tip.1 - uy * size);
    let half = size * 0.45;
    match head {
        Head::Arrow => items.push(DrawItem::Polygon {
            points: vec![
                tip,
                (base.0 + px * half, base.1 + py * half),
                (base.0 - px * half, base.1 - py * half),
            ],
            color,
        }),
        Head::Circle => {
            let center = (tip.0 - ux * size * 0.5, tip.1 - uy * size * 0.5);
            let radius = size * 0.42;
            let points: Vec<(f32, f32)> = (0..12)
                .map(|i| {
                    let angle = std::f32::consts::TAU * i as f32 / 12.0;
                    (
                        center.0 + radius * angle.cos(),
                        center.1 + radius * angle.sin(),
                    )
                })
                .collect();
            items.push(DrawItem::Lines {
                lines: segments(&points, true),
                width,
                color,
            });
        }
        Head::Cross => {
            let center = (tip.0 - ux * size * 0.45, tip.1 - uy * size * 0.45);
            let r = size * 0.38;
            let corners: Vec<(f32, f32)> = (0..4)
                .map(|i| {
                    let angle =
                        std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_2 * i as f32;
                    (center.0 + r * angle.cos(), center.1 + r * angle.sin())
                })
                .collect();
            items.push(DrawItem::Lines {
                lines: segments(&corners, true),
                width,
                color,
            });
        }
        Head::None => {}
    }
}

/// 时序图箭头样式重导出为通用绘制入口（`Arrow` 在 parse 层）。
pub(crate) fn push_sequence_head(
    items: &mut Vec<DrawItem>,
    tip: (f32, f32),
    from: (f32, f32),
    size: f32,
    arrow: Arrow,
    color: Color,
    width: f32,
) {
    let head = match arrow {
        Arrow::Filled => Head::Arrow,
        Arrow::Open => Head::Arrow,
        Arrow::Cross => Head::Cross,
        Arrow::Plain => Head::None,
    };
    if arrow == Arrow::Open {
        // 开放箭头：两笔线不填充。
        let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
        let length = (dx * dx + dy * dy).sqrt();
        if length > f32::EPSILON {
            let (ux, uy) = (dx / length, dy / length);
            let (px, py) = (-uy, ux);
            let base = (tip.0 - ux * size, tip.1 - uy * size);
            let half = size * 0.45;
            items.push(DrawItem::Lines {
                lines: vec![
                    (tip, (base.0 + px * half, base.1 + py * half)),
                    (tip, (base.0 - px * half, base.1 - py * half)),
                ],
                width,
                color,
            });
        }
        return;
    }
    push_head(items, tip, from, size, head, color, width);
}

/// 把所有绘制项整体平移到外边距内，返回平移后的 (宽, 高)（含四边 margin）。
pub(crate) fn shift_to_margin(
    items: &mut [DrawItem],
    margin: f32,
    system: &FontSystem,
) -> (f32, f32) {
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    let mut include = |x: f32, y: f32| {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    };
    for item in items.iter() {
        match item {
            DrawItem::Fill { rect, .. } | DrawItem::Outline { rect, .. } => {
                include(rect.x, rect.y);
                include(rect.x + rect.w, rect.y + rect.h);
            }
            DrawItem::Polygon { points, .. } => {
                for &(x, y) in points {
                    include(x, y);
                }
            }
            DrawItem::Lines { lines, .. } => {
                for &(a, b) in lines {
                    include(a.0, a.1);
                    include(b.0, b.1);
                }
            }
            DrawItem::Polyline { points, .. } => {
                for &(x, y) in points {
                    include(x, y);
                }
            }
            DrawItem::Text {
                x,
                baseline,
                text,
                size,
                ..
            } => {
                let width = system.measure(Font::ui(*size), text);
                include(*x, *baseline - size * 1.1);
                include(*x + width, *baseline + size * 0.4);
            }
        }
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        return (1.0, 1.0);
    }
    let (dx, dy) = (margin - min_x, margin - min_y);
    for item in items.iter_mut() {
        match item {
            DrawItem::Fill { rect, .. } | DrawItem::Outline { rect, .. } => {
                rect.x += dx;
                rect.y += dy;
            }
            DrawItem::Polygon { points, .. } => {
                for point in points {
                    point.0 += dx;
                    point.1 += dy;
                }
            }
            DrawItem::Lines { lines, .. } => {
                for (a, b) in lines {
                    a.0 += dx;
                    a.1 += dy;
                    b.0 += dx;
                    b.1 += dy;
                }
            }
            DrawItem::Polyline { points, .. } => {
                for point in points {
                    point.0 += dx;
                    point.1 += dy;
                }
            }
            DrawItem::Text { x, baseline, .. } => {
                *x += dx;
                *baseline += dy;
            }
        }
    }
    (
        (max_x - min_x) + margin * 2.0,
        (max_y - min_y) + margin * 2.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system() -> FontSystem {
        FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts")
    }

    /// 折行基本语义：超宽段落切成多行，每行（除单字符被迫独行外）不超过 max_width。
    #[test]
    fn wrap_text_breaks_wide_paragraphs_into_bounded_lines() {
        let system = system();
        let block = wrap_text("aaaa bbbb cccc dddd eeee ffff", 14.0, 40.0, &system);
        assert!(block.lines.len() >= 2, "wide paragraph must wrap");
        for (line, width) in &block.lines {
            assert!(
                *width <= 40.0_f32 + 0.01 || line.chars().count() == 1,
                "line {line:?} exceeds max_width"
            );
        }
    }

    /// 审计 16·4：断点远早于溢出点的超长无断点词——旧实现「每切一个字符重测
    /// 整个尾巴」是 O(n²) shaping，64KB 标签首帧假死数十秒；现在单字符宽累积
    /// 一次性定位切点，总量 O(n)。
    #[test]
    fn pathological_unbreakable_label_finishes_quickly() {
        let system = system();
        let label = format!("{}{}", " ".repeat(4), "a".repeat(64 * 1024));
        let start = std::time::Instant::now();
        let block = wrap_text(&label, 14.0, 120.0, &system);
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(5),
            "pathological label took {elapsed:?}"
        );
        assert!(block.lines.len() > 100, "the label must be split up");
        assert_eq!(
            block.lines.iter().map(|(l, _)| l.len()).sum::<usize>(),
            64 * 1024
        );
    }
}
