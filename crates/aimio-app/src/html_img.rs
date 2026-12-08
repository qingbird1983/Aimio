//! HTML `<img>` 支持。
//!
//! gpui-base 不渲染 HTML，但文档里常用 `<img src="..." width="...">` 代替
//! Markdown 图片语法。这里用 Markdown 插件接住 `mdast::Node::Html`：能解析成
//! 图片的渲染为图片，其余 HTML 保持原样。属性解析是手写的小扫描器，不引入
//! HTML 解析依赖。

use std::path::{Path, PathBuf};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast as mdast,
};
use gpui_kit::gpui::{
    App, ImageSource, IntoElement, ParentElement as _, Styled as _, Window, div, img, px,
};

const NODE_NAME: &str = "aimio-html-image";
const MD_IMAGE: &str = "aimio-md-image";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HtmlImage {
    pub src: String,
    pub alt: String,
    pub width: Option<f32>,
}

/// 块级（`<img>` 单独成段）与行内两种插件，共用同一套解析与渲染。
#[derive(Clone)]
pub(crate) struct HtmlImagePlugin {
    base: PathBuf,
    block: bool,
}

impl HtmlImagePlugin {
    pub(crate) fn block(base: PathBuf) -> Self {
        Self { base, block: true }
    }

    pub(crate) fn inline(base: PathBuf) -> Self {
        Self { base, block: false }
    }

    fn render_image(&self, image: &HtmlImage) -> impl IntoElement {
        let source = image_source(&self.base, &image.src);
        let mut element = img(source);
        if let Some(width) = image.width {
            element = element.w(px(width));
        }
        element
    }
}

impl MarkdownPlugin for HtmlImagePlugin {
    fn is_block(&self) -> bool {
        self.block
    }

    fn name(&self) -> &str {
        NODE_NAME
    }

    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Html(html) = node else {
            return None;
        };
        let image = parse_img_tag(&html.value)?;
        Some(
            MarkdownNode::new(NODE_NAME, image.clone())
                .text(image.alt.clone())
                .markdown(cx.node_source(node).unwrap_or(html.value.as_str())),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let image = node.data::<HtmlImage>().expect("html image data");
        let mut column = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .py(px(8.))
            .child(self.render_image(image));
        if !image.alt.trim().is_empty() {
            column = column.child(
                div()
                    .mt(px(6.))
                    .text_size(px(12.))
                    .text_color(crate::document_theme::muted_color(cx.theme().is_dark()))
                    .child(image.alt.clone()),
            );
        }
        column
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        _context: &InlineRenderContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<InlineElement> {
        let image = node.data::<HtmlImage>().expect("html image data");
        Some(InlineElement::new(self.render_image(image)))
    }
}

/// 相对路径相对文档目录解析；URL / data / 绝对路径原样交给 GPUI。
pub(crate) fn image_source(base: &Path, src: &str) -> ImageSource {
    if src.starts_with("http://")
        || src.starts_with("https://")
        || src.starts_with("data:")
        || Path::new(src).is_absolute()
    {
        return ImageSource::from(src.to_owned());
    }
    ImageSource::from(base.join(src))
}

#[derive(Clone)]
pub(crate) struct MarkdownImagePlugin {
    base: PathBuf,
}

impl MarkdownImagePlugin {
    pub(crate) fn new(base: PathBuf) -> Self {
        Self { base }
    }
}

impl MarkdownPlugin for MarkdownImagePlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        MD_IMAGE
    }

    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Paragraph(paragraph) = node else {
            return None;
        };
        let mut images = paragraph.children.iter().filter_map(|child| match child {
            mdast::Node::Image(image) => Some(image),
            _ => None,
        });
        let image = images.next()?;
        if images.next().is_some() {
            return None;
        }
        // 图片与文字混排的段落保持行内图片，不做块级接管。
        if paragraph.children.iter().any(|child| {
            !matches!(child, mdast::Node::Image(_))
                && !matches!(child, mdast::Node::Text(text) if text.value.trim().is_empty())
        }) {
            return None;
        }
        let data = HtmlImage {
            src: image.url.clone(),
            alt: image.alt.clone(),
            width: None,
        };
        Some(
            MarkdownNode::new(NODE_NAME, data.clone())
                .text(data.alt.clone())
                .markdown(cx.node_source(node).unwrap_or(image.url.as_str())),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let image = node.data::<HtmlImage>().expect("markdown image data");
        let mut column = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .py(px(8.))
            .child(img(image_source(&self.base, &image.src)));
        if !image.alt.trim().is_empty() {
            column = column.child(
                div()
                    .mt(px(6.))
                    .text_size(px(12.))
                    .text_color(crate::document_theme::muted_color(cx.theme().is_dark()))
                    .child(image.alt.clone()),
            );
        }
        column
    }
}

