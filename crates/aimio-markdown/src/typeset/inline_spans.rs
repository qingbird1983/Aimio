//! 行内 spans 构建：L1 展平后的行内原子 → 可绘制片段与模型映射（Phase-12 M3）。
//!
//! 输入为 `FlatInline`（已归一链接/键帽/上下标/图片/公式/脚注），样式与旧预览同口径；
//! 源偏移经 `InlineSource` 映射为 `ModelMap::Consecutive/Anchor/Synthetic`。

use std::ops::Range;

use crate::document::DocPos;
use crate::ports::TextEngine;
use crate::scene::{Color, FontSpec as Font};

use crate::typeset::footnote::FOOTNOTE_DEF_PREFIX;
use crate::typeset::style::RenderStyle;

use super::inline::{Leaf, font_box};
use super::inline_flat::{FlatInline, FlatNode, image_object_label};
use super::inline_markup::smart_flags;
use super::types::{MarkVisibility, ModelMap, Span};
#[derive(Clone)]
struct SpanStyle {
    font: Font,
    color: Color,
    bg: Option<Color>,
    bg_radius: f32,
    pad_x: f32,
    border: Option<(Color, f32)>,
    strike: bool,
    link: Option<String>,
    shift: f32,
}

#[allow(clippy::too_many_arguments)]
fn make_span(
    range: Range<usize>,
    model: ModelMap,
    style: &SpanStyle,
    engine: &dyn TextEngine,
    link_anchor: Option<u32>,
    inline_html_link: bool,
) -> Span {
    let (_, x_height) = font_box(engine, style.font);
    Span {
        range,
        model,
        font: style.font,
        color: style.color,
        bg: style.bg,
        bg_radius: style.bg_radius,
        border: style.border,
        pad_x: style.pad_x,
        strike: style.strike,
        link: style.link.clone(),
        link_anchor,
        inline_html_link,
        hidden: false,
        shift: style.shift,
        x_height,
        atom_w: None,
        math: None,
        math_label: None,
    }
}

/// 文本 / 行内代码原子的统一样式（kbd 键帽、代码胶囊、高亮、链接、上下标）。
#[allow(clippy::too_many_arguments)]
fn text_atom_style(
    atom: &FlatInline,
    code: bool,
    base_font: Font,
    size: f32,
    base_color: Color,
    style: &RenderStyle,
    strike_all: bool,
) -> SpanStyle {
    let typo = &style.typo;
    let colors = style.colors;
    let z = size / 16.0;
    let kbd = atom.kbd;
    let sub = atom.sub && !atom.sup;
    let sup = atom.sup;
    let mut font = if code {
        Font::mono(size * typo.inline_code_ratio)
    } else {
        base_font
    };
    if atom.style.bold {
        font = font.weight(typo.bold_weight);
    }
    if atom.style.italic {
        font = font.italic();
    }
    if kbd {
        font.size = base_font.size * 0.84;
        font.weight = font.weight.max(500);
    }
    if sub || sup {
        font.size = base_font.size * 0.72;
    }
    let link = atom.link.clone();
    let color = if kbd {
        colors.inline_text
    } else if link.is_some() {
        colors.link
    } else if code {
        colors.inline_text
    } else if let Some(color) = atom.color {
        color
    } else {
        base_color
    };
    let (bg, bg_radius, pad_x, border) = if kbd {
        (
            Some(colors.code_header_fill),
            4.5 * z,
            3.5 * z,
            Some((colors.code_border, 1.0)),
        )
    } else if code {
        (Some(colors.inline_fill), 4.0 * z, 4.0 * z, None)
    } else if atom.style.highlight {
        (Some(colors.highlight_bg), 2.0 * z, 0.0, None)
    } else {
        (None, 0.0, 0.0, None)
    };
    let shift = if sub {
        0.18 * size
    } else if sup {
        -0.35 * size
    } else {
        0.0
    };
    SpanStyle {
        font,
        color,
        bg,
        bg_radius,
        pad_x,
        border,
        strike: atom.style.delete || strike_all,
        link,
        shift,
    }
}

