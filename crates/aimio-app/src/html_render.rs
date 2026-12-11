//! GitHub 风格内嵌 HTML 子集渲染（Q-072）。
//!
//! gpui-base 不渲染 HTML，此前除 `<img>` 外的 HTML 一律按默认样式原样显示，
//! GitHub README 常用的 `<div align>`、`<h1>`、`<details>`、HTML 注释等会把
//! 排版打散。本插件按白名单接管常见结构：
//!
//! - HTML 注释、`<a name>` 锚点、`<details>`/`<summary>`（内容展开显示）→ 隐藏；
//! - `<div>`/`<p>` 的 `align` → 容器对齐（经共享的 [`AlignStack`] 传给块内
//!   图片与标题，到对应闭标签为止）；
//! - `<h1>`-`<h6>` → 标题（与 Markdown 标题同一套字号字重，飞书基准）；
//! - `<img>` / `<picture>`（可被 `<a>` 包裹，含深色 `<source>`）→ 块级图；
//! - `<kbd>`（行内）→ 键帽（行内代码样式）。
//!
//! 其余 HTML 维持默认原样显示（`parse` 返回 `None` 不接管），作为已知差异。
//! 属性解析沿用 [`crate::html_img`] 的手写扫描器，不引入 HTML 解析依赖。

use std::path::PathBuf;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast as mdast,
};
use gpui_kit::gpui::{
    App, FontWeight, IntoElement, ParentElement as _, Styled as _, Window, div, px,
};

use crate::document_theme;
use crate::html_img::{Align, AlignStack, HtmlImage, parse_img_tag, render_block_image};

const BLOCK: &str = "aimio-html-block";
const INLINE: &str = "aimio-html-inline";

/// 标题字号（与 `document_theme` 的 Markdown heading 一致，飞书基准）。
fn heading_size(level: u8) -> f32 {
    match level {
        1 => 26.,
        2 => 22.,
        3 => 20.,
        4 => 18.,
        _ => document_theme::BODY,
    }
}

/// 块级 HTML 白名单节点数据。
#[derive(Clone, Debug, PartialEq)]
enum BlockHtml {
    /// 注释 / 锚点 / 容器标签等：整块不渲染。
    Hidden,
    /// `<br>` 独立成块：小空隙。
    Spacer,
    Heading {
        level: u8,
        text: String,
        align: Align,
    },
    Image(HtmlImage),
}

/// 块级 HTML 白名单插件：只接 `mdast::Node::Html` 的顶层块。
pub(crate) struct HtmlBlockPlugin {
    align: AlignStack,
    base: PathBuf,
}

impl HtmlBlockPlugin {
    pub(crate) fn new(align: AlignStack, base: PathBuf) -> Self {
        Self { align, base }
    }
}

impl MarkdownPlugin for HtmlBlockPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        BLOCK
    }

    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Html(html) = node else {
            return None;
        };
        let source = cx.node_source(node).unwrap_or(html.value.as_str());
        match scan_block(&html.value, &self.align) {
            Some(action) => {
                let mut node = MarkdownNode::new(BLOCK, action.clone());
                if let BlockHtml::Heading { text, .. } = &action {
                    node = node.text(text.clone());
                }
                Some(node.markdown(source))
            }
            // 白名单之外：不接管，维持默认原样渲染。
            None => None,
        }
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        match node.data::<BlockHtml>().expect("html block data") {
            BlockHtml::Hidden => div().w_full().h(px(0.)).into_any_element(),
            BlockHtml::Spacer => div().w_full().h(px(10.)).into_any_element(),
            BlockHtml::Heading { level, text, align } => {
                let dark = cx.theme().is_dark();
                let mut row = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_size(px(heading_size(*level)))
                    .font_weight(FontWeight(500.))
                    .text_color(document_theme::text_color(dark))
                    .child(text.clone());
                if *align == Align::Right {
                    row = row.items_end();
                }
                row.into_any_element()
            }
            BlockHtml::Image(image) => render_block_image(&self.base, image, cx).into_any_element(),
        }
    }
}

