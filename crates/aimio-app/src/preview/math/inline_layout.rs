//! 行内混排的折行、绘制与实测行高；原文 token 收集在 `inline_source`。

use std::ops::Range;
use std::rc::Rc;

use cpui::{Align, Color, Font, FontSystem, Painter, Rect};

use super::TextStyle;
use super::source::{Style, Token, TokenKind, code_font, run_font, source_chars};
use crate::preview::document_theme::ReadingStyle;
use crate::preview::math::paint;
use crate::preview::math::{MathBox, MathCache};

/// 行内代码左右内边距与圆角。
const CODE_PAD: f32 = 3.0;
const CODE_RADIUS: f32 = 3.0;

pub(crate) enum PlacedKind {
    Text {
        text: String,
        font: Font,
        color: Color,
        strike: bool,
        link: Option<String>,
        bg: Option<Color>,
        /// 相对 placed.x 的字符边界 x，长度 = 字符数 + 1。
        bounds: Vec<f32>,
    },
    Code {
        text: String,
        font: Font,
        color: Color,
        strike: bool,
    },
    Formula {
        math: Rc<MathBox>,
    },
}

pub(crate) struct Placed {
    pub(crate) x: f32,
    pub(crate) w: f32,
    pub(crate) kind: PlacedKind,
    /// 文本为逐字符范围；Code/Formula 为整段原文范围。
    pub(crate) srcs: Vec<Range<usize>>,
}

#[derive(Default)]
pub(crate) struct Line {
    pub(crate) placed: Vec<Placed>,
    pub(crate) width: f32,
}

/// 一段的完整混排布局产物（[`Line`] 行盒 + 链接命中区）：整段缓存进
/// [`crate::preview::math::MathCache`] 的段落缓存，`source_chars` 的 O(n²) 扫描
/// 与逐 token measure 在键命中时不再每帧重跑（审计 16·5）。
pub(crate) struct ParagraphRender {
    pub(crate) lines: Vec<Line>,
    pub(crate) hits: Vec<(cpui::Rect, String)>,
}

fn char_bounds(system: &FontSystem, font: Font, text: &str) -> Vec<f32> {
    let mut bounds = Vec::with_capacity(text.chars().count() + 1);
    bounds.push(0.0);
    for (index, ch) in text.char_indices() {
        let end = index + ch.len_utf8();
        bounds.push(system.measure(font, &text[..end]));
    }
    bounds
}

