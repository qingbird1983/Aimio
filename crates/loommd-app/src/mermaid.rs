//! Mermaid 图表：代码块 `mermaid` 画成图。
//!
//! Ported from quiet-md `src/mermaid.rs` (MIT, Copyright (c) 2026 s1dashu),
//! simplified to LoomMD's document theme: pele-rs lays the diagram out and
//! writes SVG, GPUI draws that SVG; results stay in memory by source + width.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::{
    MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast as mdast,
};
use gpui_kit::gpui::{
    App, Image, ImageFormat, ImageSource, IntoElement, ParentElement as _, SharedString,
    Styled as _, SvgRenderer, SvgTextFont, Window, div, img, px,
};

use crate::document_theme;

const NODE: &str = "loommd-mermaid";
const FONT_SIZE: f64 = 14.;
const WIDTH_STEP: f32 = 40.;
const MEMORY: usize = 128;

#[derive(Clone)]
pub(crate) struct Diagram {
    image: Arc<Image>,
    size: (f32, f32),
}

struct Style {
    palette: pele_rs::Palette,
    fills: [String; 8],
    font: String,
    mono: String,
}

fn style(is_dark: bool) -> Style {
    let colors = document_theme::diagram_colors(is_dark);
    let hex = |n: u32| format!("#{n:06x}");
    let series = colors.series.map(hex);
    Style {
        palette: pele_rs::Palette {
            bg: hex(colors.bg),
            fg: hex(colors.fg),
            muted: hex(colors.muted),
            line: hex(colors.line),
            surface: hex(colors.surface),
            surface_alt: hex(colors.surface_alt),
            border: hex(colors.border),
            accent: hex(colors.accent),
            critical: hex(colors.critical),
            series: series.clone(),
        },
        fills: series,
        font: theme_font(),
        mono: theme_mono(),
    }
}

/// 图表字体：系统无衬线 + 常见中文回退。
pub(crate) fn theme_font() -> String {
    if cfg!(target_os = "macos") {
        "\"Helvetica Neue\", \"PingFang SC\", sans-serif".into()
    } else if cfg!(target_os = "windows") {
        "\"Segoe UI\", \"Microsoft YaHei\", sans-serif".into()
    } else {
        "\"Noto Sans\", \"Noto Sans CJK SC\", sans-serif".into()
    }
}

pub(crate) fn theme_mono() -> String {
    if cfg!(target_os = "macos") {
        "Menlo, \"PingFang SC\", monospace".into()
    } else if cfg!(target_os = "windows") {
        "Consolas, \"Microsoft YaHei\", monospace".into()
    } else {
        "\"Noto Sans Mono\", \"Noto Sans CJK SC\", monospace".into()
    }
}

thread_local! {
    static CACHE: RefCell<HashMap<u64, Result<Diagram, String>>> = RefCell::new(HashMap::new());
}

fn cache_key(source: &str, is_dark: bool, width: f32) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    is_dark.hash(&mut hasher);
    width.to_bits().hash(&mut hasher);
    hasher.finish()
}

fn text_budget() -> usize {
    1 << 20
}

struct Measurer {
    renderer: SvgRenderer,
    font: String,
    mono: String,
}

impl pele_rs::TextMeasurer for Measurer {
    fn width(&self, text: &str, size: f64, style: pele_rs::Style) -> f64 {
        use pele_rs::Style as S;
        if text.is_empty() {
            return 0.;
        }
        let font = SvgTextFont {
            family: if style.has(S::MONO) {
                &self.mono
            } else {
                &self.font
            },
            size: size as f32,
            weight: if style.has(S::BOLD) { "bold" } else { "normal" },
            style: if style.has(S::ITALIC) {
                "italic"
            } else {
                "normal"
            },
        };
        self.renderer
            .measure_text_width(text, &font)
            .map(f64::from)
            .unwrap_or(0.)
    }
}

/// 画一张图；失败时返回给用户看的原因。
pub(crate) fn draw(
    source: &str,
    is_dark: bool,
    width: f32,
    renderer: &SvgRenderer,
) -> Result<Diagram, String> {
    let width = (width / WIDTH_STEP).floor().max(1.) * WIDTH_STEP;
    let key = cache_key(source, is_dark, width);
    if let Some(hit) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return hit;
    }
    let result = draw_inner(source, is_dark, width, renderer);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > MEMORY {
            c.clear();
        }
        c.insert(key, result.clone());
    });
    result
}

