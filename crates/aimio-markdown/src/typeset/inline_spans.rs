//! 行内 spans 构建：富文本 runs/行内对象 → 可绘制片段与模型映射（Phase-12 W1）。

use std::ops::Range;

use crate::document::meta::{DocMeta, normalize_label};
use crate::document::{DocPos, InlineObject};
use crate::ports::TextEngine;
use crate::scene::{Color, FontSpec as Font};

use crate::typeset::footnote::FOOTNOTE_DEF_PREFIX;
use crate::typeset::style::RenderStyle;

use super::inline::{Leaf, font_box};
use super::inline_html::{HtmlCounters, consume_html_tags};
use super::types::{ModelMap, Span};
fn object_label(object: &InlineObject) -> String {
    match object {
        InlineObject::Math(tex) => format!("${tex}$"),
        InlineObject::Image { alt, url, .. } => {
            if alt.trim().is_empty() {
                format!("🖼 {url}")
            } else {
                format!("🖼 {alt}")
            }
        }
        InlineObject::ImageRef {
            identifier,
            label,
            alt,
        } => {
            let name = if alt.trim().is_empty() {
                label.as_deref().unwrap_or(identifier)
            } else {
                alt.as_str()
            };
            format!("🖼 {name}")
        }
        InlineObject::FootnoteRef { identifier, label } => {
            format!("[^{}]", label.as_deref().unwrap_or(identifier))
        }
        InlineObject::RawHtml { raw } => raw.clone(),
        InlineObject::Break { .. } => "\n".to_owned(),
    }
}

/// 行内对象解析出的展示文字、链接与片段样式覆盖。
struct ObjectDisplay {
    label: String,
    link: Option<String>,
    mono: bool,
    link_color: bool,
    chip: bool,
}