pub(crate) fn layout_tokens(
    tokens: Vec<Token>,
    system: &FontSystem,
    available: f32,
    style: TextStyle,
    colors: &ReadingStyle,
    cache: &mut MathCache,
    align: Align,
) -> (Vec<Line>, Vec<(Rect, String)>) {
    let mut lines: Vec<Line> = vec![Line::default()];
    let mut x = 0.0f32;
    for token in tokens {
        let size = style.size;
        let (width, kind, srcs) = match token.kind {
            TokenKind::Space => {
                let font = Font::ui(size);
                let w = system.measure(font, " ");
                if x <= 0.0 {
                    continue;
                }
                if x + w > available {
                    lines.push(Line::default());
                    x = 0.0;
                    continue;
                }
                let bounds = char_bounds(system, font, " ");
                x += w;
                lines.last_mut().expect("line exists").placed.push(Placed {
                    x: x - w,
                    w,
                    kind: PlacedKind::Text {
                        text: " ".into(),
                        font,
                        color: token.color,
                        strike: false,
                        link: None,
                        bg: token.style.highlight.then_some(colors.highlight_bg),
                        bounds,
                    },
                    srcs: token.srcs,
                });
                continue;
            }
            TokenKind::LineBreak => {
                lines.push(Line::default());
                x = 0.0;
                continue;
            }
            TokenKind::Word(text) => {
                let font = run_font(token.style, size);
                let bounds = char_bounds(system, font, &text);
                let w = bounds.last().copied().unwrap_or(0.0);
                let placed = PlacedKind::Text {
                    text,
                    font,
                    color: token.color,
                    strike: token.style.strike,
                    link: token.link.clone(),
                    bg: token.style.highlight.then_some(colors.highlight_bg),
                    bounds,
                };
                (w, placed, token.srcs)
            }
            TokenKind::Code(text) => {
                let font = code_font(token.style, size, colors.typo.inline_code_ratio);
                let w = system.measure(font, &text) + CODE_PAD * 2.0;
                let placed = PlacedKind::Code {
                    text,
                    font,
                    color: token.color,
                    strike: token.style.strike,
                };
                (w, placed, token.srcs)
            }
            TokenKind::Formula { source, raw } => {
                match cache.layout(&source, false, size, token.color, system) {
                    Some(math) => {
                        let w = math.w;
                        (w, PlacedKind::Formula { math }, token.srcs)
                    }
                    // 失败回退原文（含定界符），使用所在段落正文样式。
                    None => {
                        let fallback = Style {
                            weight: token.style.weight,
                            ..Style::default()
                        };
                        let font = run_font(fallback, size);
                        let bounds = char_bounds(system, font, &raw);
                        let w = bounds.last().copied().unwrap_or(0.0);
                        let base = token.srcs.first().map_or(0, |range| range.start);
                        let srcs = source_chars(&raw, &raw, base);
                        let placed = PlacedKind::Text {
                            text: raw,
                            font,
                            color: colors.text,
                            strike: false,
                            link: None,
                            bg: None,
                            bounds,
                        };
                        (w, placed, srcs)
                    }
                }
            }
        };
        if x > 0.0 && x + width > available {
            lines.push(Line::default());
            x = 0.0;
        }
        let placed = Placed {
            x,
            w: width,
            kind,
            srcs,
        };
        x += width;
        lines.last_mut().expect("line exists").placed.push(placed);
    }
    let mut hits = Vec::new();
    for (index, line) in lines.iter_mut().enumerate() {
        let line_w = line
            .placed
            .iter()
            .map(|placed| placed.x + placed.w)
            .fold(0.0f32, f32::max);
        line.width = line_w;
        let shift = match align {
            Align::Center => ((available - line_w) * 0.5).max(0.0),
            Align::End => (available - line_w).max(0.0),
            _ => 0.0,
        };
        if shift != 0.0 {
            for placed in &mut line.placed {
                placed.x += shift;
            }
        }
        let top = index as f32 * style.line_height;
        for placed in &line.placed {
            if let PlacedKind::Text {
                link: Some(url), ..
            } = &placed.kind
            {
                hits.push((
                    Rect::new(placed.x, top, placed.w, style.line_height),
                    url.clone(),
                ));
            }
        }
    }
    (lines, hits)
}

/// 表格单元格用：含公式时把行盒撑到足以容纳公式墨迹（基线与文本基线对齐）。
pub(crate) fn line_height_for_formulas(
    lines: &[Line],
    style: TextStyle,
    system: &FontSystem,
) -> f32 {
    let base = system.metrics(Font::ui(style.size));
    let text_h = base.ascent + base.descent;
    let mut line_height = style.line_height;
    for line in lines {
        for placed in &line.placed {
            if let PlacedKind::Formula { math } = &placed.kind {
                let top = 2.0 * (math.asc - base.ascent) + text_h + 1.0;
                let bottom = 2.0 * (base.ascent + math.desc) - text_h + 1.0;
                line_height = line_height.max(top).max(bottom);
            }
        }
    }
    line_height
}

