//! 含行内公式的段落/标题：自绘行内混排（文本 runs + 公式盒子），不撑行高。
//!
//! `rich_text` 的 runs 不能嵌入自绘盒子，因此含 `InlineMath` 的段落改走这里：展开行内节点
//! 为 token → 按可用宽度贪心折行 → 一个 `canvas` 整段绘制。行高固定为传入的
//! `line_height`；公式基线对齐文本基线、允许垂直溢出（cpui canvas 不裁剪自身矩形）。
//! 不含公式的段落仍走 `md_inline::render_runs_weighted`（零回归）。
//!
//! 已知限制：自绘段落无文本选中/复制（记 backlog）。

use std::rc::Rc;

use aimio_md::{Document, Node, NodeKind};
use cpui::{Color, Font, FontSystem, FontWeight, Painter, Rect, Sizing};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::footnote::{FOOTNOTE_DEF_PREFIX, FootnoteIndex, superscript};
use crate::preview::math::paint;
use crate::preview::math::{MathBox, MathCache};
use crate::preview::md_inline::plain_text;
use crate::preview::md_view::{LinkClick, click_link};

/// 行内代码左右内边距与圆角。
const CODE_PAD: f32 = 3.0;
const CODE_RADIUS: f32 = 3.0;

/// 段落/标题的文本规格（来自排版规格表）。
#[derive(Clone, Copy)]
pub(crate) struct TextStyle {
    pub(crate) size: f32,
    pub(crate) line_height: f32,
    /// 显式字重（标题 500；正文 `None`）。
    pub(crate) weight: Option<u16>,
}

#[derive(Clone, Copy, Default)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
    highlight: bool,
    weight: Option<u16>,
}

enum TokenKind {
    Word(String),
    Space,
    Code(String),
    Formula { source: String, raw: String },
    LineBreak,
}

struct Token {
    kind: TokenKind,
    style: Style,
    link: Option<String>,
    color: Color,
}