/// 行内 HTML 接管节点数据。
///
/// 行内 HTML 一律不接管（gpui 默认丢弃即隐藏）；仅注释残片需要显式接管——
/// 它 strip 后为空，靠接管返回空元素避免默认渲染把空白块画出来。
#[derive(Clone, Debug, PartialEq)]
enum InlineHtml {
    /// 行内注释残片：不渲染。
    Hidden,
}

/// 行内 HTML 白名单插件：段落内的 `mdast::Node::Html` 行内节点。
#[derive(Clone, Default)]
pub(crate) struct HtmlInlinePlugin;

impl MarkdownPlugin for HtmlInlinePlugin {
    fn name(&self) -> &str {
        INLINE
    }

    fn parse(&self, node: &mdast::Node, _cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Html(html) = node else {
            return None;
        };
        scan_inline(&html.value).map(|inline| MarkdownNode::new(INLINE, inline).text(String::new()))
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        _context: &InlineRenderContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<InlineElement> {
        match node.data::<InlineHtml>().expect("html inline data") {
            InlineHtml::Hidden => Some(InlineElement::new(div().w(px(0.)))),
        }
    }
}

/// 块级扫描：统一遍历标签序列，分类并推进容器对齐状态。
/// 白名单之外（未知标签、畸形标签）返回 `None`，已压栈的对齐全部回滚。
fn scan_block(value: &str, align: &AlignStack) -> Option<BlockHtml> {
    let text = strip_comments(value);
    let tags = collect_tags(&text)?;
    // 纯注释 / 空白块。
    if tags.is_empty() {
        return Some(BlockHtml::Hidden);
    }
    // 完整闭合的 `<h1>`-`<h6>` 优先按标题处理。
    let heading = scan_heading(&text, align);
    // `<picture>` 的深色 `<source>`：标准结构里先于 `<img>` 出现，先全局取一次。
    let dark = find_dark_srcset(&text);
    let mut action: Option<BlockHtml> = None;
    let mut pushed = 0usize;
    for tag in tags {
        match tag {
            Tag::Open(name, attrs) => match name.as_str() {
                // 容器开标签：压栈并隐藏（独立开标签块；完整容器块由后续 img 标签覆盖 action）。
                "div" | "p" | "details" | "summary" | "span" => {
                    pushed += 1;
                    let value = attribute(&attrs, "align");
                    align.push(match value.as_deref() {
                        Some("center") => Align::Center,
                        Some("right") => Align::Right,
                        _ => Align::Default,
                    });
                    if action.is_none() {
                        action = Some(BlockHtml::Hidden);
                    }
                }
                // 标题标签已由 scan_heading 接管；`<picture>`/`<kbd>` 只作包裹。
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "picture" | "kbd" => {}
                // 锚点 `<a name/id>` → 隐藏；`<a href>` 包图 → action 由 `<img>` 产出，
                // 纯链接块兜底隐藏（GitHub 场景 `<a>` 块几乎都是图或锚点）。
                "a" => {
                    let anchor =
                        attribute(&attrs, "name").is_some() || attribute(&attrs, "id").is_some();
                    if (anchor || attribute(&attrs, "href").is_some()) && action.is_none() {
                        action = Some(BlockHtml::Hidden);
                    }
                }
                "img" => {
                    let start = text.to_ascii_lowercase().find("<img")?;
                    let mut image = parse_img_tag(&text[start..])?;
                    image.dark = dark.clone();
                    image.align = align.current();
                    action = Some(BlockHtml::Image(image));
                }
                // `<source …>`：白名单内但不独立产出（深色地址已全局配对）。
                "source" => {}
                "br" | "hr" => action = Some(BlockHtml::Spacer),
                _ => {
                    for _ in 0..pushed {
                        align.pop();
                    }
                    return None;
                }
            },
            Tag::SelfClosed(name, _attrs) => match name.as_str() {
                "br" | "hr" => action = Some(BlockHtml::Spacer),
                "img" => {
                    let start = text.to_ascii_lowercase().find("<img")?;
                    let mut image = parse_img_tag(&text[start..])?;
                    image.dark = dark.clone();
                    image.align = align.current();
                    action = Some(BlockHtml::Image(image));
                }
                // `<source …>` / 自闭合容器：白名单内但不独立产出。
                "source" | "picture" | "kbd" => {}
                _ => {
                    for _ in 0..pushed {
                        align.pop();
                    }
                    return None;
                }
            },
            Tag::Close(name) => match name.as_str() {
                "div" | "p" | "details" | "summary" | "span" => {
                    align.pop();
                    pushed = pushed.saturating_sub(1);
                    // 闭标签不覆盖已有产出（完整容器块可能已提取出图片/标题）。
                    if action.is_none() {
                        action = Some(BlockHtml::Hidden);
                    }
                }
                "a" | "picture" | "source" | "kbd" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {}
                _ => {
                    for _ in 0..pushed {
                        align.pop();
                    }
                    return None;
                }
            },
        }
    }
    // 标题优先于 hidden（`<div><h1>…</h1></div>` 单块场景）。
    heading.or(action)
}

/// 取块内 `media="…prefers-color-scheme: dark"` 的 `<source>` 的 `srcset` 地址。
fn find_dark_srcset(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let mut rest = lower.as_str();
    let mut offset = 0usize;
    while let Some(pos) = rest.find("<source") {
        let after = &rest[pos..];
        let end = after.find('>')?;
        let tag = &text[offset + pos..offset + pos + end];
        if tag
            .to_ascii_lowercase()
            .contains("prefers-color-scheme: dark")
            && let Some(srcset) = attribute(&attrs_of(tag), "srcset")
        {
            return Some(srcset);
        }
        offset += pos + end;
        rest = &after[end..];
    }
    None
}

/// 找完整闭合的 `<h1>`-`<h6>`，取内部纯文本。
fn scan_heading(text: &str, align: &AlignStack) -> Option<BlockHtml> {
    let lower = text.to_ascii_lowercase();
    for level in 1..=6u8 {
        let open = format!("<h{level}");
        let Some(start) = lower.find(&open) else {
            continue;
        };
        // `<h1` 后面必须是属性或 `>`（排除 `<h10` 这类前缀误配——H 标签只有 1-6，可放宽）。
        let after_open = lower[start..].find('>')?;
        let body_start = start + after_open + 1;
        let close = format!("</h{level}>");
        let Some(end) = lower[body_start..].find(&close) else {
            continue;
        };
        let inner = strip_tags(&text[body_start..body_start + end]);
        if inner.is_empty() {
            continue;
        }
        return Some(BlockHtml::Heading {
            level,
            text: inner,
            align: align.current(),
        });
    }
    None
}

/// 摘掉 HTML 注释。
fn strip_comments(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find("<!--") {
        let Some(end) = rest[start..].find("-->") else {
            break;
        };
        out.push_str(&rest[..start]);
        rest = &rest[start + end + 3..];
    }
    out.push_str(rest);
    out
}

/// 去掉所有标签，只留文本。
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    for ch in text.chars() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_owned()
}

