//! 行内公式混排的富文本 runs 采集（Phase-12 W1，自 `math_inline.rs` 拆出）。

use aimio_richtext::meta::normalize_label;
use aimio_richtext::{DocPos, InlineObject, LinkTarget, Marks, OBJECT_CHAR};
use cpui::{Color, Font, FontSystem, FontWeight};

use crate::preview::document_theme::DocumentColors;
use crate::preview::footnote::{FOOTNOTE_DEF_PREFIX, superscript};
use crate::preview::typography::Typography;

use super::inline::Leaf;
use super::math_inline::{Kind, Tok};
use super::types::ModelMap;

#[allow(clippy::too_many_arguments)]
pub(super) fn collect(
    leaf: &Leaf<'_>,
    typo: &Typography,
    colors: &DocumentColors,
    fonts: &FontSystem,
    base_weight: FontWeight,
    size: f32,
    base_color: Color,
    out: &mut Vec<Tok>,
) {
    let rich = leaf.rich;
    let len = rich.text.len();
    if rich.runs.is_empty() {
        collect_segment(
            leaf,
            typo,
            colors,
            fonts,
            base_weight,
            size,
            base_color,
            &Marks::default(),
            0,
            &rich.text,
            out,
        );
        return;
    }
    let mut cursor = 0usize;
    for run in &rich.runs {
        let start = run.range.start.min(len).max(cursor);
        let end = run.range.end.min(len).max(start);
        if start > cursor
            && let Some(slice) = rich.text.get(cursor..start)
        {
            collect_segment(
                leaf,
                typo,
                colors,
                fonts,
                base_weight,
                size,
                base_color,
                &Marks::default(),
                cursor,
                slice,
                out,
            );
        }
        if end > start
            && let Some(slice) = rich.text.get(start..end)
        {
            collect_segment(
                leaf,
                typo,
                colors,
                fonts,
                base_weight,
                size,
                base_color,
                &run.marks,
                start,
                slice,
                out,
            );
        }
        cursor = end.max(cursor);
    }
    if cursor < len
        && let Some(slice) = rich.text.get(cursor..len)
    {
        collect_segment(
            leaf,
            typo,
            colors,
            fonts,
            base_weight,
            size,
            base_color,
            &Marks::default(),
            cursor,
            slice,
            out,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_segment(
    leaf: &Leaf<'_>,
    typo: &Typography,
    colors: &DocumentColors,
    fonts: &FontSystem,
    base_weight: FontWeight,
    size: f32,
    base_color: Color,
    marks: &Marks,
    base_offset: usize,
    slice: &str,
    out: &mut Vec<Tok>,
) {
    if let Some(object) = &marks.inline {
        collect_object(
            leaf,
            colors,
            fonts,
            size,
            base_color,
            marks,
            object,
            base_offset,
            out,
        );
        return;
    }
    let link = match &marks.link {
        Some(LinkTarget::Inline { url, .. }) => Some(url.clone()),
        Some(LinkTarget::Ref { identifier, .. }) => leaf
            .meta
            .definitions
            .get(&normalize_label(identifier))
            .cloned(),
        None => None,
    };
    let mut font = Font::ui(size);
    if marks.bold {
        font = font.weight(FontWeight(600));
    } else {
        font = font.weight(base_weight);
    }
    let color = if marks.code {
        base_color
    } else if link.is_some() {
        colors.marker
    } else {
        base_color
    };
    let bg = marks.highlight.then_some(colors.highlight_bg);
    if marks.code {
        let mut code_font = Font::mono(size * typo.inline_code_ratio);
        if marks.bold {
            code_font = code_font.weight(FontWeight(600));
        }
        if marks.italic {
            code_font = code_font.italic();
        }
        let width = fonts.measure(code_font, slice) + 6.0;
        out.push(Tok {
            display: slice.to_owned(),
            model: ModelMap::Consecutive(DocPos {
                block: leaf.block,
                path: leaf.path.clone(),
                offset: base_offset,
            }),
            width,
            kind: Kind::Code {
                font: code_font,
                color,
                strike: marks.delete,
            },
        });
        return;
    }
    let mut byte = 0usize;
    let mut word = String::new();
    let mut word_start = 0usize;
    for ch in slice.chars() {
        let ch_len = ch.len_utf8();
        if ch == '\n' {
            flush_word(
                &mut word,
                word_start,
                font,
                color,
                bg,
                marks.delete,
                &link,
                base_offset,
                leaf,
                fonts,
                out,
            );
            out.push(Tok {
                display: "\n".to_owned(),
                model: ModelMap::Consecutive(DocPos {
                    block: leaf.block,
                    path: leaf.path.clone(),
                    offset: base_offset + byte,
                }),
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
            flush_word(
                &mut word,
                word_start,
                font,
                color,
                bg,
                marks.delete,
                &link,
                base_offset,
                leaf,
                fonts,
                out,
            );
            if !out.last().is_some_and(Tok::is_space) {
                let display = " ".to_owned();
                let width = fonts.measure(font, &display);
                out.push(Tok {
                    display,
                    model: ModelMap::Consecutive(DocPos {
                        block: leaf.block,
                        path: leaf.path.clone(),
                        offset: base_offset + byte,
                    }),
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
            flush_word(
                &mut word,
                word_start,
                font,
                color,
                bg,
                marks.delete,
                &link,
                base_offset,
                leaf,
                fonts,
                out,
            );
            let display = ch.to_string();
            let width = fonts.measure(font, &display);
            out.push(Tok {
                display,
                model: ModelMap::Consecutive(DocPos {
                    block: leaf.block,
                    path: leaf.path.clone(),
                    offset: base_offset + byte,
                }),
                width,
                kind: Kind::Text {
                    font,
                    color,
                    bg,
                    strike: marks.delete,
                    link: link.clone(),
                },
            });
        }
        byte += ch_len;
    }
    flush_word(
        &mut word,
        word_start,
        font,
        color,
        bg,
        marks.delete,
        &link,
        base_offset,
        leaf,
        fonts,
        out,
    );
}

#[allow(clippy::too_many_arguments)]
fn flush_word(
    word: &mut String,
    word_start: usize,
    font: Font,
    color: Color,
    bg: Option<Color>,
    strike: bool,
    link: &Option<String>,
    base_offset: usize,
    leaf: &Leaf<'_>,
    fonts: &FontSystem,
    out: &mut Vec<Tok>,
) {
    if word.is_empty() {
        return;
    }
    let display = std::mem::take(word);
    let width = fonts.measure(font, &display);
    out.push(Tok {
        display,
        model: ModelMap::Consecutive(DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset: base_offset + word_start,
        }),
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

#[allow(clippy::too_many_arguments)]
fn collect_object(
    leaf: &Leaf<'_>,
    colors: &DocumentColors,
    fonts: &FontSystem,
    size: f32,
    base_color: Color,
    marks: &Marks,
    object: &InlineObject,
    offset: usize,
    out: &mut Vec<Tok>,
) {
    let anchor = ModelMap::Anchor(DocPos {
        block: leaf.block,
        path: leaf.path.clone(),
        offset,
    });
    let run_font = |bold: bool, italic: bool| {
        let mut font = Font::ui(size);
        if bold {
            font = font.weight(FontWeight(600));
        }
        if italic {
            font = font.italic();
        }
        font
    };
    let font = run_font(marks.bold, marks.italic);
    match object {
        InlineObject::Math(tex) => {
            let laid = leaf
                .math
                .borrow_mut()
                .layout(tex, false, size, base_color, fonts);
            match laid {
                Some(math) => {
                    let width = math.w;
                    out.push(Tok {
                        display: OBJECT_CHAR.to_string(),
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
                    let width = fonts.measure(font, &raw);
                    out.push(Tok {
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
        InlineObject::Image { .. } | InlineObject::ImageRef { .. } => {
            let meta = aimio_richtext::meta::image_object_meta(object, &leaf.meta.definitions);
            let (display, link) = match meta {
                Some(meta) => {
                    let label = if meta.alt.is_empty() {
                        format!("🖼 {}", meta.url)
                    } else {
                        format!("🖼 {}", meta.alt)
                    };
                    (label, Some(meta.url))
                }
                None => match object {
                    InlineObject::ImageRef {
                        identifier,
                        label,
                        alt,
                    } => {
                        let name = label.as_deref().unwrap_or(identifier);
                        (format!("![{alt}][{name}]"), None)
                    }
                    _ => ("🖼".to_owned(), None),
                },
            };
            let width = fonts.measure(font, &display);
            out.push(Tok {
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
        InlineObject::FootnoteRef { identifier, label } => {
            let (display, link) = match leaf.meta.footnote_numbers.get(identifier) {
                Some(number) => (
                    superscript(*number),
                    Some(format!("{FOOTNOTE_DEF_PREFIX}{number}")),
                ),
                None => {
                    let name = label.as_deref().unwrap_or(identifier);
                    (format!("[^{name}]"), None)
                }
            };
            let width = fonts.measure(font, &display);
            out.push(Tok {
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
        InlineObject::RawHtml { raw } => {
            let width = fonts.measure(font, raw);
            out.push(Tok {
                display: raw.clone(),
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
        InlineObject::Break { .. } => {
            out.push(Tok {
                display: "\n".to_owned(),
                model: anchor,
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
    }
}