/// 对象原子（图片/公式/脚注）的样式（旧 `object_display` + 对象分支口径）。
#[allow(clippy::too_many_arguments)]
fn object_atom_style(
    atom: &FlatInline,
    internal_link: Option<String>,
    mono: bool,
    link_color: bool,
    chip: bool,
    footnote_size: bool,
    base_font: Font,
    size: f32,
    base_color: Color,
    style: &RenderStyle,
    strike_all: bool,
) -> SpanStyle {
    let typo = &style.typo;
    let colors = style.colors;
    let z = size / 16.0;
    let kbd = atom.kbd;
    let sub = atom.sub && !atom.sup;
    let sup = atom.sup;
    let mut font = if mono {
        Font::mono(size * typo.inline_code_ratio)
    } else {
        base_font
    };
    if footnote_size {
        font.size = base_font.size * 0.72;
    }
    if atom.style.bold {
        font = font.weight(typo.bold_weight);
    }
    if atom.style.italic {
        font = font.italic();
    }
    if kbd {
        font.size = base_font.size * 0.84;
        font.weight = font.weight.max(500);
    }
    if sub || sup {
        font.size = base_font.size * 0.72;
    }
    let color = if link_color || kbd {
        if link_color && !kbd {
            colors.link
        } else {
            colors.inline_text
        }
    } else if mono {
        colors.inline_text
    } else {
        base_color
    };
    let (bg, bg_radius, pad_x, border) = if chip {
        (Some(colors.inline_fill), 4.0 * z, 4.0 * z, None)
    } else if kbd {
        (
            Some(colors.code_header_fill),
            4.5 * z,
            3.5 * z,
            Some((colors.code_border, 1.0)),
        )
    } else if atom.style.highlight {
        (Some(colors.highlight_bg), 2.0 * z, 0.0, None)
    } else {
        (None, 0.0, 0.0, None)
    };
    let shift = if footnote_size {
        -0.35 * size
    } else if sub {
        0.18 * size
    } else if sup {
        -0.35 * size
    } else {
        0.0
    };
    SpanStyle {
        font,
        color,
        bg,
        bg_radius,
        pad_x,
        border,
        strike: atom.style.delete || strike_all,
        link: internal_link,
        shift,
    }
}

fn source_pieces(atom: &FlatInline, expected_len: usize) -> Vec<(usize, Option<usize>)> {
    if let crate::semantic::source::InlineSource::Text(pieces) = &atom.source
        && pieces.iter().map(|piece| piece.len).sum::<usize>() == expected_len
    {
        return pieces
            .iter()
            .map(|piece| (piece.len, piece.offset))
            .collect();
    }
    vec![(expected_len, None)]
}

fn model_for(leaf: &Leaf<'_>, offset: Option<usize>) -> ModelMap {
    match offset {
        Some(offset) => ModelMap::Consecutive(DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset,
        }),
        None => ModelMap::Synthetic,
    }
}

fn anchor_for(leaf: &Leaf<'_>, atom: &FlatInline) -> ModelMap {
    match &atom.source {
        crate::semantic::source::InlineSource::Anchor(offset) => ModelMap::Anchor(DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset: *offset,
        }),
        _ => ModelMap::Synthetic,
    }
}

