//! L1 行内帧装配（Phase-12 M3，自 `semantic/inline.rs` 拆出守单文件 600 行）。
//!
//! 对齐/格式/链接/键帽/上下标/HTML 标签帧栈把原子流折叠为行内语义节点，
//! 并同步产出与节点形状一致的源偏移投影（`InlineSource`）。

use super::html;
use super::image::{ImageNode, ImagePresentation, ImageSizing};
use super::inline::push_sourced;
use super::inline_atoms::Atom;
use super::source::{InlineSource, SourcePiece, SourcedInline};
use super::{InlineNode, LinkTarget, TextStyle};

#[derive(Clone)]
enum FrameKind {
    MarkLink(LinkTarget),
    HtmlLink(LinkTarget),
    Format(TextStyle),
    /// 行内 HTML `style="color:…"` 的字面色帧（research 44·C2）；`tag` 供闭标签配对。
    Color {
        color: u32,
        tag: String,
    },
    Kbd,
    Sub,
    Sup,
    Code,
}

struct Frame {
    kind: FrameKind,
    children: Vec<SourcedInline>,
}

pub(super) fn build(atoms: Vec<Atom>, presentation: ImagePresentation) -> Vec<SourcedInline> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut out: Vec<SourcedInline> = Vec::new();
    for atom in atoms {
        match atom {
            Atom::Text {
                text,
                style,
                link,
                offset,
            } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                let style = combine_styles(format_style(&frames), style);
                push_text(&mut frames, &mut out, &text, style, offset);
            }
            Atom::Code { text, link, offset } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                if !text.is_empty() {
                    let source = InlineSource::Text(vec![SourcePiece::even(text.len(), offset)]);
                    push_to(
                        &mut frames,
                        &mut out,
                        InlineNode::InlineCode { text },
                        source,
                    );
                }
            }
            Atom::Node { node, link, source } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                push_to(&mut frames, &mut out, node, source);
            }
            Atom::Image {
                mut image,
                link,
                source,
            } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                image.link = None;
                push_to(&mut frames, &mut out, InlineNode::Image(image), source);
            }
            Atom::Break { hard, source } => {
                sync_mark_link(&mut frames, &mut out, None);
                push_to(&mut frames, &mut out, InlineNode::Break { hard }, source);
            }
            Atom::HtmlText { text, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                let style = format_style(&frames);
                let source = InlineSource::Text(vec![SourcePiece::even(text.len(), None)]);
                push_text_source(&mut frames, &mut out, &text, style, source);
            }
            Atom::HtmlOpen { name, attrs, link } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                open_html_tag(&mut frames, &name, &attrs);
            }
            Atom::HtmlClose(name) => close_html_tag(&mut frames, &mut out, &name),
            Atom::HtmlVoid {
                name,
                attrs,
                link,
                anchor,
            } => {
                sync_mark_link(&mut frames, &mut out, link.as_ref());
                if name == "img"
                    && let Some(image) = image_from_html_attrs(&attrs, presentation)
                {
                    push_to(
                        &mut frames,
                        &mut out,
                        InlineNode::Image(image),
                        InlineSource::Anchor(anchor),
                    );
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
    // `style="color:…"` 并入格式帧；纯颜色标签（span 等）建独立的颜色帧。
    let color = html::style_color_from_pairs(attrs);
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
            color,
            ..TextStyle::default()
        }),
        "em" | "i" => FrameKind::Format(TextStyle {
            italic: true,
            color,
            ..TextStyle::default()
        }),
        "del" | "s" | "strike" => FrameKind::Format(TextStyle {
            delete: true,
            color,
            ..TextStyle::default()
        }),
        "mark" => FrameKind::Format(TextStyle {
            highlight: true,
            color,
            ..TextStyle::default()
        }),
        // 下划线（Q-241·T4）：`<u>` 与 `<ins>`（ins 语义为插入，视觉同为下划线）。
        "u" | "ins" => FrameKind::Format(TextStyle {
            underline: true,
            color,
            ..TextStyle::default()
        }),
        "kbd" => FrameKind::Kbd,
        "sub" => FrameKind::Sub,
        "sup" => FrameKind::Sup,
        "code" | "samp" | "tt" => FrameKind::Code,
        _ => {
            let Some(color) = color else {
                return;
            };
            FrameKind::Color {
                color,
                tag: name.to_owned(),
            }
        }
    };
    frames.push(Frame {
        kind,
        children: Vec::new(),
    });
}

fn close_html_tag(frames: &mut Vec<Frame>, out: &mut Vec<SourcedInline>, name: &str) {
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
        "u" | "ins" => frames
            .iter()
            .rposition(|frame| matches!(&frame.kind, FrameKind::Format(style) if style.underline)),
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
        // 颜色帧按开标签名配对（`</span>` 关最近的 span 颜色帧）。
        _ => frames
            .iter()
            .rposition(|frame| matches!(&frame.kind, FrameKind::Color { tag, .. } if tag == name)),
    };
    if let Some(index) = index {
        close_frames_through(frames, out, index);
    }
}

