//! L1 行内源原子采集（Phase-12 M3，自 `semantic/inline.rs` 拆出守单文件 600 行）。
//!
//! `RichText` runs（Markdown 内联）与 `RawHtml` 流式 token 展开为同一 `Atom` 序列：
//! 文本/代码/行内对象/图片/换行/HTML 开闭标签与 void 标签；链接与源偏移在此解析。

use std::collections::HashMap;

use crate::document::meta::normalize_label;
use crate::document::{InlineObject, LinkTarget as DocLinkTarget, Marks, RichText};

use super::html::{self, Token};
use super::image::{ImageNode, ImagePresentation, ImageSizing};
use super::inline::InlineCtx;
use super::inline_dialect::{DialectPiece, split_note_dialect};
use super::source::{InlineSource, SourcePiece};
use super::{InlineNode, LinkTarget, TextStyle};

pub(super) enum Atom {
    Text {
        text: String,
        style: TextStyle,
        link: Option<LinkTarget>,
        offset: Option<usize>,
    },
    Code {
        text: String,
        link: Option<LinkTarget>,
        offset: Option<usize>,
    },
    Node {
        node: InlineNode,
        link: Option<LinkTarget>,
        source: InlineSource,
    },
    Image {
        image: ImageNode,
        link: Option<LinkTarget>,
        source: InlineSource,
    },
    Break {
        hard: bool,
        source: InlineSource,
    },
    HtmlText {
        text: String,
        link: Option<LinkTarget>,
    },
    HtmlOpen {
        name: String,
        attrs: Vec<(String, String)>,
        link: Option<LinkTarget>,
    },
    HtmlClose(String),
    HtmlVoid {
        name: String,
        attrs: Vec<(String, String)>,
        link: Option<LinkTarget>,
        anchor: usize,
    },
}

pub(super) fn atomize(rich: &RichText, ctx: &InlineCtx<'_>) -> Vec<Atom> {
    let mut atoms = Vec::new();
    if rich.runs.is_empty() && !rich.text.is_empty() {
        push_text_atoms(
            rich,
            &rich.text,
            0,
            TextStyle::default(),
            None,
            ctx.image_presentation,
            &mut atoms,
        );
    }
    for run in &rich.runs {
        let Some(slice) = rich.text.get(run.range.clone()) else {
            continue;
        };
        let anchor = run.range.start.min(rich.text.len());
        let link = run
            .marks
            .link
            .as_ref()
            .map(|target| resolve_link(target, ctx.definitions));
        if let Some(object) = &run.marks.inline {
            match object {
                InlineObject::Math(tex) => atoms.push(Atom::Node {
                    node: InlineNode::Math { tex: tex.clone() },
                    link,
                    source: InlineSource::Anchor(anchor),
                }),
                InlineObject::Image { url, alt, title } => atoms.push(Atom::Image {
                    image: ImageNode::pending(
                        url,
                        alt,
                        title.clone(),
                        ctx.image_presentation,
                        ImageSizing::Natural,
                        None,
                    ),
                    link,
                    source: InlineSource::Anchor(anchor),
                }),
                InlineObject::ImageRef {
                    identifier, alt, ..
                } => atoms.push(Atom::Image {
                    image: image_for_ref(identifier, alt, ctx),
                    link,
                    source: InlineSource::Anchor(anchor),
                }),
                InlineObject::FootnoteRef { identifier, label } => atoms.push(Atom::Node {
                    node: InlineNode::FootnoteRef {
                        identifier: identifier.clone(),
                        label: label.clone(),
                        number: ctx.footnotes.get(identifier).copied(),
                    },
                    link,
                    source: InlineSource::Anchor(anchor),
                }),
                InlineObject::Break { hard } => atoms.push(Atom::Break {
                    hard: *hard,
                    source: InlineSource::Anchor(anchor),
                }),
                InlineObject::RawHtml { raw } => push_html_atoms(raw, link, anchor, &mut atoms),
            }
            continue;
        }
        if slice.is_empty() {
            continue;
        }
        if run.marks.code {
            atoms.push(Atom::Code {
                text: slice.to_owned(),
                link,
                offset: Some(anchor),
            });
        } else {
            push_text_atoms(
                rich,
                slice,
                anchor,
                style_from_marks(&run.marks),
                link,
                ctx.image_presentation,
                &mut atoms,
            );
        }
    }
    atoms
}

