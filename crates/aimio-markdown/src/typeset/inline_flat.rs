//! 行内排版前展平：L1 语义树 → 带样式/链接/源映射的线性原子序列（L3 唯一入口）。
//!
//! 链接/键帽/上下标容器在此解析为原子上的上下文属性；段落图片分组、行内 spans 与
//! 行内公式混排都消费同一份 `FlatInline`，不直接接触 `RichText`/`RawHtml`/`OBJECT_CHAR`。

use crate::render::SyntaxColors;
use crate::render::highlight::{Language, TokenKind, highlight_source};
use crate::scene::Color;
use crate::semantic::source::{InlineSource, SourcedInline};
use crate::semantic::{ImageNode, InlineNode, LinkTarget, TextStyle, wiki_link_label};

#[derive(Clone, Debug)]
pub(crate) enum FlatNode {
    Text(String),
    InlineCode(String),
    Math(String),
    Image(ImageNode),
    FootnoteRef {
        identifier: String,
        label: Option<String>,
        number: Option<u32>,
    },
    Break,
    InlineUnknown {
        fallback_text: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct FlatInline {
    pub(crate) node: FlatNode,
    pub(crate) style: TextStyle,
    pub(crate) kbd: bool,
    pub(crate) sub: bool,
    pub(crate) sup: bool,
    pub(crate) link: Option<String>,
    /// 链接在 Markdown 标记中的闭合片段（`](url)` / `][id]`），仅用于显示标记。
    pub(crate) link_markup: Option<String>,
    /// 合成源码卡的语法高亮色（`None` = 跟随行内基础色；普通文本原子恒为 `None`）。
    pub(crate) color: Option<Color>,
    /// WikiLink 缺失态（App 解析结果表注入；仅 `WikiLink` 原子可能为 true）。
    pub(crate) wiki_missing: bool,
    /// 方言标记显隐（开标记, 闭标记）：reveal 时在原显示文字两侧绘制原语法。
    pub(crate) markup: Option<(usize, String, String)>,
    pub(crate) source: InlineSource,
}

impl FlatInline {
    pub(crate) fn is_image(&self) -> bool {
        matches!(self.node, FlatNode::Image(_))
    }

    pub(crate) fn image(&self) -> Option<&ImageNode> {
        match &self.node {
            FlatNode::Image(image) => Some(image),
            _ => None,
        }
    }

    /// 参与文本段/打断连续图片组的可见内容（空白、换行、无效标签不算）。
    pub(crate) fn is_visible(&self) -> bool {
        match &self.node {
            FlatNode::Text(text) | FlatNode::InlineCode(text) => {
                text.chars().any(|ch| !ch.is_whitespace())
            }
            FlatNode::Math(_) | FlatNode::Image(_) | FlatNode::FootnoteRef { .. } => true,
            FlatNode::Break => false,
            FlatNode::InlineUnknown { fallback_text } => {
                fallback_text.chars().any(|ch| !ch.is_whitespace())
            }
        }
    }
}

#[derive(Clone, Default)]
struct Ctx<'a> {
    style: TextStyle,
    kbd: bool,
    sub: bool,
    sup: bool,
    link: Option<String>,
    link_markup: Option<String>,
    ui: Option<&'a super::types::UiState>,
}

fn combine(left: TextStyle, right: TextStyle) -> TextStyle {
    TextStyle {
        bold: left.bold || right.bold,
        italic: left.italic || right.italic,
        delete: left.delete || right.delete,
        highlight: left.highlight || right.highlight,
        sub: left.sub || right.sub,
        sup: left.sup || right.sup,
        underline: left.underline || right.underline,
        tag: left.tag || right.tag,
        // 容器样式为左、节点自身为右：颜色内层覆盖。
        color: right.color.or(left.color),
    }
}

pub(crate) fn flatten_inlines(
    inlines: &[SourcedInline],
    ui: &super::types::UiState,
) -> Vec<FlatInline> {
    let mut out = Vec::new();
    let ctx = Ctx {
        ui: Some(ui),
        ..Default::default()
    };
    for inline in inlines {
        flatten_node(&inline.node, Some(&inline.source), &ctx, &mut out);
    }
    out
}

fn flatten_node(
    node: &InlineNode,
    source: Option<&InlineSource>,
    ctx: &Ctx<'_>,
    out: &mut Vec<FlatInline>,
) {
    let source = source.cloned().unwrap_or(InlineSource::Synthetic);
    let styled = |node, style: TextStyle, out: &mut Vec<FlatInline>| {
        out.push(FlatInline {
            node,
            style,
            kbd: ctx.kbd,
            // 下标/上标双路合流（Q-241·T6）：HTML `<sub>/<sup>` 走容器 ctx，
            // 方言 `~x~/^x^` 走样式位，两路任一命中即可。
            sub: ctx.sub || style.sub,
            sup: ctx.sup || style.sup,
            link: ctx.link.clone(),
            link_markup: ctx.link_markup.clone(),
            // HTML style color 的字面色（0xRRGGBB）→ L2 场景色（research 44·C2）。
            color: style.color.map(Color::hex),
            wiki_missing: false,
            markup: None,
            source: source.clone(),
        });
    };
    match node {
        InlineNode::Text { text, style } => {
            styled(
                FlatNode::Text(text.clone()),
                combine(ctx.style, *style),
                out,
            );
        }
        InlineNode::InlineCode { text } => {
            styled(FlatNode::InlineCode(text.clone()), ctx.style, out);
        }
        InlineNode::Math { tex } => styled(FlatNode::Math(tex.clone()), ctx.style, out),
        InlineNode::Image(image) => {
            let (link, link_markup) = match &image.link {
                Some(LinkTarget::Url { url, .. }) => (Some(url.clone()), Some(format!("]({url})"))),
                Some(LinkTarget::Unresolved { identifier }) => {
                    (None, Some(format!("][{identifier}]")))
                }
                None => (ctx.link.clone(), ctx.link_markup.clone()),
            };
            out.push(FlatInline {
                node: FlatNode::Image(image.clone()),
                style: ctx.style,
                kbd: ctx.kbd,
                sub: ctx.sub || ctx.style.sub,
                sup: ctx.sup || ctx.style.sup,
                link,
                link_markup,
                color: None,
                wiki_missing: false,
                markup: None,
                source,
            });
        }
        InlineNode::FootnoteRef {
            identifier,
            label,
            number,
        } => styled(
            FlatNode::FootnoteRef {
                identifier: identifier.clone(),
                label: label.clone(),
                number: *number,
            },
            ctx.style,
            out,
        ),
        InlineNode::Break { .. } => styled(FlatNode::Break, ctx.style, out),
        InlineNode::InlineUnknown { fallback_text, .. } => styled(
            FlatNode::InlineUnknown {
                fallback_text: fallback_text.clone(),
            },
            ctx.style,
            out,
        ),
        InlineNode::WikiLink {
            target,
            alias,
            anchor,
        } => {
            // Phase-30 M3：显示文字由三要素派生；内部链接走链接通道（链接色/下划线/命中），
            // 目标编码为 `[[target#anchor]]`，App 按 `[[` 前缀分流到工作区解析。
            let label = wiki_link_label(target, alias.as_deref(), anchor.as_deref());
            let href = crate::semantic::wiki_link_href(target, anchor.as_deref());
            let wiki_missing = ctx
                .ui
                .is_some_and(|ui| ui.wiki_status(&href) == super::types::WikiLinkStatus::Missing);
            let anchor_part = anchor
                .as_deref()
                .map(|a| format!("#{a}"))
                .unwrap_or_default();
            let (open, close) = if alias.is_some() {
                (format!("[[{target}{anchor_part}|"), "]]".to_owned())
            } else if target.is_empty() {
                ("[[#".to_owned(), "]]".to_owned())
            } else {
                ("[[".to_owned(), format!("{anchor_part}]]"))
            };
            let markup_key = match &source {
                InlineSource::Text(pieces) => pieces.first().and_then(|p| p.offset).unwrap_or(0),
                InlineSource::Anchor(offset) => *offset,
                _ => 0,
            };
            out.push(FlatInline {
                node: FlatNode::Text(label),
                style: ctx.style,
                kbd: ctx.kbd,
                sub: ctx.sub || ctx.style.sub,
                sup: ctx.sup || ctx.style.sup,
                link: Some(href),
                link_markup: None,
                color: None,
                wiki_missing,
                markup: Some((markup_key, open, close)),
                source,
            });
        }
        InlineNode::Link {
            target,
            children,
            anchor,
            raw_html,
        } => {
            let (link, link_markup) = match target {
                LinkTarget::Url { url, .. } => (Some(url.clone()), Some(format!("]({url})"))),
                LinkTarget::Unresolved { identifier } => (None, Some(format!("][{identifier}]"))),
            };
            let mut next = ctx.clone();
            next.link = link;
            next.link_markup = link_markup;
            let _ = (anchor, raw_html);
            flatten_children(children, Some(&source), &next, out);
        }
        InlineNode::Kbd { children } => {
            let mut next = ctx.clone();
            next.kbd = true;
            flatten_children(children, Some(&source), &next, out);
        }
        InlineNode::Sub { children } => {
            let mut next = ctx.clone();
            next.sub = true;
            flatten_children(children, Some(&source), &next, out);
        }
        InlineNode::Sup { children } => {
            let mut next = ctx.clone();
            next.sup = true;
            flatten_children(children, Some(&source), &next, out);
        }
    }
}

fn flatten_children(
    children: &[InlineNode],
    source: Option<&InlineSource>,
    ctx: &Ctx,
    out: &mut Vec<FlatInline>,
) {
    let child_sources = match source {
        Some(InlineSource::Children(sources)) => Some(sources.as_slice()),
        _ => None,
    };
    for (index, child) in children.iter().enumerate() {
        let child_source = child_sources.and_then(|sources| sources.get(index));
        flatten_node(child, child_source, ctx, out);
    }
}

/// 合成纯文本行内原子（回退源码/摘要/错误提示；模型位置按旧 `RichText::plain` 指向开头）。
pub(crate) fn synthetic_text(text: &str) -> Vec<FlatInline> {
    synthetic_text_at(text, 0)
}

/// 合成纯文本原子并把模型偏移锚到 `offset`（源码卡显示整块 raw 的子串时映射回 raw 偏移）。
pub(crate) fn synthetic_text_at(text: &str, offset: usize) -> Vec<FlatInline> {
    if text.is_empty() {
        return Vec::new();
    }
    vec![FlatInline {
        node: FlatNode::Text(text.to_owned()),
        style: TextStyle::default(),
        kbd: false,
        sub: false,
        sup: false,
        link: None,
        link_markup: None,
        color: None,
        wiki_missing: false,
        markup: None,
        source: InlineSource::Text(vec![crate::semantic::source::SourcePiece::even(
            text.len(),
            Some(offset),
        )]),
    }]
}

/// 合成带语法高亮的纯文本原子（源码卡）：按 `highlight_source` 的 token 切片段并把
/// 主题语法色写进原子 `color`；模型偏移仍按 `offset + 字节位置` 连续映射（spans/leaves 不变）。
pub(crate) fn synthetic_highlighted_at(
    text: &str,
    offset: usize,
    language: Option<&'static Language>,
    syntax: &SyntaxColors,
    base: Color,
) -> Vec<FlatInline> {
    if text.is_empty() {
        return Vec::new();
    }
    let Some(language) = language else {
        return synthetic_text_at(text, offset);
    };
    let lines = highlight_source(Some(language), text);
    let mut atoms = Vec::new();
    let mut line_start = 0usize;
    for (line_index, line) in text.split('\n').enumerate() {
        let line_end = line_start + line.len();
        let next_line = line_end < text.len();
        let tokens = lines.get(line_index).map(Vec::as_slice).unwrap_or(&[]);
        let mut at = 0usize;
        for token in tokens {
            let start = token.start.min(line.len());
            let end = token.end.min(line.len());
            if start < at
                || start >= end
                || !line.is_char_boundary(start)
                || !line.is_char_boundary(end)
            {
                continue;
            }
            if start > at {
                push_source_atom(
                    &mut atoms,
                    text,
                    line_start + at,
                    line_start + start,
                    offset,
                    None,
                );
            }
            let color = match token.kind {
                TokenKind::Text => base,
                kind => syntax.of(kind),
            };
            push_source_atom(
                &mut atoms,
                text,
                line_start + start,
                line_start + end,
                offset,
                Some(color),
            );
            at = end;
        }
        // 行尾余量连同行末换行（下一行存在时）一起收进一个基础色原子，空行也能保留换行。
        let tail_end = line.len() + usize::from(next_line);
        if at < tail_end {
            push_source_atom(
                &mut atoms,
                text,
                line_start + at,
                line_start + tail_end,
                offset,
                None,
            );
        }
        line_start = line_end + usize::from(next_line);
    }
    atoms
}

fn push_source_atom(
    atoms: &mut Vec<FlatInline>,
    text: &str,
    start: usize,
    end: usize,
    offset: usize,
    color: Option<Color>,
) {
    if start >= end {
        return;
    }
    atoms.push(FlatInline {
        node: FlatNode::Text(text[start..end].to_owned()),
        style: TextStyle::default(),
        kbd: false,
        sub: false,
        sup: false,
        link: None,
        link_markup: None,
        color,
        wiki_missing: false,
        markup: None,
        source: InlineSource::Text(vec![crate::semantic::source::SourcePiece::even(
            end - start,
            Some(offset + start),
        )]),
    });
}

/// 旧 `inline_spans::object_label` 同口径的对象展示标签（公式/图片/脚注）。
pub(crate) fn image_object_label(alt: &str, source: &str) -> String {
    if alt.trim().is_empty() {
        format!("🖼 {source}")
    } else {
        format!("🖼 {alt}")
    }
}