/// 从 `<img ...>` 里取 src / alt / width；不是完整的 `<img>` 标签则返回 `None`。
fn parse_img_tag(html: &str) -> Option<HtmlImage> {
    let text = html.trim();
    if !text
        .get(..4)
        .is_some_and(|head| head.eq_ignore_ascii_case("<img"))
    {
        return None;
    }
    let mut rest = &text[4..];
    let mut src = None;
    let mut alt = String::new();
    let mut width = None;

    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return None;
        }
        if rest.starts_with('>') || rest.starts_with("/>") {
            break;
        }
        // 属性名
        let name_end = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '>' || c == '/')
            .unwrap_or(rest.len());
        if name_end == 0 {
            return None;
        }
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        if !rest.starts_with('=') {
            continue;
        }
        rest = rest[1..].trim_start();
        let (value, after) = read_value(rest)?;
        rest = after;
        match name.as_str() {
            "src" => src = Some(value),
            "alt" => alt = value,
            "width" => width = value.trim_end_matches("px").parse().ok(),
            _ => {}
        }
    }

    Some(HtmlImage {
        src: src?,
        alt,
        width,
    })
}

/// 读一个属性值：`"..."`、`'...'` 或裸值。
fn read_value(input: &str) -> Option<(String, &str)> {
    let quote = input.chars().next()?;
    if quote == '"' || quote == '\'' {
        let body = &input[1..];
        let end = body.find(quote)?;
        return Some((decode_entities(&body[..end]), &body[end + 1..]));
    }
    let end = input
        .find(|c: char| c.is_whitespace() || c == '>')
        .unwrap_or(input.len());
    Some((decode_entities(&input[..end]), &input[end..]))
}

fn decode_entities(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_img_tag_attributes() {
        let image = parse_img_tag("<img src=\"Icon.png\" alt=\"Aimio 应用图标\" width=\"240\">")
            .expect("img tag");
        assert_eq!(image.src, "Icon.png");
        assert_eq!(image.alt, "Aimio 应用图标");
        assert_eq!(image.width, Some(240.));

        let image = parse_img_tag("<IMG src='a.png'/>").expect("img tag");
        assert_eq!(image.src, "a.png");
        assert_eq!(image.width, None);
    }

    #[test]
    fn ignores_non_img_html() {
        assert!(parse_img_tag("<div>hi</div>").is_none());
        assert!(parse_img_tag("<img>").is_none());
        assert!(parse_img_tag("<img alt=\"x\">").is_none());
    }

    #[test]
    fn rejects_malformed_img_without_hanging() {
        assert!(parse_img_tag("<img src=\"a.png\" / >").is_none());
        assert!(parse_img_tag("<img / src=\"a.png\">").is_none());
        assert!(parse_img_tag("<img =1>").is_none());
        assert!(parse_img_tag("<img />").is_none());
    }

    #[test]
    fn resolves_relative_against_document_dir() {
        let base = PathBuf::from("C:/docs");
        let ImageSource::Resource(resource) = image_source(&base, "Icon.png") else {
            panic!("expected a resource path");
        };
        assert!(format!("{resource:?}").contains("docs"));
        assert!(matches!(
            image_source(&base, "https://example.com/a.png"),
            ImageSource::Resource(_)
        ));
    }
}
