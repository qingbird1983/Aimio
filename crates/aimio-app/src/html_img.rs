//! HTML `<img>` 支持。
//!
//! gpui-base 不渲染 HTML，但文档里常用 `<img src="..." width="...">` 代替
//! Markdown 图片语法。这里用 Markdown 插件接住 `mdast::Node::Html`：能解析成
//! 图片的渲染为图片，其余 HTML 保持原样。属性解析是手写的小扫描器，不引入
//! HTML 解析依赖。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownExtensions, MarkdownNode, MarkdownParseContext,
    MarkdownPlugin, markdown_ast as mdast,
};
use gpui_kit::gpui::{
    App, ImageSource, IntoElement, ObjectFit, ParentElement as _, Styled as _, StyledImage as _,
    Window, div, img,
};

use crate::document_theme::RenderEnv;

const NODE_NAME: &str = "aimio-html-image";
const MD_IMAGE: &str = "aimio-md-image";

/// HTML 容器（`<div align="…">` / `<p align="…">`）的对齐（Q-072）。
///
/// CommonMark 里容器开/闭标签与内部内容是相邻的独立块，插件又是单节点粒度，
/// 所以对齐靠插件链共享的状态栈传递：开标签压栈、闭标签弹出，期间每个块
/// 在 parse 时读当前栈顶并把对齐固化进自己的节点数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Align {
    #[default]
    Default,
    Center,
    Right,
}

/// 插件链共享的对齐状态栈（`markdown_extensions` 每次渲染新建，parse 按文档序推进）。
/// 插件会被 gpui 放进 `Send + Sync` 的解析闭包，状态用 `Arc<Mutex>` 承载。
#[derive(Clone, Default)]
pub(crate) struct AlignStack(Arc<Mutex<Vec<Align>>>);

impl AlignStack {
    /// 压入一层容器对齐。
    pub(crate) fn push(&self, align: Align) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(align);
    }

    /// 弹出栈顶；空栈时忽略（文档只写了闭标签的容错）。
    pub(crate) fn pop(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).pop();
    }

    /// 当前对齐：栈顶，空栈时为 `Default`。
    pub(crate) fn current(&self) -> Align {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last()
            .copied()
            .unwrap_or_default()
    }
}

