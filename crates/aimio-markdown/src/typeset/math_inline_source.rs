//! 行内公式混排的原子采集（Phase-12 M3，自 M2b `math_inline_source` 收口到 `FlatInline`）。
//!
//! 规则与旧预览 `preview::math::inline` 同口径：ASCII 词/CJK 单字/空白 token、公式盒不可拆分；
//! 模型位置由 L1 `InlineSource` 映射，不读取 `RichText`/`InlineObject`/`OBJECT_CHAR` 源形态。

use crate::document::DocPos;

/// 行内公式原子在展示文本中的占位字符（与源模型对象占位同码位，仅作排版槽位）。
const FORMULA_SLOT: char = '\u{FFFC}';
use crate::ports::TextEngine;
use crate::scene::{Color, FontSpec as Font};

use super::footnote::{FOOTNOTE_DEF_PREFIX, superscript};
use super::inline::Leaf;
use super::inline_flat::{FlatInline, FlatNode};
use super::math_inline::{Kind, Tok};
use super::text::TextEngineExt;
use super::types::ModelMap;
use crate::render::colors::DocumentColors;
use crate::render::typography::Typography;

#[allow(clippy::too_many_arguments)]
pub(super) fn collect(
    leaf: &Leaf<'_>,
    typo: &Typography,
    colors: &DocumentColors,
    engine: &dyn TextEngine,
    base_weight: u16,
    size: f32,
    base_color: Color,
    out: &mut Vec<Tok>,
) {
    for atom in leaf.atoms {
        collect_atom(
            leaf,
            typo,
            colors,
            engine,
            base_weight,
            size,
            base_color,
            atom,
            out,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_atom(
    leaf: &Leaf<'_>,
    typo: &Typography,
    colors: &DocumentColors,
    engine: &dyn TextEngine,
    base_weight: u16,
    size: f32,
    base_color: Color,
    atom: &FlatInline,
    out: &mut Vec<Tok>,
) {
    let run_font = |bold: bool, italic: bool| {
        let mut font = Font::ui(size);
        if bold {
            font = font.weight(600);
        } else {
            font = font.weight(base_weight);
        }
        if italic {
            font = font.italic();
        }
        font
    };
    let font = run_font(atom.style.bold, atom.style.italic);
    match &atom.node {
        FlatNode::Text(text) => {
            collect_text(
                leaf, typo, colors, engine, font, base_color, atom, text, out,
            );
        }
        FlatNode::InlineCode(text) => {
            let mut code_font = Font::mono(size * typo.inline_code_ratio);
            if atom.style.bold {
                code_font = code_font.weight(600);
            }
            if atom.style.italic {
                code_font = code_font.italic();
            }
            for piece in source_pieces(atom, text.len()) {
                if piece.text.is_empty() {
                    continue;
                }
                let width = engine.width(code_font, &piece.text) + 6.0;
                out.push(Tok {
                    raw_len: piece.raw_len,
                    display: piece.text,
                    model: consecutive_model(leaf, piece.offset),
                    width,
                    kind: Kind::Code {
                        font: code_font,
                        color: base_color,
                        strike: atom.style.delete,
                    },
                });
            }
        }
        FlatNode::Math(tex) => {
            let anchor = anchor_model(leaf, atom);
            match leaf.media.layout_math(tex, false, size, base_color, engine) {
                Some(math) => {
                    let width = math.w;
                    out.push(Tok {
                        raw_len: FORMULA_SLOT.len_utf8(),
                        display: FORMULA_SLOT.to_string(),
                        model: anchor,
                        width,
                        kind: Kind::Formula {
                            math,
                            label: format!("${tex}$"),
                        },
                    });
                }
                None => {
                    let raw = format!("${tex}$");
                    let width = engine.width(font, &raw);
                    out.push(Tok {
                        raw_len: raw.len(),
                        display: raw,
                        model: anchor,
                        width,
                        kind: Kind::Text {
                            font,
                            color: base_color,
                            bg: None,
                            strike: false,
                            link: None,
                        },
                    });
                }
            }
        }
        FlatNode::Image(image) => {
            let anchor = anchor_model(leaf, atom);
            let unresolved = matches!(
                image.origin,
                crate::semantic::image::ImageOrigin::Unresolved
            ) && matches!(
                image.state,
                crate::semantic::image::MediaState::UnresolvedRef
            );
            let (display, link) = if unresolved {
                (format!("![{}][{}]", image.alt, image.source), None)
            } else {
                let label = if image.alt.is_empty() {
                    format!("🖼 {}", image.source)
                } else {
                    format!("🖼 {}", image.alt)
                };
                (
                    label,
                    (!image.source.is_empty()).then(|| image.source.clone()),
                )
            };
            let width = engine.width(font, &display);
            out.push(Tok {
                raw_len: display.len(),
                display,
                model: anchor,
                width,
                kind: Kind::Text {
                    font,
                    color: if link.is_some() {
                        colors.marker
                    } else {
                        base_color
                    },
                    bg: None,
                    strike: false,
                    link,
                },
            });
        }
        FlatNode::FootnoteRef {
            identifier,
            label,
            number,
        } => {
            let anchor = anchor_model(leaf, atom);
            let (display, link) = match number {
                Some(number) => (
                    superscript(*number),
                    Some(format!("{FOOTNOTE_DEF_PREFIX}{number}")),
                ),
                None => (
                    format!("[^{}]", label.as_deref().unwrap_or(identifier)),
                    None,
                ),
            };
            let width = engine.width(font, &display);
            out.push(Tok {
                raw_len: display.len(),
                display,
                model: anchor,
                width,
                kind: Kind::Text {
                    font,
                    color: if link.is_some() {
                        colors.marker
                    } else {
                        base_color
                    },
                    bg: None,
                    strike: false,
                    link,
                },
            });
        }
        FlatNode::Break => {
            out.push(Tok {
                raw_len: 1,
                display: "\n".to_owned(),
                model: anchor_model(leaf, atom),
                width: 0.0,
                kind: Kind::Text {
                    font,
                    color: base_color,
                    bg: None,
                    strike: false,
                    link: None,
                },
            });
        }
        FlatNode::InlineUnknown { fallback_text } => {
            let width = engine.width(font, fallback_text);
            out.push(Tok {
                raw_len: fallback_text.len(),
                display: fallback_text.clone(),
                model: anchor_model(leaf, atom),
                width,
                kind: Kind::Text {
                    font,
                    color: base_color,
                    bg: None,
                    strike: false,
                    link: atom.link.clone(),
                },
            });
        }
    }
}

struct TextPiece {
    text: String,
    offset: Option<usize>,
    raw_len: usize,
}

fn source_pieces(atom: &FlatInline, expected_len: usize) -> Vec<TextPiece> {
    let mut out = Vec::new();
    match &atom.source {
        crate::semantic::source::InlineSource::Text(pieces)
            if pieces.iter().map(|piece| piece.len).sum::<usize>() == expected_len =>
        {
            let text = match &atom.node {
                FlatNode::Text(text) | FlatNode::InlineCode(text) => text.as_str(),
                _ => return out,
            };
            let mut cursor = 0usize;
            for piece in pieces {
                let end = (cursor + piece.len).min(text.len());
                if cursor < end {
                    out.push(TextPiece {
                        text: text[cursor..end].to_owned(),
                        offset: piece.offset,
                        raw_len: piece.raw_len,
                    });
                }
                cursor = end;
            }
        }
        _ => {
            let text = match &atom.node {
                FlatNode::Text(text) | FlatNode::InlineCode(text) => text.clone(),
                _ => return out,
            };
            if !text.is_empty() {
                let raw_len = text.len();
                out.push(TextPiece {
                    text,
                    offset: None,
                    raw_len,
                });
            }
        }
    }
    out
}

fn consecutive_model(leaf: &Leaf<'_>, offset: Option<usize>) -> ModelMap {
    match offset {
        Some(offset) => ModelMap::Consecutive(DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset,
        }),
        None => ModelMap::Synthetic,
    }
}

fn anchor_model(leaf: &Leaf<'_>, atom: &FlatInline) -> ModelMap {
    match &atom.source {
        crate::semantic::source::InlineSource::Anchor(offset) => ModelMap::Anchor(DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset: *offset,
        }),
        _ => ModelMap::Synthetic,
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_text(
    leaf: &Leaf<'_>,
    _typo: &Typography,
    colors: &DocumentColors,
    engine: &dyn TextEngine,
    font: Font,
    base_color: Color,
    atom: &FlatInline,
    text: &str,
    out: &mut Vec<Tok>,
) {
    let link = atom.link.clone();
    let color = if link.is_some() {
        colors.marker
    } else {
        base_color
    };
    let bg = atom.style.highlight.then_some(colors.highlight_bg);
    for piece in source_pieces(atom, text.len()) {
        collect_piece(
            leaf,
            engine,
            font,
            base_color,
            color,
            bg,
            atom.style.delete,
            &link,
            piece,
            out,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_piece(
    leaf: &Leaf<'_>,
    engine: &dyn TextEngine,
    font: Font,
    base_color: Color,
    color: Color,
    bg: Option<Color>,
    strike: bool,
    link: &Option<String>,
    piece: TextPiece,
    out: &mut Vec<Tok>,
) {
    let text = piece.text;
    let base_offset = piece.offset;
    let piece_raw_len = piece.raw_len;
    let equal_piece = piece_raw_len == text.len();
    let raw_for = |display_len: usize| {
        if equal_piece {
            display_len
        } else {
            piece_raw_len
        }
    };
    let mut byte = 0usize;
    let mut word = String::new();
    let mut word_start = 0usize;
    let flush_word = |word: &mut String, word_start: usize, out: &mut Vec<Tok>| {
        if word.is_empty() {
            return;
        }
        let display = std::mem::take(word);
        let raw_len = raw_for(display.len());
        let width = engine.width(font, &display);
        out.push(Tok {
            raw_len,
            display,
            model: consecutive_model(leaf, base_offset.map(|base| base + word_start)),
            width,
            kind: Kind::Text {
                font,
                color,
                bg,
                strike,
                link: link.clone(),
            },
        });
    };
    for ch in text.chars() {
        let ch_len = ch.len_utf8();
        if ch == '\n' {
            flush_word(&mut word, word_start, out);
            out.push(Tok {
                raw_len: raw_for(1),
                display: "\n".to_owned(),
                model: consecutive_model(leaf, base_offset.map(|base| base + byte)),
                width: 0.0,
                kind: Kind::Text {
                    font,
                    color,
                    bg: None,
                    strike: false,
                    link: None,
                },
            });
        } else if ch.is_whitespace() {
            flush_word(&mut word, word_start, out);
            if !out.last().is_some_and(Tok::is_space) {
                let display = " ".to_owned();
                let width = engine.width(font, &display);
                out.push(Tok {
                    raw_len: raw_for(1),
                    display,
                    model: consecutive_model(leaf, base_offset.map(|base| base + byte)),
                    width,
                    kind: Kind::Text {
                        font,
                        color,
                        bg,
                        strike: false,
                        link: link.clone(),
                    },
                });
            }
        } else if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '\'' | '.') {
            if word.is_empty() {
                word_start = byte;
            }
            word.push(ch);
        } else {
            flush_word(&mut word, word_start, out);
            let display = ch.to_string();
            let width = engine.width(font, &display);
            out.push(Tok {
                raw_len: raw_for(ch_len),
                display,
                model: consecutive_model(leaf, base_offset.map(|base| base + byte)),
                width,
                kind: Kind::Text {
                    font,
                    color,
                    bg,
                    strike,
                    link: link.clone(),
                },
            });
        }
        byte += ch_len;
    }
    flush_word(&mut word, word_start, out);
    let _ = base_color;
}