/// 叶子的可选中文字与样式片段（文本/对象/合成标签，零 `RichText` 依赖）。
pub(super) fn build_spans(
    leaf: &Leaf<'_>,
    base_font: Font,
    size: f32,
    base_color: Color,
    style: &RenderStyle,
    engine: &dyn TextEngine,
    strike_all: bool,
) -> (String, Vec<Span>) {
    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::new();
    let colors = style.colors;
    let smart = leaf.mark_visibility == MarkVisibility::Smart;
    let markup = leaf.mark_visibility != MarkVisibility::Hidden;
    let leaf_caret = smart
        .then_some(leaf.caret)
        .flatten()
        .filter(|pos| pos.block == leaf.block && pos.path == *leaf.path);
    let flags = leaf_caret
        .map(|pos| smart_flags(leaf.atoms, pos.offset))
        .unwrap_or_default();
    let mut marker_state = super::inline_markup::RunState::default();
    let show_heading = match leaf.mark_visibility {
        MarkVisibility::Hidden => false,
        MarkVisibility::Shown => true,
        MarkVisibility::Smart => leaf_caret.is_some_and(|pos| pos.offset == 0),
    };
    if show_heading && let Some(level) = leaf.heading_level {
        let prefix = super::inline_markup::heading_prefix(level);
        super::inline_markup::push_marker(
            &mut text,
            &mut spans,
            &prefix,
            base_font,
            colors.caption,
            engine,
        );
    }
    for (index, atom) in leaf.atoms.iter().enumerate() {
        if markup {
            let mut next = super::inline_markup::RunState::from_atom(atom).unwrap_or_default();
            if smart {
                let flag = flags.get(index).copied().unwrap_or_default();
                next.bold &= flag.bold;
                next.italic &= flag.italic;
                next.delete &= flag.delete;
                next.highlight &= flag.highlight;
                next.code &= flag.code;
                if !flag.link {
                    next.link_markup = None;
                }
            }
            super::inline_markup::transition(
                &mut text,
                &mut spans,
                &marker_state,
                &next,
                base_font,
                colors.caption,
                engine,
            );
            marker_state = next;
        }
        match &atom.node {
            FlatNode::Text(content) | FlatNode::InlineCode(content) => {
                let code = matches!(atom.node, FlatNode::InlineCode(_));
                let span_style =
                    text_atom_style(atom, code, base_font, size, base_color, style, strike_all);
                let pieces = source_pieces(atom, content.len());
                let mut cursor = 0usize;
                for (len, offset) in pieces {
                    let end = (cursor + len).min(content.len());
                    if cursor >= end {
                        continue;
                    }
                    let slice = &content[cursor..end];
                    let start = text.len();
                    text.push_str(slice);
                    spans.push(make_span(
                        start..text.len(),
                        model_for(leaf, offset),
                        &span_style,
                        engine,
                        atom.link_anchor,
                        atom.raw_html_link,
                    ));
                    cursor = end;
                }
            }
            FlatNode::Math(tex) => {
                let label = tex.clone();
                let style_span = object_atom_style(
                    atom, None, true, false, true, false, base_font, size, base_color, style,
                    strike_all,
                );
                let start = text.len();
                text.push_str(&label);
                spans.push(make_span(
                    start..text.len(),
                    anchor_for(leaf, atom),
                    &style_span,
                    engine,
                    atom.link_anchor,
                    atom.raw_html_link,
                ));
            }
            FlatNode::Image(image) => {
                let unresolved = matches!(
                    image.origin,
                    crate::semantic::image::ImageOrigin::Unresolved
                ) && matches!(
                    image.state,
                    crate::semantic::image::MediaState::UnresolvedRef
                );
                let label = if unresolved {
                    format!("![{}][{}]", image.alt, image.source)
                } else {
                    image_object_label(&image.alt, &image.source)
                };
                let internal_link = if unresolved || image.source.is_empty() {
                    None
                } else {
                    Some(image.source.clone())
                };
                let style_span = object_atom_style(
                    atom,
                    internal_link,
                    false,
                    !unresolved,
                    false,
                    false,
                    base_font,
                    size,
                    base_color,
                    style,
                    strike_all,
                );
                let start = text.len();
                text.push_str(&label);
                spans.push(make_span(
                    start..text.len(),
                    anchor_for(leaf, atom),
                    &style_span,
                    engine,
                    atom.link_anchor,
                    atom.raw_html_link,
                ));
            }
            FlatNode::FootnoteRef {
                identifier,
                label,
                number,
            } => {
                let internal_link = number.map(|n| format!("{FOOTNOTE_DEF_PREFIX}{n}"));
                let display = match number {
                    Some(n) => n.to_string(),
                    None => format!("[^{}]", label.as_deref().unwrap_or(identifier)),
                };
                let style_span = object_atom_style(
                    atom,
                    internal_link,
                    false,
                    number.is_some(),
                    false,
                    number.is_some(),
                    base_font,
                    size,
                    base_color,
                    style,
                    strike_all,
                );
                let start = text.len();
                text.push_str(&display);
                spans.push(make_span(
                    start..text.len(),
                    anchor_for(leaf, atom),
                    &style_span,
                    engine,
                    atom.link_anchor,
                    atom.raw_html_link,
                ));
            }
            FlatNode::Break => {
                let style_span = SpanStyle {
                    font: base_font,
                    color: base_color,
                    bg: None,
                    bg_radius: 0.0,
                    pad_x: 0.0,
                    border: None,
                    strike: false,
                    link: None,
                    shift: 0.0,
                };
                let start = text.len();
                text.push('\n');
                spans.push(make_span(
                    start..text.len(),
                    anchor_for(leaf, atom),
                    &style_span,
                    engine,
                    atom.link_anchor,
                    atom.raw_html_link,
                ));
            }
            FlatNode::InlineUnknown { fallback_text } => {
                let style_span = SpanStyle {
                    font: base_font,
                    color: base_color,
                    bg: None,
                    bg_radius: 0.0,
                    pad_x: 0.0,
                    border: None,
                    strike: false,
                    link: None,
                    shift: 0.0,
                };
                let start = text.len();
                text.push_str(fallback_text);
                spans.push(make_span(
                    start..text.len(),
                    anchor_for(leaf, atom),
                    &style_span,
                    engine,
                    atom.link_anchor,
                    atom.raw_html_link,
                ));
            }
        }
    }
    if markup {
        super::inline_markup::transition(
            &mut text,
            &mut spans,
            &marker_state,
            &super::inline_markup::RunState::default(),
            base_font,
            colors.caption,
            engine,
        );
    }
    (text, spans)
}
