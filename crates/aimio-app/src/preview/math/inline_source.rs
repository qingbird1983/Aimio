//! 行内混排的 AST → token 与逐字符原文偏移映射。

use std::ops::Range;

use aimio_md::{Document, Node, NodeKind};
use cpui::{Color, Font, FontWeight};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::footnote::{FOOTNOTE_DEF_PREFIX, FootnoteIndex, superscript};
use crate::preview::md_inline::plain_text;

#[derive(Clone, Copy, Default)]
pub(super) struct Style {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) strike: bool,
    pub(super) highlight: bool,
    pub(super) weight: Option<u16>,
}

impl Style {
    pub(super) fn with_weight(weight: Option<u16>) -> Self {
        Style {
            weight,
            ..Style::default()
        }
    }
}

pub(super) enum TokenKind {
    Word(String),
    Space,
    Code(String),
    Formula { source: String, raw: String },
    LineBreak,
}

pub(super) struct Token {
    pub(super) kind: TokenKind,
    pub(super) style: Style,
    pub(super) link: Option<String>,
    pub(super) color: Color,
    /// 文本 token 为逐字符原文范围；Code/Formula 为整段原始 Markdown 范围。
    pub(super) srcs: Vec<Range<usize>>,
}

/// 渲染含行内公式的段落/标题（调用方先用 `math::has_inline_math` 分流）。
pub(super) fn collect(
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
                let raw = doc.slice(child);
                let srcs = source_chars(value, raw, child.range().start);
                push_text(value, srcs, style, link.clone(), colors.text, out);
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
                srcs: vec![child.range()],
            }),
            NodeKind::InlineMath { value } => out.push(Token {
                kind: TokenKind::Formula {
                    source: value.clone(),
                    raw: doc.slice(child).to_owned(),
                },
                style,
                link: link.clone(),
                color: colors.text,
                srcs: vec![child.range()],
            }),
            NodeKind::Link { url, .. } => {
                let label = plain_text(child);
                let raw = doc.slice(child);
                let srcs = source_chars(&label, raw, child.range().start);
                push_text(&label, srcs, style, Some(url.clone()), colors.marker, out);
            }
            NodeKind::LinkReference { identifier, .. } => {
                if let Some(definition) = doc.link_definition(identifier) {
                    let label = plain_text(child);
                    let raw = doc.slice(child);
                    let srcs = source_chars(&label, raw, child.range().start);
                    push_text(
                        &label,
                        srcs,
                        style,
                        Some(definition.url.clone()),
                        colors.marker,
                        out,
                    );
                } else {
                    push_exact(doc, child, style, link.clone(), colors.text, out);
                }
            }
            NodeKind::Image { alt, url, .. } => {
                let label = if alt.is_empty() {
                    url.clone()
                } else {
                    format!("🖼 {alt}")
                };
                let srcs = uniform_chars(&label, child.range());
                push_text(&label, srcs, style, Some(url.clone()), colors.marker, out);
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
                    let srcs = uniform_chars(&label, child.range());
                    push_text(
                        &label,
                        srcs,
                        style,
                        Some(definition.url.clone()),
                        colors.marker,
                        out,
                    );
                } else {
                    push_exact(doc, child, style, link.clone(), colors.text, out);
                }
            }
            NodeKind::FootnoteReference { identifier, .. } => {
                if let Some(number) = footnotes.number(identifier) {
                    let label = superscript(number);
                    let srcs = uniform_chars(&label, child.range());
                    push_text(
                        &label,
                        srcs,
                        style,
                        Some(format!("{FOOTNOTE_DEF_PREFIX}{number}")),
                        colors.marker,
                        out,
                    );
                } else {
                    push_exact(doc, child, style, link.clone(), colors.text, out);
                }
            }
            NodeKind::Break => out.push(Token {
                kind: TokenKind::LineBreak,
                style,
                link: link.clone(),
                color: colors.text,
                srcs: vec![child.range()],
            }),
            _ => {
                if !child.children().is_empty() {
                    collect(doc, child.children(), style, link, footnotes, colors, out);
                } else {
                    push_exact(doc, child, style, link.clone(), colors.text, out);
                }
            }
        }
    }
}

fn push_exact(
    doc: &Document,
    node: &Node,
    style: Style,
    link: Option<String>,
    color: Color,
    out: &mut Vec<Token>,
) {
    let raw = doc.slice(node);
    let srcs = source_chars(raw, raw, node.range().start);
    push_text(raw, srcs, style, link, color, out);
}

/// 把显示文本逐字符映射到 node 原始 Markdown 切片里的字节范围。
pub(super) fn source_chars(text: &str, raw: &str, base: usize) -> Vec<Range<usize>> {
    let mut out = Vec::with_capacity(text.chars().count());
    let mut cursor = 0usize;
    for ch in text.chars() {
        if let Some(found) = raw[cursor..].find(ch) {
            let start = cursor + found;
            let end = start + ch.len_utf8();
            out.push(base + start..base + end);
            cursor = end;
        } else {
            let at = base + cursor.min(raw.len());
            out.push(at..at);
        }
    }
    out
}

fn uniform_chars(text: &str, range: Range<usize>) -> Vec<Range<usize>> {
    vec![range; text.chars().count()]
}

fn push_text(
    text: &str,
    srcs: Vec<Range<usize>>,
    style: Style,
    link: Option<String>,
    color: Color,
    out: &mut Vec<Token>,
) {
    let chars: Vec<char> = text.chars().collect();
    let mut word = String::new();
    let mut word_srcs = Vec::new();
    let flush = |word: &mut String, word_srcs: &mut Vec<Range<usize>>, out: &mut Vec<Token>| {
        if !word.is_empty() {
            out.push(Token {
                kind: TokenKind::Word(std::mem::take(word)),
                style,
                link: link.clone(),
                color,
                srcs: std::mem::take(word_srcs),
            });
        }
    };
    for (index, c) in chars.iter().copied().enumerate() {
        let src = srcs.get(index).cloned().unwrap_or(0..0);
        if c.is_whitespace() {
            flush(&mut word, &mut word_srcs, out);
            if let Some(last) = out.last_mut()
                && matches!(last.kind, TokenKind::Space)
            {
                if let Some(first) = last.srcs.first_mut() {
                    first.end = first.end.max(src.end);
                }
                continue;
            }
            out.push(Token {
                kind: TokenKind::Space,
                style,
                link: link.clone(),
                color,
                srcs: vec![src],
            });
        } else if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\'' | '.') {
            word.push(c);
            word_srcs.push(src);
        } else {
            flush(&mut word, &mut word_srcs, out);
            out.push(Token {
                kind: TokenKind::Word(c.to_string()),
                style,
                link: link.clone(),
                color,
                srcs: vec![src],
            });
        }
    }
    flush(&mut word, &mut word_srcs, out);
}

/// 按可断点切分：ASCII 单词（含 `_ - ' .` 连写）、空格、CJK 单字、其他单字符。
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn tokenize(text: &str, out: &mut Vec<TokenKind>) {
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
            flush(&mut word, out);
            out.push(TokenKind::Word(c.to_string()));
        }
    }
    flush(&mut word, out);
}

pub(super) fn run_font(style: Style, size: f32) -> Font {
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

pub(super) fn code_font(style: Style, size: f32, ratio: f32) -> Font {
    let mut font = Font::mono(size * ratio);
    if style.bold {
        font = font.weight(FontWeight(600));
    }
    if style.italic {
        font = font.italic();
    }
    font
}