#[derive(Debug, PartialEq)]
enum Tag {
    /// `<name attrs>`。
    Open(String, String),
    /// `<name attrs/>`。
    SelfClosed(String, String),
    /// `</name>`。
    Close(String),
}

/// 逐个收集块内的标签（不含文本内容）；遇到残缺标签返回 `None`。
fn collect_tags(value: &str) -> Option<Vec<Tag>> {
    let mut tags = Vec::new();
    let bytes = value.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                let end = value[i..].find('>')?;
                tags.push(Tag::Close(
                    value[i + 2..i + end].trim().to_ascii_lowercase(),
                ));
                i += end + 1;
                continue;
            }
            let end = find_tag_end(value, i)?;
            let tag = &value[i + 1..end];
            let (name, attrs) = match tag.split_once(|c: char| c.is_whitespace()) {
                Some((name, attrs)) => (name, attrs),
                None => (tag, ""),
            };
            let self_closed = tag.ends_with('/');
            let name = name.trim_end_matches('/').to_ascii_lowercase();
            tags.push(if self_closed {
                Tag::SelfClosed(name, attrs.trim_end_matches('/').to_owned())
            } else {
                Tag::Open(name, attrs.to_owned())
            });
            i = end + 1;
        } else {
            i += 1;
        }
    }
    Some(tags)
}