fn format_style(frames: &[Frame]) -> TextStyle {
    let mut style = TextStyle::default();
    for frame in frames {
        match &frame.kind {
            FrameKind::Format(extra) => style = combine_styles(style, *extra),
            // 颜色帧按嵌套顺序覆盖（后帧 = 内层）。
            FrameKind::Color { color, .. } => style.color = Some(*color),
            _ => {}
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
        sub: left.sub || right.sub,
        sup: left.sup || right.sup,
        underline: left.underline || right.underline,
        tag: left.tag || right.tag,
        // 嵌套颜色内层覆盖（右为帧自身样式）。
        color: right.color.or(left.color),
    }
}

fn sync_mark_link(
    frames: &mut Vec<Frame>,
    out: &mut Vec<SourcedInline>,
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

fn push_text(
    frames: &mut [Frame],
    out: &mut Vec<SourcedInline>,
    text: &str,
    style: TextStyle,
    offset: Option<usize>,
) {
    if text.is_empty() {
        return;
    }
    let source = InlineSource::Text(vec![SourcePiece::even(text.len(), offset)]);
    push_text_source(frames, out, text, style, source);
}

fn push_text_source(
    frames: &mut [Frame],
    out: &mut Vec<SourcedInline>,
    text: &str,
    style: TextStyle,
    source: InlineSource,
) {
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
        source,
    );
}

fn push_to(
    frames: &mut [Frame],
    out: &mut Vec<SourcedInline>,
    node: InlineNode,
    source: InlineSource,
) {
    if let Some(frame) = frames.last_mut() {
        push_sourced(&mut frame.children, node, source);
    } else {
        push_sourced(out, node, source);
    }
}

/// 关闭 `frames[index..]`（含 `index`），逐个完成并回填到父帧或输出。
fn close_frames_through(frames: &mut Vec<Frame>, out: &mut Vec<SourcedInline>, index: usize) {
    while frames.len() > index {
        let Some(frame) = frames.pop() else {
            break;
        };
        for node in finish_frame(frame) {
            push_to(frames, out, node.node, node.source);
        }
    }
}

fn finish_frame(frame: Frame) -> Vec<SourcedInline> {
    match frame.kind {
        FrameKind::MarkLink(target) => finish_link(target, frame.children, false),
        FrameKind::HtmlLink(target) => finish_link(target, frame.children, true),
        FrameKind::Format(_) | FrameKind::Color { .. } => frame.children,
        FrameKind::Kbd => wrap_container(frame.children, |children| InlineNode::Kbd { children }),
        FrameKind::Sub => wrap_container(frame.children, |children| InlineNode::Sub { children }),
        FrameKind::Sup => wrap_container(frame.children, |children| InlineNode::Sup { children }),
        FrameKind::Code => finish_code(frame.children),
    }
}

fn wrap_container(
    children: Vec<SourcedInline>,
    make: fn(Vec<InlineNode>) -> InlineNode,
) -> Vec<SourcedInline> {
    if children.is_empty() {
        return Vec::new();
    }
    let (nodes, sources) = children
        .into_iter()
        .map(|child| (child.node, child.source))
        .unzip();
    vec![SourcedInline::new(
        make(nodes),
        InlineSource::Children(sources),
    )]
}

fn finish_link(
    target: LinkTarget,
    mut children: Vec<SourcedInline>,
    raw_html: bool,
) -> Vec<SourcedInline> {
    if children.is_empty() {
        return Vec::new();
    }
    if children.len() == 1
        && let InlineNode::Image(image) = &mut children[0].node
    {
        image.link = Some(target);
        return children;
    }
    let (nodes, sources) = children
        .into_iter()
        .map(|child| (child.node, child.source))
        .unzip();
    vec![SourcedInline::new(
        InlineNode::Link {
            target,
            children: nodes,
            anchor: None,
            raw_html,
        },
        InlineSource::Children(sources),
    )]
}

fn finish_code(children: Vec<SourcedInline>) -> Vec<SourcedInline> {
    let mut text = String::new();
    let mut pieces = Vec::new();
    for child in &children {
        if !collect_plain_node(&child.node, &child.source, &mut text, &mut pieces) {
            return children;
        }
    }
    vec![SourcedInline::new(
        InlineNode::InlineCode { text },
        InlineSource::Text(pieces),
    )]
}

fn collect_plain_node(
    node: &InlineNode,
    source: &InlineSource,
    out: &mut String,
    pieces: &mut Vec<SourcePiece>,
) -> bool {
    match node {
        InlineNode::Text { text, .. } | InlineNode::InlineCode { text } => {
            out.push_str(text);
            if !text.is_empty() {
                match source {
                    InlineSource::Text(source_pieces) => {
                        pieces.extend(source_pieces.iter().cloned())
                    }
                    _ => pieces.push(SourcePiece::even(text.len(), None)),
                }
            }
            true
        }
        InlineNode::Kbd { children }
        | InlineNode::Sub { children }
        | InlineNode::Sup { children } => {
            let InlineSource::Children(sources) = source else {
                return false;
            };
            if sources.len() != children.len() {
                return false;
            }
            children
                .iter()
                .zip(sources)
                .all(|(child, source)| collect_plain_node(child, source, out, pieces))
        }
        _ => false,
    }
}

/// 判断节点是否是空白文本（等价归一与徽标链派生用）。
pub(crate) fn is_blank_text(node: &InlineNode) -> bool {
    matches!(node, InlineNode::Text { text, .. } if text.chars().all(char::is_whitespace))
}
