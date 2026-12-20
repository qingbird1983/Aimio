//! L1 行内语义归一：`RichText`（runs/Marks/InlineObject/RawHtml）→ 有限 `InlineNode`。
//!
//! 归一规则：
//! - 文本样式位（粗/斜/删/高亮）→ `Text` + `TextStyle`；`code` run 与 `<code>/<samp>` → `InlineCode`。
//! - 链接 mark / 引用链接 / `<a href>` → 同一 `LinkTarget`；只含单张图片的链接折叠为 `Image{link}`。
//! - `RawHtml` 流式 token 化后按开/闭标签配对：`<kbd>`/`<sub>`/`<sup>`/`<a>`/格式标签/`<img>`/`<br>`；
//!   未知标签丢弃字形、保留内容（不把标签泄漏成正文）。
//! - `**x**` / `__x__` / `<strong>x</strong>` / `<b>x</b>` 等写法在 L1 后是同一个节点。

use std::collections::HashMap;

use crate::document::meta::normalize_label;
use crate::document::{InlineObject, LinkTarget as DocLinkTarget, Marks, RichText};

use super::html::{self, Token};
use super::image::{ImageNode, ImagePresentation, ImageSizing};
use super::{InlineNode, LinkTarget, TextStyle};

/// 行内归一上下文：文档定义表、脚注编号与图片默认呈现角色。
pub(crate) struct InlineCtx<'a> {
    pub(crate) definitions: &'a HashMap<String, String>,
    pub(crate) footnotes: &'a HashMap<String, u32>,
    pub(crate) image_presentation: ImagePresentation,
}

pub(crate) fn normalize_inlines(rich: &RichText, ctx: &InlineCtx<'_>) -> Vec<InlineNode> {
    let atoms = atomize(rich, ctx);
    build(atoms, ctx.image_presentation)
}

/// 追加行内节点：相邻同样式 `Text` 合并（等价归一表要求）。
pub(crate) fn push_inline(out: &mut Vec<InlineNode>, node: InlineNode) {
    if let InlineNode::Text { text, style } = &node {
        if text.is_empty() {
            return;
        }
        if let Some(InlineNode::Text {
            text: previous,
            style: previous_style,
        }) = out.last_mut()
            && previous_style == style
        {
            previous.push_str(text);
            return;
        }
    }
    out.push(node);
}

enum Atom {
    Text {
        text: String,
        style: TextStyle,
        link: Option<LinkTarget>,
    },
    Code {
        text: String,
        link: Option<LinkTarget>,
    },
    Node {
        node: InlineNode,
        link: Option<LinkTarget>,
    },
    Image {
        image: ImageNode,
        link: Option<LinkTarget>,
    },
    Break {
        hard: bool,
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
    },
}

fn atomize(rich: &RichText, ctx: &InlineCtx<'_>) -> Vec<Atom> {
    let mut atoms = Vec::new();
    for run in &rich.runs {
        let Some(slice) = rich.text.get(run.range.clone()) else {
            continue;
        };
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
                }),
                InlineObject::ImageRef {
                    identifier, alt, ..
                } => atoms.push(Atom::Image {
                    image: image_for_ref(identifier, alt, ctx),
                    link,
                }),
                InlineObject::FootnoteRef { identifier, label } => atoms.push(Atom::Node {
                    node: InlineNode::FootnoteRef {
                        identifier: identifier.clone(),
                        label: label.clone(),
                        number: ctx.footnotes.get(identifier).copied(),
                    },
                    link,
                }),
                InlineObject::Break { hard } => atoms.push(Atom::Break { hard: *hard }),
                InlineObject::RawHtml { raw } => push_html_atoms(raw, link, &mut atoms),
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
            });
        } else {
            atoms.push(Atom::Text {
                text: slice.to_owned(),
                style: style_from_marks(&run.marks),
                link,
            });
        }
    }
    atoms
}