fn object_display(object: &InlineObject, meta: &DocMeta) -> Option<ObjectDisplay> {
    match object {
        InlineObject::Math(tex) => Some(ObjectDisplay {
            label: tex.clone(),
            link: None,
            mono: true,
            link_color: false,
            chip: true,
        }),
        InlineObject::Image { alt, url, .. } => {
            let label = if alt.trim().is_empty() {
                format!("🖼 {url}")
            } else {
                format!("🖼 {alt}")
            };
            Some(ObjectDisplay {
                label,
                link: Some(url.clone()),
                mono: false,
                link_color: true,
                chip: false,
            })
        }
        InlineObject::ImageRef {
            identifier,
            label,
            alt,
        } => match meta.definitions.get(&normalize_label(identifier)) {
            Some(url) => {
                let label = if alt.trim().is_empty() {
                    format!("🖼 {url}")
                } else {
                    format!("🖼 {alt}")
                };
                Some(ObjectDisplay {
                    label,
                    link: Some(url.clone()),
                    mono: false,
                    link_color: true,
                    chip: false,
                })
            }
            None => {
                let name = label.as_deref().unwrap_or(identifier);
                Some(ObjectDisplay {
                    label: format!("![{}][{name}]", alt.as_str()),
                    link: None,
                    mono: false,
                    link_color: false,
                    chip: false,
                })
            }
        },
        InlineObject::FootnoteRef { identifier, .. } => match meta.footnote_numbers.get(identifier)
        {
            Some(number) => Some(ObjectDisplay {
                label: number.to_string(),
                link: Some(format!("{FOOTNOTE_DEF_PREFIX}{number}")),
                mono: false,
                link_color: true,
                chip: false,
            }),
            None => Some(ObjectDisplay {
                label: object_label(object),
                link: None,
                mono: false,
                link_color: false,
                chip: false,
            }),
        },
        InlineObject::RawHtml { .. } | InlineObject::Break { .. } => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn make_span(
    range: Range<usize>,
    model: ModelMap,
    font: Font,
    color: Color,
    bg: Option<Color>,
    bg_radius: f32,
    pad_x: f32,
    border: Option<(Color, f32)>,
    strike: bool,
    link: Option<String>,
    hidden: bool,
    shift: f32,
    engine: &dyn TextEngine,
) -> Span {
    let (own_baseline, x_height) = font_box(engine, font);
    Span {
        range,
        model,
        font,
        color,
        bg,
        bg_radius,
        border,
        pad_x,
        strike,
        link,
        hidden,
        shift,
        own_baseline,
        x_height,
        atom_w: None,
        math: None,
        math_label: None,
    }
}

/// 叶子的可选中文字与样式片段（含对象标签合成文字）。
pub(super) fn build_spans(
    leaf: &Leaf<'_>,
    base_font: Font,
    size: f32,
    base_color: Color,
    style: &RenderStyle,
    engine: &dyn TextEngine,
    strike_all: bool,
) -> (String, Vec<Span>) {
    let rich = leaf.rich;
    let typo = &style.typo;
    let colors = style.colors;
    let z = size / 16.0;
    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::new();
    if rich.text.is_empty() && rich.runs.is_empty() {
        return (text, spans);
    }
    let mut html = HtmlCounters::default();
    struct TextStyle {
        font: Font,
        color: Color,
        bg: Option<Color>,
        bg_radius: f32,
        border: Option<(Color, f32)>,
        pad_x: f32,
        strike: bool,
        link: Option<String>,
        shift: f32,
        hidden: bool,
    }
    let text_style = |marks: &crate::document::Marks,
                      html: HtmlCounters,
                      link: Option<String>,
                      strike_all: bool|
     -> TextStyle {
        let kbd = html.kbd > 0;
        let sub = html.sub > 0 && html.sup == 0;
        let sup = html.sup > 0;
        let mut font = base_font;
        if marks.code {
            font = Font::mono(size * typo.inline_code_ratio);
        }
        if marks.bold {
            font = font.weight(typo.bold_weight);
        }
        if marks.italic {
            font = font.italic();
        }
        if kbd {
            font.size = base_font.size * 0.84;
            font.weight = font.weight.max(500);
        }
        if sub || sup {
            font.size = base_font.size * 0.72;
        }
        let color = if kbd {
            colors.inline_text
        } else if link.is_some() {
            colors.link
        } else if marks.code {
            colors.inline_text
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
        } else if marks.code {
            (Some(colors.inline_fill), 4.0 * z, 4.0 * z, None)
        } else if marks.highlight {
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
        TextStyle {
            font,
            color,
            bg,
            bg_radius,
            border,
            pad_x,
            strike: marks.delete || strike_all,
            link,
            shift,
            hidden: false,
        }
    };
    let plain_run = |range: Range<usize>,
                     out: &mut String,
                     spans: &mut Vec<Span>,
                     html: HtmlCounters,
                     link: Option<String>| {
        let Some(slice) = rich.text.get(range.clone()) else {
            return;
        };
        if slice.is_empty() {
            return;
        }
        let start = out.len();
        out.push_str(slice);
        let pos = DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset: range.start,
        };
        let marks = crate::document::Marks {
            link: link
                .as_ref()
                .map(|url| crate::document::LinkTarget::Inline {
                    url: url.clone(),
                    title: None,
                }),
            ..Default::default()
        };
        let ts = text_style(&marks, html, link, strike_all);
        spans.push(make_span(
            start..out.len(),
            ModelMap::Consecutive(pos),
            ts.font,
            ts.color,
            ts.bg,
            ts.bg_radius,
            ts.pad_x,
            ts.border,
            ts.strike,
            ts.link,
            ts.hidden,
            ts.shift,
            engine,
        ));
    };
    if rich.runs.is_empty() {
        plain_run(0..rich.text.len(), &mut text, &mut spans, html, None);
        return (text, spans);
    }
    let len = rich.text.len();
    let mut cursor = 0usize;
    for run in &rich.runs {
        let start = run.range.start.min(len).max(cursor);
        let end = run.range.end.min(len).max(start);
        if start > cursor {
            plain_run(cursor..start, &mut text, &mut spans, html, None);
        }
        if end <= start {
            cursor = end.max(cursor);
            continue;
        }
        let marks = &run.marks;
        if let Some(object) = &marks.inline {
            let object_pos = DocPos {
                block: leaf.block,
                path: leaf.path.clone(),
                offset: start,
            };
            if let InlineObject::RawHtml { raw } = object
                && consume_html_tags(raw, &mut html)
            {
                cursor = end.max(cursor);
                continue;
            }
            if object.is_break() {
                let out_start = text.len();
                text.push('\n');
                spans.push(make_span(
                    out_start..text.len(),
                    ModelMap::Anchor(object_pos),
                    base_font,
                    base_color,
                    None,
                    0.0,
                    0.0,
                    None,
                    false,
                    None,
                    false,
                    0.0,
                    engine,
                ));
                cursor = end.max(cursor);
                continue;
            }
            let display = object_display(object, leaf.meta);
            let label = display
                .as_ref()
                .map_or_else(|| object_label(object), |d| d.label.clone());
            let out_start = text.len();
            text.push_str(&label);
            match display {
                Some(d) => {
                    let kbd = html.kbd > 0;
                    let sub = html.sub > 0 && html.sup == 0;
                    let sup = html.sup > 0;
                    let mut font = if d.mono {
                        Font::mono(size * typo.inline_code_ratio)
                    } else {
                        base_font
                    };
                    if matches!(object, InlineObject::FootnoteRef { .. })
                        && leaf.meta.footnote_numbers.contains_key(footnote_id(object))
                    {
                        font.size = base_font.size * 0.72;
                    }
                    if marks.bold {
                        font = font.weight(typo.bold_weight);
                    }
                    if marks.italic {
                        font = font.italic();
                    }
                    if kbd {
                        font.size = base_font.size * 0.84;
                        font.weight = font.weight.max(500);
                    }
                    if sub || sup {
                        font.size = base_font.size * 0.72;
                    }
                    let color = if d.link_color || kbd {
                        if d.link_color && !kbd {
                            colors.link
                        } else {
                            colors.inline_text
                        }
                    } else if d.mono {
                        colors.inline_text
                    } else {
                        base_color
                    };
                    let (bg, bg_radius, pad_x, border) = if d.chip {
                        (Some(colors.inline_fill), 4.0 * z, 4.0 * z, None)
                    } else if kbd {
                        (
                            Some(colors.code_header_fill),
                            4.5 * z,
                            3.5 * z,
                            Some((colors.code_border, 1.0)),
                        )
                    } else if marks.highlight {
                        (Some(colors.highlight_bg), 2.0 * z, 0.0, None)
                    } else {
                        (None, 0.0, 0.0, None)
                    };
                    let shift = if matches!(object, InlineObject::FootnoteRef { .. }) {
                        -0.35 * size
                    } else if sub {
                        0.18 * size
                    } else if sup {
                        -0.35 * size
                    } else {
                        0.0
                    };
                    spans.push(make_span(
                        out_start..text.len(),
                        ModelMap::Anchor(object_pos),
                        font,
                        color,
                        bg,
                        bg_radius,
                        pad_x,
                        border,
                        marks.delete || strike_all,
                        d.link,
                        false,
                        shift,
                        engine,
                    ));
                }
                None => {
                    let (bg, bg_radius, pad_x, border) = if kbd_or_code(&html) {
                        (
                            Some(colors.code_header_fill),
                            4.5 * z,
                            3.5 * z,
                            Some((colors.code_border, 1.0)),
                        )
                    } else {
                        (None, 0.0, 0.0, None)
                    };
                    spans.push(make_span(
                        out_start..text.len(),
                        ModelMap::Anchor(object_pos),
                        base_font,
                        base_color,
                        bg,
                        bg_radius,
                        pad_x,
                        border,
                        false,
                        None,
                        false,
                        0.0,
                        engine,
                    ));
                }
            }
            cursor = end.max(cursor);
            continue;
        }
        let Some(slice) = rich.text.get(start..end) else {
            cursor = end.max(cursor);
            continue;
        };
        let link = match &marks.link {
            Some(crate::document::LinkTarget::Inline { url, .. }) => Some(url.clone()),
            Some(crate::document::LinkTarget::Ref { identifier, .. }) => leaf
                .meta
                .definitions
                .get(&normalize_label(identifier))
                .cloned(),
            None => None,
        };
        let out_start = text.len();
        text.push_str(slice);
        let pos = DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset: start,
        };
        let ts = text_style(marks, html, link, strike_all);
        spans.push(make_span(
            out_start..text.len(),
            ModelMap::Consecutive(pos),
            ts.font,
            ts.color,
            ts.bg,
            ts.bg_radius,
            ts.pad_x,
            ts.border,
            ts.strike,
            ts.link,
            ts.hidden,
            ts.shift,
            engine,
        ));
        cursor = end.max(cursor);
    }
    if cursor < len {
        plain_run(cursor..len, &mut text, &mut spans, html, None);
    }
    (text, spans)
}

fn kbd_or_code(html: &HtmlCounters) -> bool {
    html.kbd > 0
}

fn footnote_id(object: &InlineObject) -> &str {
    match object {
        InlineObject::FootnoteRef { identifier, .. } => identifier.as_str(),
        _ => "",
    }
}