enum PlacedKind {
    Text {
        text: String,
        font: Font,
        color: Color,
        strike: bool,
        link: Option<String>,
        bg: Option<Color>,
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

struct Placed {
    x: f32,
    w: f32,
    kind: PlacedKind,
}

#[derive(Default)]
struct Line {
    placed: Vec<Placed>,
}

/// 渲染含行内公式的段落/标题（调用方先用 `math::has_inline_math` 分流）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_paragraph(
    ui: &mut cpui::Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    style: TextStyle,
    links: &mut Option<LinkClick>,
    footnotes: &FootnoteIndex,
    cache: &mut MathCache,
) {
    let mut tokens = Vec::new();
    let base_style = Style {
        weight: style.weight,
        ..Style::default()
    };
    collect(
        doc,
        node.children(),
        base_style,
        &None,
        footnotes,
        colors,
        &mut tokens,
    );
    let system = ui.font_system().clone();
    let available = ui.available_width().max(1.0);
    let (lines, hits) = layout_tokens(tokens, &system, available, style, colors, cache);
    let height = lines.len().max(1) as f32 * style.line_height;
    let base = system.metrics(Font::ui(style.size));
    let baseline = (style.line_height - (base.ascent + base.descent)) / 2.0 + base.ascent;
    let label = doc.slice(node).trim().to_owned();
    let line_height = style.line_height;
    let response = ui
        .canvas(Sizing::FILL, height)
        .aria_label(label)
        .paint(|p| draw_lines(p, &lines, line_height, baseline, &system));
    if response.clicked()
        && let Some((px, py)) = ui.pointer()
    {
        let rect = response.rect();
        let (x, y) = (px - rect.x, py - rect.y);
        if let Some((_, url)) = hits.iter().find(|(r, _)| r.contains(x, y)) {
            click_link(url, links);
        }
    }
}

fn collect(
    doc: &Document,
    children: &[Node],
    style: Style,
    link: &Option<String>,
    footnotes: &FootnoteIndex,
    colors: &ReadingStyle,
    out: &mut Vec<Token>,
) {
    for child in children {
        match child.kind() {
            NodeKind::Text { value } => {
                push_text(value, style, link.clone(), colors.text, out);
            }
            NodeKind::Strong => collect(
                doc,
                child.children(),
                Style {
                    bold: true,
                    ..style
                },
                link,
                footnotes,
                colors,
                out,
            ),
            NodeKind::Emphasis => collect(
                doc,
                child.children(),
                Style {
                    italic: true,
                    ..style
                },
                link,
                footnotes,
                colors,
                out,
            ),
            NodeKind::Delete => collect(
                doc,
                child.children(),
                Style {
                    strike: true,
                    ..style
                },
                link,
                footnotes,
                colors,
                out,
            ),
            NodeKind::Highlight => collect(
                doc,
                child.children(),
                Style {
                    highlight: true,
                    ..style
                },
                link,
                footnotes,
                colors,
                out,
            ),
            NodeKind::InlineCode { value } => out.push(Token {
                kind: TokenKind::Code(value.clone()),
                style,
                link: link.clone(),
                color: colors.text,
            }),
            NodeKind::InlineMath { value } => out.push(Token {
                kind: TokenKind::Formula {
                    source: value.clone(),
                    raw: doc.slice(child).to_owned(),
                },
                style,
                link: link.clone(),
                color: colors.text,
            }),
            NodeKind::Link { url, .. } => {
                let label = plain_text(child);
                push_text(&label, style, Some(url.clone()), colors.marker, out);
            }
            NodeKind::LinkReference { identifier, .. } => {
                if let Some(definition) = doc.link_definition(identifier) {
                    let label = plain_text(child);
                    push_text(
                        &label,
                        style,
                        Some(definition.url.clone()),
                        colors.marker,
                        out,
                    );
                } else {
                    push_text(doc.slice(child), style, link.clone(), colors.text, out);
                }
            }
            NodeKind::Image { alt, url, .. } => {
                let label = if alt.is_empty() {
                    url.clone()
                } else {
                    format!("🖼 {alt}")
                };
                push_text(&label, style, Some(url.clone()), colors.marker, out);
            }
            NodeKind::ImageReference {
                identifier, alt, ..
            } => {
                if let Some(definition) = doc.link_definition(identifier) {
                    let label = if alt.is_empty() {
                        format!("🖼 {}", definition.url)
                    } else {
                        format!("🖼 {alt}")
                    };
                    push_text(
                        &label,
                        style,
                        Some(definition.url.clone()),
                        colors.marker,
                        out,
                    );
                } else {
                    push_text(doc.slice(child), style, link.clone(), colors.text, out);
                }
            }
            NodeKind::FootnoteReference { identifier, .. } => {
                if let Some(number) = footnotes.number(identifier) {
                    push_text(
                        &superscript(number),
                        style,
                        Some(format!("{FOOTNOTE_DEF_PREFIX}{number}")),
                        colors.marker,
                        out,
                    );
                } else {
                    push_text(doc.slice(child), style, link.clone(), colors.text, out);
                }
            }
            NodeKind::Break => out.push(Token {
                kind: TokenKind::LineBreak,
                style,
                link: link.clone(),
                color: colors.text,
            }),
            _ => {
                if !child.children().is_empty() {
                    collect(doc, child.children(), style, link, footnotes, colors, out);
                } else {
                    push_text(doc.slice(child), style, link.clone(), colors.text, out);
                }
            }
        }
    }
}

fn push_text(text: &str, style: Style, link: Option<String>, color: Color, out: &mut Vec<Token>) {
    let mut kinds = Vec::new();
    tokenize(text, &mut kinds);
    for kind in kinds {
        out.push(Token {
            kind,
            style,
            link: link.clone(),
            color,
        });
    }
}

/// 按可断点切分：ASCII 单词（含 `_ - ' .` 连写）、空格、CJK 单字、其他单字符。
fn tokenize(text: &str, out: &mut Vec<TokenKind>) {
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut Vec<TokenKind>| {
        if !word.is_empty() {
            out.push(TokenKind::Word(std::mem::take(word)));
        }
    };
    for c in text.chars() {
        if c.is_whitespace() {
            flush(&mut word, out);
            if !matches!(out.last(), Some(TokenKind::Space)) {
                out.push(TokenKind::Space);
            }
        } else if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\'' | '.') {
            word.push(c);
        } else {
            // CJK 单字与标点逐字成词（每个都可断行）。
            flush(&mut word, out);
            out.push(TokenKind::Word(c.to_string()));
        }
    }
    flush(&mut word, out);
}