/// 普通文本片段 → 原子：先切出笔记方言（WikiLink / 图片嵌入 / 行内标签），
/// 其余按原 `Text` 原子输出（源偏移保持指向 `rich.text`）。
fn push_text_atoms(
    rich: &RichText,
    text: &str,
    base: usize,
    style: TextStyle,
    link: Option<LinkTarget>,
    presentation: ImagePresentation,
    atoms: &mut Vec<Atom>,
) {
    let prev_char = if base == 0 {
        None
    } else {
        rich.text.get(..base).and_then(|s| s.chars().next_back())
    };
    for piece in split_note_dialect(text, prev_char) {
        match piece {
            DialectPiece::Plain { start, end } => atoms.push(Atom::Text {
                text: text[start..end].to_owned(),
                style,
                link: link.clone(),
                offset: Some(base + start),
            }),
            DialectPiece::Tag { start, end } => atoms.push(Atom::Text {
                text: text[start..end].to_owned(),
                style: TextStyle { tag: true, ..style },
                link: link.clone(),
                offset: Some(base + start),
            }),
            DialectPiece::WikiLink {
                target,
                alias,
                anchor,
                label_start,
                label_len,
                ..
            } => atoms.push(Atom::Node {
                node: InlineNode::WikiLink {
                    target,
                    alias,
                    anchor,
                },
                link: link.clone(),
                source: InlineSource::Text(vec![SourcePiece::even(
                    label_len,
                    Some(base + label_start),
                )]),
            }),
            DialectPiece::Embed {
                start,
                target,
                width,
                ..
            } => {
                let sizing = width.map_or(ImageSizing::Natural, |w| ImageSizing::Px(w as f32));
                atoms.push(Atom::Image {
                    image: ImageNode::pending(&target, &target, None, presentation, sizing, None),
                    link: link.clone(),
                    source: InlineSource::Anchor(base + start),
                });
            }
        }
    }
}

fn push_html_atoms(raw: &str, link: Option<LinkTarget>, anchor: usize, atoms: &mut Vec<Atom>) {
    for token in html::tokenize(raw) {
        match token {
            Token::Text(text) => atoms.push(Atom::HtmlText {
                text,
                link: link.clone(),
            }),
            Token::Open { name, attrs } => {
                if name == "br" {
                    atoms.push(Atom::Break {
                        hard: true,
                        source: InlineSource::Anchor(anchor),
                    });
                } else {
                    atoms.push(Atom::HtmlOpen {
                        name,
                        attrs,
                        link: link.clone(),
                    });
                }
            }
            Token::Void { name, attrs } => {
                if name == "br" {
                    atoms.push(Atom::Break {
                        hard: true,
                        source: InlineSource::Anchor(anchor),
                    });
                } else if name == "img" {
                    atoms.push(Atom::HtmlVoid {
                        name,
                        attrs,
                        link: link.clone(),
                        anchor,
                    });
                }
            }
            Token::Close(name) => atoms.push(Atom::HtmlClose(name)),
        }
    }
}

fn resolve_link(target: &DocLinkTarget, defs: &HashMap<String, String>) -> LinkTarget {
    match target {
        DocLinkTarget::Inline { url, title } => LinkTarget::Url {
            url: url.clone(),
            title: title.clone(),
        },
        DocLinkTarget::Ref { identifier, .. } => match defs.get(&normalize_label(identifier)) {
            Some(url) => LinkTarget::Url {
                url: url.clone(),
                title: None,
            },
            None => LinkTarget::Unresolved {
                identifier: identifier.clone(),
            },
        },
    }
}

fn style_from_marks(marks: &Marks) -> TextStyle {
    TextStyle {
        bold: marks.bold,
        italic: marks.italic,
        delete: marks.delete,
        highlight: marks.highlight,
        sub: marks.sub,
        sup: marks.sup,
        underline: false,
        tag: false,
        color: None,
    }
}

fn image_for_ref(identifier: &str, alt: &str, ctx: &InlineCtx<'_>) -> ImageNode {
    match ctx.definitions.get(&normalize_label(identifier)) {
        Some(url) => ImageNode::pending(
            url,
            alt,
            None,
            ctx.image_presentation,
            ImageSizing::Natural,
            None,
        ),
        None => ImageNode::unresolved_ref(identifier, alt, ctx.image_presentation),
    }
}