fn draw_inner(
    source: &str,
    is_dark: bool,
    width: f32,
    renderer: &SvgRenderer,
) -> Result<Diagram, String> {
    let style = style(is_dark);
    let measurer = pele_rs::CachingMeasurer::new(
        Measurer {
            renderer: renderer.clone(),
            font: style.font.clone(),
            mono: style.mono.clone(),
        },
        text_budget(),
    );
    let mut options = pele_rs::RenderOptions {
        font_family: Some(style.font.clone()),
        font_family_mono: Some(style.mono.clone()),
        font_size: Some(FONT_SIZE),
        max_width: Some(width as f64),
        links: false,
        images: false,
        palette: Some(style.palette.clone()),
        config: Some(series_config(&style.fills, &style.palette.series)),
        measurer: Some(Box::new(measurer)),
        ..Default::default()
    };
    let parsed = pele_rs::parse(
        source,
        &pele_rs::ParseOptions {
            limits: options.limits,
            config: options.config.clone(),
        },
    )
    .map_err(|e| format!("不是 Mermaid 图表：{}", e.message))?;
    let mut rendered = parsed
        .render(&options)
        .map_err(|e| format!("图表渲染失败：{}", e.message))?;
    // 横向太宽时改竖排（quiet-md 的口径）。
    if rendered.width > 1.25 * width as f64
        && matches!(
            parsed.kind(),
            pele_rs::DiagramKind::Flowchart
                | pele_rs::DiagramKind::Class
                | pele_rs::DiagramKind::GitGraph
        )
    {
        options.direction_breakpoint = Some(f64::MAX);
        if let Ok(down) = parsed.render(&options)
            && down.width < rendered.width
        {
            rendered = down;
        }
    }
    if !(rendered.width.is_finite()
        && rendered.height.is_finite()
        && rendered.width > 0.
        && rendered.height > 0.)
    {
        return Err("图表没有尺寸".into());
    }
    let svg = sized(
        &rendered.svg,
        (rendered.width, rendered.height),
        pixel_scale((rendered.width, rendered.height), width as f64),
        &style.font,
    )
    .ok_or_else(|| "图表没有尺寸".to_string())?;
    Ok(Diagram {
        image: Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes())),
        size: (rendered.width as f32, rendered.height as f32),
    })
}

fn pixel_scale((w, h): (f64, f64), width: f64) -> f64 {
    const PIXELS: f64 = 4096. * 4096.;
    (2. * (width / w).min(1.)).min((PIXELS / (w * h)).sqrt())
}

/// Mermaid 的 themeVariables：饼图 / git / xyChart 的系列色（Pele 不读 CSS 变量）。
fn series_config(series: &[String; 8], lines: &[String; 8]) -> String {
    let mut vars = serde_json::Map::new();
    for (i, (color, line)) in series.iter().zip(lines).enumerate() {
        vars.insert(format!("pie{}", i + 1), color.as_str().into());
        vars.insert(format!("git{i}"), line.as_str().into());
        vars.insert(format!("cScale{i}"), color.as_str().into());
    }
    vars.insert(
        "xyChart".into(),
        serde_json::json!({ "plotColorPalette": lines.join(",") }),
    );
    serde_json::json!({ "themeVariables": vars }).to_string()
}

fn sized(svg: &str, (w, h): (f64, f64), scale: f64, font: &str) -> Option<String> {
    let start = svg.find("<svg")?;
    let end = start + svg[start..].find('>')?;
    let root = &svg[start..end];
    let attr = |name: &str| -> Option<(usize, usize)> {
        let i = root.find(&format!(" {name}=\""))?;
        let close = i + name.len() + 3 + root[i + name.len() + 3..].find('"')?;
        Some((i, close + 1))
    };
    let mut cut: Vec<(usize, usize)> = ["width", "height", "font-family"]
        .iter()
        .filter_map(|n| attr(n))
        .collect();
    cut.sort();
    let mut out = String::with_capacity(svg.len() + 80);
    out.push_str(&svg[..start]);
    let mut at = 0;
    for (a, b) in cut {
        out.push_str(&root[at..a]);
        at = b;
    }
    let root = &root[at..];
    out.push_str(root.strip_suffix('/').unwrap_or(root));
    out.push_str(&format!(
        " width=\"{}\" height=\"{}\" font-family=\"{}\"",
        scale * w,
        scale * h,
        font.replace('&', "&amp;").replace('"', "&quot;")
    ));
    if root.ends_with('/') {
        out.push('/');
    }
    out.push_str(&svg[end..]);
    Some(out)
}

#[derive(Clone)]
struct Source(String);

pub(crate) struct MermaidPlugin;

impl MarkdownPlugin for MermaidPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        NODE
    }

    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Code(code) = node else {
            return None;
        };
        if !code
            .lang
            .as_deref()
            .is_some_and(|lang| lang.eq_ignore_ascii_case("mermaid"))
        {
            return None;
        }
        Some(
            MarkdownNode::new(NODE, Source(code.value.clone()))
                .text(code.value.clone())
                .markdown(cx.node_source(node).unwrap_or(code.value.as_str())),
        )
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Source(source) = node.data::<Source>().expect("mermaid source");
        let is_dark = cx.theme().is_dark();
        let column = (f32::from(window.viewport_size().width) - 96.).clamp(320., 820.);
        match draw(source, is_dark, column, &cx.svg_renderer()) {
            Ok(diagram) => {
                let (w, h) = diagram.size;
                let scale = (column / w).min(1.);
                div().w_full().flex().justify_center().py(px(12.)).child(
                    img(ImageSource::Image(diagram.image))
                        .w(px(w * scale))
                        .h(px(h * scale)),
                )
            }
            Err(error) => {
                let text = SharedString::from(source.clone());
                div()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .p(px(12.))
                    .text_size(px(14.))
                    .child(div().text_color(cx.theme().danger).child(error))
                    .child(div().mt(px(8.)).child(text))
            }
        }
    }
}