/// 文档 Markdown 扩展的唯一构造点（Q-074 链路）：预览窗格与宫格缩略图都从
/// 这里拿插件链，[`RenderEnv`] 携带尺寸体系与资源基准——新语法插件在此接线
/// 一次即获得完整缩放能力，插件渲染里的显式尺寸一律 `env.px(n)`，直接写死
/// `px(n)` 会让该语法在缩略里比例失控。
///
/// `full = false`（宫格缩略）不挂渲染成本高的语法（frontmatter / 数学 /
/// Mermaid）：它们在缩略里降级为默认渲染（公式、代码块是纯文字，自然跟随
/// 外层字号缩放）；`full = true`（预览）挂全量。
pub(crate) fn document_extensions(env: RenderEnv, full: bool) -> MarkdownExtensions {
    let align = AlignStack::default();
    let mut extensions = MarkdownExtensions::default()
        .plugin(HtmlImagePlugin {
            env: env.clone(),
            block: true,
        })
        .plugin(HtmlImagePlugin {
            env: env.clone(),
            block: false,
        })
        .plugin(MarkdownImagePlugin {
            env: env.clone(),
            align: align.clone(),
        })
        .plugin(crate::html_render::HtmlBlockPlugin::new(env.clone(), align));
    if full {
        extensions = extensions
            .frontmatter()
            .plugin(crate::frontmatter::FrontmatterPlugin)
            .plugin(crate::html_render::HtmlInlinePlugin)
            .plugin(crate::math_plugin::MathPlugin)
            .plugin(crate::math_plugin::InlineMathPlugin)
            .plugin(crate::mermaid::MermaidPlugin);
    }
    extensions
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HtmlImage {
    pub src: String,
    pub alt: String,
    pub width: Option<f32>,
    /// `<picture>` 深色外观 `<source>` 的地址；亮暗切换在渲染时按主题即时决定。
    pub dark: Option<String>,
    /// 所在容器的对齐（parse 时固化）。
    pub align: Align,
}

impl HtmlImage {
    pub(crate) fn new(src: String, alt: String, width: Option<f32>) -> Self {
        Self {
            src,
            alt,
            width,
            dark: None,
            align: Align::Default,
        }
    }
}

/// 块级（`<img>` 单独成段）与行内两种插件，共用同一套解析与渲染。
#[derive(Clone)]
pub(crate) struct HtmlImagePlugin {
    env: RenderEnv,
    block: bool,
}

impl HtmlImagePlugin {
    fn render_image(&self, image: &HtmlImage, cx: &mut App) -> impl IntoElement {
        // 行内图也按容器宽收缩（Q-071）：写明宽度且超宽时不裁切、不撑破排版。
        // 尺寸进缩放链路（Q-074）：原始尺寸 × scale 定框，读不到头（下载中）
        // 保持 ScaleDown 原样，就绪刷新后自然带上比例。
        let mut element = img(image_source_for(&self.env.base, &image.src, cx))
            .max_w_full()
            .object_fit(ObjectFit::ScaleDown);
        if let Some(width) = image.width {
            element = element.w(self.env.px(width));
        } else if let Some((w, h)) = image_dimensions_of(&self.env.base, &image.src) {
            element = element.w(self.env.px(w)).h(self.env.px(h));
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
        render_block_image(&self.env, image, cx)
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        _context: &InlineRenderContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let image = node.data::<HtmlImage>().expect("html image data");
        Some(InlineElement::new(self.render_image(image, cx)))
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

/// 渲染时的图片源解析：远程图收归本仓下载通道（Q-073）——缓存命中直接用
/// 本地路径，未命中后台下载并返回暂缺的缓存路径（img 先占位，完成后刷新）；
/// 其余走 [`image_source`]。
pub(crate) fn image_source_for(base: &Path, src: &str, cx: &mut App) -> ImageSource {
    if crate::remote_image::is_remote(src) {
        return crate::remote_image::ensure(cx, src)
            .unwrap_or_else(|| ImageSource::from(crate::remote_image::PENDING_KEY.to_owned()));
    }
    image_source(base, src)
}

#[derive(Clone)]
pub(crate) struct MarkdownImagePlugin {
    env: RenderEnv,
    align: AlignStack,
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
        let mut data = HtmlImage::new(image.url.clone(), image.alt.clone(), None);
        data.align = self.align.current();
        Some(
            MarkdownNode::new(MD_IMAGE, data.clone())
                .text(data.alt.clone())
                .markdown(cx.node_source(node).unwrap_or(image.url.as_str())),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let image = node.data::<HtmlImage>().expect("markdown image data");
        render_block_image(&self.env, image, cx)
    }
}

/// 块级图片渲染（HTML `<img>` 与独立成段的 Markdown 图片共用）：默认居中，
/// 容器 `align="right"` 时右对齐；宽图按正文列宽收缩（Q-071）；显示尺寸经
/// [`RenderEnv`] 进缩放链路（预览全尺寸，宫格缩略微缩，Q-074）。
///
/// gpui 的 img 在图片加载后会把 Auto 高度改写成**原始像素高**（`img.rs` 的
/// request_layout），`max_w_full` 只钳宽度，于是宽图会留下「按原始高预留」的
/// 大空白（P-031）。修法：读图片头拿真实宽高，外层 div 用 `aspect_ratio` 定框、
/// img 填满框内（Contain）——布局与绘制都贴合。图片头读不到（下载中/格式
/// 不识别）时退回旧行为，等下载完成刷新后自然带上比例。
///
/// `<picture>` 有深色 source 时按当前主题即时选源，亮暗切换无需重新解析。
pub(crate) fn render_block_image(
    env: &RenderEnv,
    image: &HtmlImage,
    cx: &mut App,
) -> impl IntoElement {
    let dark = cx.theme().is_dark();
    let src = if dark {
        image.dark.as_deref().unwrap_or(&image.src)
    } else {
        &image.src
    };
    let source = image_source_for(&env.base, src, cx);
    let mut column = div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .py(env.px(8.));
    if let Some(width) = image.width {
        // 写明了宽度的图：gpui 会按该宽度推导比例高度，无需干预。
        column = column.child(
            img(source)
                .w(env.px(width))
                .max_w_full()
                .object_fit(ObjectFit::Contain),
        );
    } else {
        let element = match image_dimensions_of(&env.base, src) {
            Some((w, h)) if w > 0. && h > 0. => div()
                .max_w_full()
                .w(env.px(w))
                .aspect_ratio(w / h)
                .child(img(source).w_full().h_full().object_fit(ObjectFit::Contain)),
            // 尺寸未知（下载中/不识别的格式）：不设高度约束，img 加载后按
            // 原始尺寸渲染——可能短暂留白，刷新拿到尺寸后自然贴合。
            _ => div()
                .w_full()
                .child(img(source).max_w_full().object_fit(ObjectFit::ScaleDown)),
        };
        column = column.child(element);
    }
    if image.align == Align::Right {
        column = column.items_end();
    }
    if !image.alt.trim().is_empty() {
        column = column.child(
            div()
                .mt(env.px(6.))
                .text_size(env.px(12.))
                .text_color(crate::document_theme::muted_color(dark))
                .child(image.alt.clone()),
        );
    }
    column
}

/// 读图片的真实宽高（逻辑像素）：位图走 `image::image_dimensions`（只读文件
/// 头不解码）；SVG 是文本格式，手写解析根节点的 width/height 或 viewBox。
/// SVG 按**文件内容嗅探**判定（Q-074 复测修正）：远程徽章的 URL 普遍没有
/// `.svg` 后缀、磁盘缓存统一是 `.img`，按扩展名分流会把 SVG 文本喂给
/// `image::image_dimensions`（不认 SVG）→ 读不到尺寸 → 图片按原始像素渲染，
/// 缩放链路整体失效。
/// `src` 是远程 URL 且尚未缓存时返回 `None`（下载完成刷新后重试）。
pub(crate) fn image_dimensions_of(base: &Path, src: &str) -> Option<(f32, f32)> {
    let path = if crate::remote_image::is_remote(src) {
        crate::remote_image::cache_path(src)?
    } else if Path::new(src).is_absolute() {
        PathBuf::from(src)
    } else {
        base.join(src)
    };
    if !path.is_file() {
        return None;
    }
    if is_svg_file(&path) {
        return svg_size(&path);
    }
    let (w, h) = image::image_dimensions(&path).ok()?;
    (w > 0 && h > 0).then_some((w as f32, h as f32))
}

/// 按文件头判定 SVG 文本：`<svg` 直开或 `<?xml` 声明（判定交给 [`svg_size`]，
/// 嗅探过宽返回 `None` 走位图分支也无害——XML 图片只有 SVG 一种）。
fn is_svg_file(path: &Path) -> bool {
    use std::io::Read as _;
    let mut head = [0u8; 5];
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let Ok(read) = file.read(&mut head) else {
        return false;
    };
    let head = head[..read].to_ascii_lowercase();
    head.starts_with(b"<svg") || head == *b"<?xml"
}

/// 从 SVG 文本里提取画布尺寸：`width`/`height` 属性（px 单位或无单位），
/// 缺失时按 `viewBox` 的宽高比。
fn svg_size(path: &Path) -> Option<(f32, f32)> {
    let head = std::fs::read_to_string(path).ok()?;
    let lower = head.to_ascii_lowercase();
    let start = lower.find("<svg")?;
    let end = lower[start..].find('>')? + start;
    let tag = &head[start..end];
    let parse_px = |raw: &str| -> Option<f32> {
        let raw = raw.trim().trim_end_matches("px").trim();
        raw.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.)
    };
    let width = find_attr(tag, "width").and_then(|v| parse_px(&v));
    let height = find_attr(tag, "height").and_then(|v| parse_px(&v));
    if let (Some(w), Some(h)) = (width, height) {
        return Some((w, h));
    }
    // viewBox="min-x min-y w h"：只有比例时按 800 宽基准推导显示高度。
    let view_box = find_attr(tag, "viewbox")?;
    let nums: Vec<f32> = view_box
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|part| part.trim().parse::<f32>().ok())
        .collect();
    if nums.len() == 4 && nums[2] > 0. && nums[3] > 0. {
        let w = width.unwrap_or(800.);
        return Some((w, w * nums[3] / nums[2]));
    }
    None
}

/// 从标签属性串里取一个属性值（引号或裸值；`find_attr` 对大小写不敏感由
/// 调用方传入原文标签、此处按小写名匹配，属性名本身在 SVG 里常为小写）。
fn find_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let pos = lower.find(name)?;
    let rest = &tag[pos + name.len()..];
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

/// 从 `<img ...>` 里取 src / alt / width；不是完整的 `<img>` 标签则返回 `None`。
pub(crate) fn parse_img_tag(html: &str) -> Option<HtmlImage> {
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

    Some(HtmlImage::new(src?, alt, width))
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

#[cfg(test)]
mod svg_size_tests {
    use super::*;

    fn probe(svg: &str) -> Option<(f32, f32)> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static SEQ: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("aimio-svg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok();
        let path = dir.join(format!("probe-{}.svg", SEQ.fetch_add(1, Ordering::Relaxed)));
        std::fs::write(&path, svg).ok();
        let result = svg_size(&path);
        let _ = std::fs::remove_file(&path);
        result
    }

    #[test]
    fn svg_width_height_attrs() {
        assert_eq!(
            probe(r#"<svg xmlns="a" width="200" height="64"><circle/></svg>"#),
            Some((200., 64.))
        );
        assert_eq!(
            probe(r#"<svg width="200px" height="64px"><rect/></svg>"#),
            Some((200., 64.))
        );
    }

    #[test]
    fn svg_view_box_only_falls_back_to_ratio() {
        let size = probe(r#"<svg viewBox="0 0 2000 500"><rect/></svg>"#).expect("viewBox size");
        assert_eq!(size.0, 800.);
        assert!((size.1 - 200.).abs() < 0.01, "500/2000 * 800 = 200");
    }

    #[test]
    fn svg_missing_or_malformed_is_none() {
        assert_eq!(probe("not an svg"), None);
        assert_eq!(probe(r#"<svg><g/></svg>"#), None);
    }

    #[test]
    fn attr_reader_is_case_insensitive_on_name() {
        assert_eq!(
            find_attr(r#"<svg Width="10" HEIGHT="20">"#, "width"),
            Some("10".into())
        );
        assert_eq!(
            find_attr(r#"<svg data-width="9">"#, "width"),
            Some("9".into())
        );
    }
}