/// 找 `<…>` 的 `>`：跳过引号里的 `>`（属性值可能含 URL 参数）。
fn find_tag_end(value: &str, start: usize) -> Option<usize> {
    let mut quote = None;
    for (offset, ch) in value[start..].char_indices() {
        if offset == 0 {
            continue;
        }
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(start + offset),
            None => {}
        }
    }
    None
}

/// 从属性串里取一个属性的值（容错引号与裸值）。
fn attribute(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let pos = lower.find(name)?;
    let rest = &attrs[pos + name.len()..];
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let body = &rest[1..];
        let end = body.find(quote)?;
        return Some(body[..end].to_owned());
    }
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '>')
        .unwrap_or(rest.len());
    Some(rest[..end].to_owned())
}

/// 从 `<tag attrs>` 切片里取 attrs 部分。
fn attrs_of(tag: &str) -> String {
    let inner = tag.trim_start_matches('<').trim_end_matches('>');
    match inner.split_once(|c: char| c.is_whitespace()) {
        Some((_, attrs)) => attrs.to_owned(),
        None => String::new(),
    }
}

/// 行内扫描：`<br>`、`<kbd>`、注释 / 锚点。
fn scan_inline(value: &str) -> Option<InlineHtml> {
    let text = strip_comments(value);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(InlineHtml::Hidden);
    }
    // 其余行内 HTML 一律不接管：gpui-base 对未接管的行内 Html 默认丢弃。
    //
    // 实测（Q-072）：`<a name>` 锚点、`<br/>`、`<kbd>` 在 markdown-rs 里是独立
    // 的行内 Html 节点（`<kbd>Ctrl</kbd>` 拆成 `<kbd>` + Text + `</kbd>`），
    // 接管后 custom 节点的回退渲染会把原文显形；不接管时标签消失、内部文本
    // 正常显示——锚点/br 隐藏、kbd 退化为纯文本（键帽样式记为已知差异）。
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_comments_anchors_and_containers() {
        let align = AlignStack::default();
        assert_eq!(
            scan_block("<!-- SHIELD GROUP -->", &align),
            Some(BlockHtml::Hidden)
        );
        assert_eq!(
            scan_block("<a name=\"readme-top\"></a>", &align),
            Some(BlockHtml::Hidden)
        );
        assert_eq!(
            scan_block("<div align=\"center\">", &align),
            Some(BlockHtml::Hidden)
        );
        assert_eq!(align.current(), Align::Center);
        assert_eq!(scan_block("</div>", &align), Some(BlockHtml::Hidden));
        assert_eq!(align.current(), Align::Default);
    }

    #[test]
    fn extracts_heading_text_and_level() {
        let align = AlignStack::default();
        assert_eq!(
            scan_block("<h1>Lobe MyGo</h1>", &align),
            Some(BlockHtml::Heading {
                level: 1,
                text: "Lobe MyGo".into(),
                align: Align::Default,
            })
        );
        assert_eq!(
            scan_block("<h3 id=\"x\">The UI Kit</h3>", &align),
            Some(BlockHtml::Heading {
                level: 3,
                text: "The UI Kit".into(),
                align: Align::Default,
            })
        );
    }

    #[test]
    fn extracts_picture_with_dark_source_inside_anchor() {
        let align = AlignStack::default();
        let doc = "<a href=\"https://opencollective.com/x\" target=\"_blank\">\n  <picture>\n    <source media=\"(prefers-color-scheme: dark)\" srcset=\"dark.png?raw=true\">\n    <img src=\"light.png?raw=true\">\n  </picture>\n</a>";
        let Some(BlockHtml::Image(image)) = scan_block(doc, &align) else {
            panic!("expected image");
        };
        assert_eq!(image.src, "light.png?raw=true");
        assert_eq!(image.dark.as_deref(), Some("dark.png?raw=true"));
        assert_eq!(image.align, Align::Default);
        assert_eq!(align.current(), Align::Default);
    }

    #[test]
    fn container_align_reaches_image_and_rolls_back_on_unknown() {
        let align = AlignStack::default();
        let doc = "<div align=\"right\">\n<img src=\"back-to-top.png\">\n</div>";
        let Some(BlockHtml::Image(image)) = scan_block(doc, &align) else {
            panic!("expected image");
        };
        assert_eq!(image.align, Align::Right);
        assert_eq!(align.current(), Align::Default);
        align.push(Align::Center);
        assert_eq!(
            scan_block(
                "<div align=\"center\">\n<video src=\"x.mp4\"></video>",
                &align
            ),
            None
        );
        assert_eq!(align.current(), Align::Center);
        align.pop();
    }

    #[test]
    fn details_summary_block_is_hidden() {
        let align = AlignStack::default();
        let doc = "<details>\n<summary><kbd>Table of contents</kbd></summary>";
        assert_eq!(scan_block(doc, &align), Some(BlockHtml::Hidden));
        assert_eq!(align.current(), Align::Default);
        assert_eq!(scan_block("</details>", &align), Some(BlockHtml::Hidden));
    }

    #[test]
    fn br_block_becomes_spacer() {
        let align = AlignStack::default();
        assert_eq!(scan_block("<br>", &align), Some(BlockHtml::Spacer));
        assert_eq!(scan_block("<br/>", &align), Some(BlockHtml::Spacer));
    }

    #[test]
    fn unknown_html_stays_unclaimed() {
        let align = AlignStack::default();
        assert_eq!(scan_block("<video src=\"a.mp4\"></video>", &align), None);
        assert_eq!(scan_block("<img =1>", &align), None);
    }

    #[test]
    fn inline_scan_covers_hidden_only() {
        // 行内一律不接管（默认丢弃即隐藏）：br 换行与 kbd 键帽记为已知差异。
        assert_eq!(scan_inline("<br/>"), None);
        assert_eq!(scan_inline("text <br/> more"), None);
        assert_eq!(scan_inline("<kbd>"), None);
        assert_eq!(scan_inline("<!-- note -->"), Some(InlineHtml::Hidden));
        assert_eq!(scan_inline("<a name=\"top\"></a>"), None);
        assert_eq!(scan_inline("</a>"), None);
        assert_eq!(scan_inline("<b>bold</b>"), None);
    }

    #[test]
    fn attribute_reader_handles_quotes_and_nesting() {
        assert_eq!(
            attribute(
                "media=\"(prefers-color-scheme: dark)\" srcset=\"a\"",
                "srcset"
            ),
            Some("a".into())
        );
        assert_eq!(attribute("align='right'", "align"), Some("right".into()));
        assert_eq!(attribute("data-x=1", "data-y"), None);
    }

    #[test]
    fn tag_end_skips_angle_bracket_inside_quotes() {
        assert_eq!(find_tag_end("<a href=\"a?x=1&y=2\">", 0), Some(19));
        // 引号外的 `>` 正常返回；畸形标签是否解析失败由 `parse_img_tag` 把关。
        assert_eq!(find_tag_end("<img src=\"x\" / >", 0), Some(15));
    }
}