pub(crate) fn draw_lines(
    p: &mut Painter<'_>,
    lines: &[Line],
    line_height: f32,
    baseline_offset: f32,
    system: &FontSystem,
    selection: Option<(usize, usize)>,
) {
    let selection_color = p.theme().selection;
    let selected = |srcs: &[Range<usize>]| {
        selection.is_some_and(|(start, end)| {
            start < end
                && srcs
                    .iter()
                    .any(|range| range.start < end && range.end > start)
        })
    };
    for (index, line) in lines.iter().enumerate() {
        let top = index as f32 * line_height;
        let baseline = top + baseline_offset;
        for placed in &line.placed {
            match &placed.kind {
                PlacedKind::Text {
                    text,
                    font,
                    color,
                    strike,
                    link,
                    bg,
                    bounds,
                } => {
                    let metrics = system.metrics(*font);
                    let ascent = metrics.ascent;
                    if let Some(bg) = bg {
                        let rect = Rect::new(
                            placed.x,
                            baseline - ascent - 1.0,
                            placed.w,
                            metrics.ascent + metrics.descent + 2.0,
                        );
                        p.rounded(rect, 2.0, *bg);
                    }
                    if let Some((start, end)) = selection {
                        draw_text_selection(
                            p,
                            placed,
                            text,
                            bounds,
                            start,
                            end,
                            top,
                            line_height,
                            selection_color,
                        );
                    }
                    p.text(*font, (placed.x, baseline - ascent), text.as_str(), *color);
                    if *strike {
                        let y = baseline - font.size * 0.3;
                        p.line((placed.x, y), (placed.x + placed.w, y), 1.0, *color);
                    }
                    if link.is_some() {
                        let y = baseline + 1.5;
                        p.line((placed.x, y), (placed.x + placed.w, y), 1.0, *color);
                    }
                }
                PlacedKind::Code {
                    text,
                    font,
                    color,
                    strike,
                } => {
                    let metrics = system.metrics(*font);
                    let pad_y = 1.5;
                    let bg = Rect::new(
                        placed.x,
                        baseline - metrics.ascent - pad_y,
                        placed.w,
                        metrics.ascent + metrics.descent + pad_y * 2.0,
                    );
                    p.rounded(bg, CODE_RADIUS, p.theme().muted);
                    if selected(&placed.srcs) {
                        p.rect(
                            Rect::new(placed.x, top, placed.w, line_height),
                            selection_color,
                        );
                    }
                    p.text(
                        *font,
                        (placed.x + CODE_PAD, baseline - metrics.ascent),
                        text.as_str(),
                        *color,
                    );
                    if *strike {
                        let y = baseline - font.size * 0.3;
                        p.line(
                            (placed.x + CODE_PAD, y),
                            (placed.x + placed.w - CODE_PAD, y),
                            1.0,
                            *color,
                        );
                    }
                }
                PlacedKind::Formula { math } => {
                    if selected(&placed.srcs) {
                        p.rect(
                            Rect::new(placed.x, top, placed.w, line_height),
                            selection_color,
                        );
                    }
                    paint::draw(p, math, placed.x, baseline, system);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text_selection(
    p: &mut Painter<'_>,
    placed: &Placed,
    text: &str,
    bounds: &[f32],
    start: usize,
    end: usize,
    top: f32,
    line_height: f32,
    color: Color,
) {
    if start >= end || placed.srcs.is_empty() {
        return;
    }
    let count = text.chars().count();
    let mut run_start: Option<f32> = None;
    let mut run_end = 0.0f32;
    for index in 0..count {
        let hit = placed
            .srcs
            .get(index)
            .is_some_and(|range| range.start < end && range.end > start);
        let x0 = placed.x + bounds.get(index).copied().unwrap_or(0.0);
        let x1 = placed.x + bounds.get(index + 1).copied().unwrap_or(placed.w);
        if hit {
            if run_start.is_none() {
                run_start = Some(x0);
            }
            run_end = x1;
        } else if let Some(run) = run_start.take() {
            p.rect(
                Rect::new(run, top, (run_end - run).max(0.0), line_height),
                color,
            );
        }
    }
    if let Some(run) = run_start {
        p.rect(
            Rect::new(run, top, (run_end - run).max(0.0), line_height),
            color,
        );
    }
}
