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

use super::display::marker_range_visible;
use super::inline::{Leaf, font_box};
use super::inline_flat::{FlatInline, FlatNode, image_object_label};
use super::inline_markup::{atom_model_range, visible_flags};
use super::types::{ModelMap, Span};
#[derive(Clone)]
struct SpanStyle {
    font: Font,
    color: Color,
    bg: Option<Color>,
    bg_radius: f32,
    pad_x: f32,
    border: Option<(Color, f32)>,
    strike: bool,
    /// 下划线(`<u>`/`<ins>`;Q-241·T4)。
    underline: bool,
    link: Option<String>,
    shift: f32,
}

#[allow(clippy::too_many_arguments)]
fn make_span(
    range: Range<usize>,
    model: ModelMap,
    raw_len: usize,
    style: &SpanStyle,
    engine: &dyn TextEngine,
) -> Span {
    let (_, x_height) = font_box(engine, style.font);
    Span {
        range,
        model,
        raw_len,
        font: style.font,
        color: style.color,
        bg: style.bg,
        bg_radius: style.bg_radius,
        border: style.border,
        pad_x: style.pad_x,
        strike: style.strike,
        underline: style.underline,
        link: style.link.clone(),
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
    // 下标/上标双路合流(Q-241·T6):容器 ctx 位与方言样式位任一命中。
    let sub = (atom.sub || atom.style.sub) && !(atom.sup || atom.style.sup);
    let sup = atom.sup || atom.style.sup;
    let mut font = if code {
        Font::mono(size * typo.inline_code_ratio).weight(typo.code_weight)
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
    let tag = atom.style.tag;
    let missing = atom.wiki_missing && link.is_some();
    let color = if kbd {
        colors.inline_text
    } else if tag {
        colors.tag
    } else if missing {
        colors.wiki_missing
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
    } else if tag {
        (Some(colors.tag_bg), 3.0 * z, 2.0 * z, None)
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
        underline: atom.style.underline,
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
    let sub = (atom.sub || atom.style.sub) && !(atom.sup || atom.style.sup);
    let sup = atom.sup || atom.style.sup;
    let mut font = if mono {
        Font::mono(size * typo.inline_code_ratio).weight(typo.code_weight)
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
        underline: atom.style.underline,
        link: internal_link,
        shift,
    }
}

fn source_pieces(atom: &FlatInline, expected_len: usize) -> Vec<(usize, usize, Option<usize>)> {
    if let crate::semantic::source::InlineSource::Text(pieces) = &atom.source
        && pieces.iter().map(|piece| piece.len).sum::<usize>() == expected_len
    {
        return pieces
            .iter()
            .map(|piece| (piece.len, piece.raw_len, piece.offset))
            .collect();
    }
    vec![(expected_len, expected_len, None)]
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
    let visible = |range: &Range<usize>| marker_range_visible(leaf.pins, leaf.reveal, range);
    let flags = if leaf.shown_all {
        vec![super::inline_markup::RevealFlags::all(); leaf.atoms.len()]
    } else {
        let ranges: Vec<Option<Range<usize>>> = leaf
            .atoms
            .iter()
            .map(|atom| atom_source_range(leaf, atom))
            .collect();
        visible_flags(leaf.atoms, &ranges, &visible)
    };
    let mut marker_state = super::inline_markup::RunState::default();
    let show_heading = leaf.heading_level.is_some()
        && (leaf.shown_all
            || leaf
                .heading_prefix
                .as_ref()
                .is_some_and(&visible as &dyn Fn(&Range<usize>) -> bool));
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
        let mut next = super::inline_markup::RunState::from_atom(atom).unwrap_or_default();
        let flag = flags.get(index).copied().unwrap_or_default();
        next.bold &= flag.bold;
        next.italic &= flag.italic;
        next.delete &= flag.delete;
        next.highlight &= flag.highlight;
        next.sub &= flag.sub;
        next.sup &= flag.sup;
        next.code &= flag.code;
        if !flag.link {
            next.link_markup = None;
        }
        if !flag.markup {
            next.markup = None;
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
        push_atom_content(
            leaf, atom, &mut text, &mut spans, base_font, size, base_color, style, engine,
            strike_all,
        );
    }
    super::inline_markup::transition(
        &mut text,
        &mut spans,
        &marker_state,
        &super::inline_markup::RunState::default(),
        base_font,
        colors.caption,
        engine,
    );
    (text, spans)
}

/// 行内原子的整篇源字节范围（经 `SourceMap` 把模型偏移换算成源码字节）。
fn atom_source_range(leaf: &Leaf<'_>, atom: &FlatInline) -> Option<Range<usize>> {
    let range = atom_model_range(atom)?;
    let pos = DocPos {
        block: leaf.block,
        path: leaf.path.clone(),
        offset: range.start,
    };
    let source = leaf.doc.source_map().to_source_range(leaf.doc, &pos, range);
    (source.end > source.start).then_some(source)
}

#[allow(clippy::too_many_arguments)]
fn push_atom_content(
    leaf: &Leaf<'_>,
    atom: &FlatInline,
    text: &mut String,
    spans: &mut Vec<Span>,
    base_font: Font,
    size: f32,
    base_color: Color,
    style: &RenderStyle,
    engine: &dyn TextEngine,
    strike_all: bool,
) {
    match &atom.node {
        FlatNode::Text(content) | FlatNode::InlineCode(content) => {
            let code = matches!(atom.node, FlatNode::InlineCode(_));
            let span_style =
                text_atom_style(atom, code, base_font, size, base_color, style, strike_all);
            let pieces = source_pieces(atom, content.len());
            let mut cursor = 0usize;
            for (len, raw_len, offset) in pieces {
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
                    raw_len,
                    &span_style,
                    engine,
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
                text.len() - start,
                &style_span,
                engine,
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
                text.len() - start,
                &style_span,
                engine,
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
                text.len() - start,
                &style_span,
                engine,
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
                underline: false,
                link: None,
                shift: 0.0,
            };
            let start = text.len();
            text.push('\n');
            spans.push(make_span(
                start..text.len(),
                anchor_for(leaf, atom),
                text.len() - start,
                &style_span,
                engine,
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
                underline: false,
                link: None,
                shift: 0.0,
            };
            let start = text.len();
            text.push_str(fallback_text);
            spans.push(make_span(
                start..text.len(),
                anchor_for(leaf, atom),
                text.len() - start,
                &style_span,
                engine,
            ));
        }
    }
}