fn run_font(style: Style, size: f32) -> Font {
    let mut font = Font::ui(size);
    if style.bold {
        font = font.weight(FontWeight(600));
    } else if let Some(weight) = style.weight {
        font = font.weight(FontWeight(weight));
    }
    if style.italic {
        font = font.italic();
    }
    font
}

fn code_font(style: Style, size: f32, ratio: f32) -> Font {
    let mut font = Font::mono(size * ratio);
    if style.bold {
        font = font.weight(FontWeight(600));
    }
    if style.italic {
        font = font.italic();
    }
    font
}

fn layout_tokens(
    tokens: Vec<Token>,
    system: &FontSystem,
    available: f32,
    style: TextStyle,
    colors: &ReadingStyle,
    cache: &mut MathCache,
) -> (Vec<Line>, Vec<(Rect, String)>) {
    let mut lines: Vec<Line> = vec![Line::default()];
    let mut x = 0.0f32;
    for token in tokens {
        let size = style.size;
        let (width, kind) = match token.kind {
            TokenKind::Space => {
                let w = system.measure(Font::ui(size), " ");
                if x <= 0.0 {
                    continue;
                }
                if x + w > available {
                    lines.push(Line::default());
                    x = 0.0;
                    continue;
                }
                let font = Font::ui(size);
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
                    },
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
                let w = system.measure(font, &text);
                let placed = PlacedKind::Text {
                    text,
                    font,
                    color: token.color,
                    strike: token.style.strike,
                    link: token.link.clone(),
                    bg: token.style.highlight.then_some(colors.highlight_bg),
                };
                (w, placed)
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
                (w, placed)
            }
            TokenKind::Formula { source, raw } => {
                match cache.layout(&source, false, size, token.color, system) {
                    Some(math) => {
                        let w = math.w;
                        (w, PlacedKind::Formula { math })
                    }
                    // 失败回退原文（含定界符），使用所在段落正文样式。
                    None => {
                        let fallback = Style {
                            weight: token.style.weight,
                            ..Style::default()
                        };
                        let font = run_font(fallback, size);
                        let w = system.measure(font, &raw);
                        let placed = PlacedKind::Text {
                            text: raw,
                            font,
                            color: colors.text,
                            strike: false,
                            link: None,
                            bg: None,
                        };
                        (w, placed)
                    }
                }
            }
        };
        if x > 0.0 && x + width > available {
            lines.push(Line::default());
            x = 0.0;
        }
        let placed = Placed { x, w: width, kind };
        x += width;
        lines.last_mut().expect("line exists").placed.push(placed);
    }
    let mut hits = Vec::new();
    for (index, line) in lines.iter().enumerate() {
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

fn draw_lines(
    p: &mut Painter<'_>,
    lines: &[Line],
    line_height: f32,
    baseline_offset: f32,
    system: &FontSystem,
) {
    for (index, line) in lines.iter().enumerate() {
        let baseline = index as f32 * line_height + baseline_offset;
        for placed in &line.placed {
            match &placed.kind {
                PlacedKind::Text {
                    text,
                    font,
                    color,
                    strike,
                    link,
                    bg,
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
                    paint::draw(p, math, placed.x, baseline, system);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "inline_tests.rs"]
mod tests;