fn push_html_atoms(raw: &str, link: Option<LinkTarget>, atoms: &mut Vec<Atom>) {
    for token in html::tokenize(raw) {
        match token {
            Token::Text(text) => atoms.push(Atom::HtmlText {
                text,
                link: link.clone(),
            }),
            Token::Open { name, attrs } => {
                if name == "br" {
                    atoms.push(Atom::Break { hard: true });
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
                    atoms.push(Atom::Break { hard: true });
                } else if name == "img" {
                    atoms.push(Atom::HtmlVoid {
                        name,
                        attrs,
                        link: link.clone(),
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

#[derive(Clone)]
enum FrameKind {
    MarkLink(LinkTarget),
    HtmlLink(LinkTarget),
    Format(TextStyle),
    Kbd,
    Sub,
    Sup,
    Code,
}

struct Frame {
    kind: FrameKind,
    children: Vec<InlineNode>,
}

fn build(atoms: Vec<Atom>, presentation: ImagePresentation) -> Vec<InlineNode> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut out: Vec<InlineNode> = Vec::new();
    for atom in atoms {
        match atom {
            Atom::Text { text, style, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                let style = combine_styles(format_style(&frames), style);
                push_text(&mut frames, &mut out, &text, style);
            }
            Atom::Code { text, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                push_to(&mut frames, &mut out, InlineNode::InlineCode { text });
            }
            Atom::Node { node, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                push_to(&mut frames, &mut out, node);
            }
            Atom::Image { mut image, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                image.link = None;
                push_to(&mut frames, &mut out, InlineNode::Image(image));
            }
            Atom::Break { hard } => {
                sync_mark_link(&mut frames, &mut out, None);
                push_to(&mut frames, &mut out, InlineNode::Break { hard });
            }
            Atom::HtmlText { text, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                let style = format_style(&frames);
                push_text(&mut frames, &mut out, &text, style);
            }
            Atom::HtmlOpen { name, attrs, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                open_html_tag(&mut frames, &name, &attrs);
            }
            Atom::HtmlClose(name) => close_html_tag(&mut frames, &mut out, &name),
            Atom::HtmlVoid { name, attrs, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                if name == "img"
                    && let Some(image) = image_from_html_attrs(&attrs, presentation)
                {
                    push_to(&mut frames, &mut out, InlineNode::Image(image));
                }
            }
        }
    }
    sync_mark_link(&mut frames, &mut out, None);
    close_frames_through(&mut frames, &mut out, 0);
    out
}

fn image_from_html_attrs(
    attrs: &[(String, String)],
    presentation: ImagePresentation,
) -> Option<ImageNode> {
    let data = html::image_attrs_from_pairs(attrs)?;
    let sizing = data.width.unwrap_or(ImageSizing::Natural);
    Some(ImageNode::pending(
        &data.src,
        &data.alt,
        data.title,
        presentation,
        sizing,
        None,
    ))
}

fn open_html_tag(frames: &mut Vec<Frame>, name: &str, attrs: &[(String, String)]) {
    let kind = match name {
        "a" => {
            let href = html::attr(attrs, "href")
                .map(str::trim)
                .filter(|v| !v.is_empty());
            let Some(url) = href else {
                return;
            };
            FrameKind::HtmlLink(LinkTarget::Url {
                url: url.to_owned(),
                title: html::attr(attrs, "title").map(str::to_owned),
            })
        }
        "strong" | "b" => FrameKind::Format(TextStyle {
            bold: true,
            ..TextStyle::default()
        }),
        "em" | "i" => FrameKind::Format(TextStyle {
            italic: true,
            ..TextStyle::default()
        }),
        "del" | "s" | "strike" => FrameKind::Format(TextStyle {
            delete: true,
            ..TextStyle::default()
        }),
        "mark" => FrameKind::Format(TextStyle {
            highlight: true,
            ..TextStyle::default()
        }),
        "kbd" => FrameKind::Kbd,
        "sub" => FrameKind::Sub,
        "sup" => FrameKind::Sup,
        "code" | "samp" | "tt" => FrameKind::Code,
        _ => return,
    };
    frames.push(Frame {
        kind,
        children: Vec::new(),
    });
}

fn close_html_tag(frames: &mut Vec<Frame>, out: &mut Vec<InlineNode>, name: &str) {
    let index = match name {
        "a" => frames
            .iter()
            .rposition(|frame| matches!(frame.kind, FrameKind::HtmlLink(_))),
        "strong" | "b" => frames
            .iter()
            .rposition(|frame| matches!(&frame.kind, FrameKind::Format(style) if style.bold)),
        "em" | "i" => frames
            .iter()
            .rposition(|frame| matches!(&frame.kind, FrameKind::Format(style) if style.italic)),
        "del" | "s" | "strike" => frames
            .iter()
            .rposition(|frame| matches!(&frame.kind, FrameKind::Format(style) if style.delete)),
        "mark" => frames
            .iter()
            .rposition(|frame| matches!(&frame.kind, FrameKind::Format(style) if style.highlight)),
        "kbd" => frames
            .iter()
            .rposition(|frame| matches!(frame.kind, FrameKind::Kbd)),
        "sub" => frames
            .iter()
            .rposition(|frame| matches!(frame.kind, FrameKind::Sub)),
        "sup" => frames
            .iter()
            .rposition(|frame| matches!(frame.kind, FrameKind::Sup)),
        "code" | "samp" | "tt" => frames
            .iter()
            .rposition(|frame| matches!(frame.kind, FrameKind::Code)),
        _ => None,
    };
    if let Some(index) = index {
        close_frames_through(frames, out, index);
    }
}

fn format_style(frames: &[Frame]) -> TextStyle {
    let mut style = TextStyle::default();
    for frame in frames {
        if let FrameKind::Format(extra) = &frame.kind {
            style = combine_styles(style, *extra);
        }
    }
    style
}

fn combine_styles(left: TextStyle, right: TextStyle) -> TextStyle {
    TextStyle {
        bold: left.bold || right.bold,
        italic: left.italic || right.italic,
        delete: left.delete || right.delete,
        highlight: left.highlight || right.highlight,
    }
}

fn sync_mark_link(
    frames: &mut Vec<Frame>,
    out: &mut Vec<InlineNode>,
    desired: Option<&LinkTarget>,
) {
    let position = frames
        .iter()
        .rposition(|frame| matches!(frame.kind, FrameKind::MarkLink(_)));
    match (position, desired) {
        (Some(index), Some(target)) => {
            let same = matches!(
                &frames[index].kind,
                FrameKind::MarkLink(current) if current == target
            );
            if !same {
                close_frames_through(frames, out, index);
                frames.push(Frame {
                    kind: FrameKind::MarkLink(target.clone()),
                    children: Vec::new(),
                });
            }
        }
        (Some(index), None) => close_frames_through(frames, out, index),
        (None, Some(target)) => {
            // GFM 自动链接会被解析进 HTML `<a>` 内（link mark 嵌在 HtmlLink 帧里）或反之：
            // 已有同目标链接帧时不再叠第二层 `Link`。
            let already_linked = frames.iter().any(|frame| match &frame.kind {
                FrameKind::MarkLink(current) | FrameKind::HtmlLink(current) => current == target,
                _ => false,
            });
            if !already_linked {
                frames.push(Frame {
                    kind: FrameKind::MarkLink(target.clone()),
                    children: Vec::new(),
                });
            }
        }
        (None, None) => {}
    }
}

fn push_text(frames: &mut [Frame], out: &mut Vec<InlineNode>, text: &str, style: TextStyle) {
    if text.is_empty() {
        return;
    }
    push_to(
        frames,
        out,
        InlineNode::Text {
            text: text.to_owned(),
            style,
        },
    );
}

fn push_to(frames: &mut [Frame], out: &mut Vec<InlineNode>, node: InlineNode) {
    if let Some(frame) = frames.last_mut() {
        push_inline(&mut frame.children, node);
    } else {
        push_inline(out, node);
    }
}

/// 关闭 `frames[index..]`（含 `index`），逐个完成并回填到父帧或输出。
fn close_frames_through(frames: &mut Vec<Frame>, out: &mut Vec<InlineNode>, index: usize) {
    while frames.len() > index {
        let Some(frame) = frames.pop() else {
            break;
        };
        for node in finish_frame(frame) {
            push_to(frames, out, node);
        }
    }
}

fn finish_frame(frame: Frame) -> Vec<InlineNode> {
    match frame.kind {
        FrameKind::MarkLink(target) | FrameKind::HtmlLink(target) => {
            finish_link(target, frame.children)
        }
        FrameKind::Format(_) => frame.children,
        FrameKind::Kbd => wrap_container(frame.children, |children| InlineNode::Kbd { children }),
        FrameKind::Sub => wrap_container(frame.children, |children| InlineNode::Sub { children }),
        FrameKind::Sup => wrap_container(frame.children, |children| InlineNode::Sup { children }),
        FrameKind::Code => finish_code(frame.children),
    }
}

fn wrap_container(
    children: Vec<InlineNode>,
    make: fn(Vec<InlineNode>) -> InlineNode,
) -> Vec<InlineNode> {
    if children.is_empty() {
        Vec::new()
    } else {
        vec![make(children)]
    }
}

fn finish_link(target: LinkTarget, mut children: Vec<InlineNode>) -> Vec<InlineNode> {
    if children.is_empty() {
        return Vec::new();
    }
    if children.len() == 1
        && let InlineNode::Image(image) = &mut children[0]
    {
        image.link = Some(target);
        return children;
    }
    vec![InlineNode::Link { target, children }]
}

fn finish_code(children: Vec<InlineNode>) -> Vec<InlineNode> {
    fn collect_plain(nodes: &[InlineNode], out: &mut String) -> bool {
        for node in nodes {
            match node {
                InlineNode::Text { text, .. } | InlineNode::InlineCode { text } => {
                    out.push_str(text);
                }
                InlineNode::Kbd { children }
                | InlineNode::Sub { children }
                | InlineNode::Sup { children } => {
                    if !collect_plain(children, out) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        true
    }
    let mut text = String::new();
    if collect_plain(&children, &mut text) {
        vec![InlineNode::InlineCode { text }]
    } else {
        children
    }
}

/// 判断节点是否是空白文本（等价归一与徽标链派生用）。
pub(crate) fn is_blank_text(node: &InlineNode) -> bool {
    matches!(node, InlineNode::Text { text, .. } if text.chars().all(char::is_whitespace))
}
