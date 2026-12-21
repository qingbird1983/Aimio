//! cpui 端口适配层（审计 27·20 从 `cache.rs` 拆出）：文本测量 / 媒体图像解码与公式图表
//! 缓存 / 文案键 / 场景门面。`LayoutCache` 状态管理留在 `cache.rs`，排版几何全部来自
//! `aimio_markdown::typeset`。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use aimio_i18n::t;

use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaHandle, MediaProvider,
    TextEngine,
};
use aimio_markdown::scene::{Color as CoreColor, FontMetrics, FontSpec};
use aimio_markdown::typeset::{LaidDoc, RenderStyle, UiState};

use crate::preview::document_theme::{ReadingStyle, to_cpui};
use crate::preview::math::MathCache;
use crate::preview::md_image::ImageContent;
use crate::preview::md_image::decode::{self, ScaleTo};
use crate::preview::mermaid::{self, MermaidCache};

pub(crate) type LayoutImageCache = HashMap<(u64, u32), Option<Rc<ImageContent>>>;
pub(crate) type LayoutRemoteCache = HashMap<String, Rc<ImageContent>>;

/// 本地图片缓存的 url 键哈希（审计 27·19）：data URL 可达数 MB base64，整串
/// 作键会与位图并存常驻内存；哈希后键宽固定，64 位碰撞概率可忽略。
fn local_image_key(url: &str, max_px: u32) -> (u64, u32) {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    (hasher.finish(), max_px)
}

/// 核心 `Color` → cpui `Color`。
pub(crate) fn to_core_color(color: cpui::Color) -> CoreColor {
    CoreColor {
        r: color.r,
        g: color.g,
        b: color.b,
        a: color.a,
    }
}

/// 核心 `FontSpec` → cpui `Font`（ui/mono + 字重/斜体/等宽数字）。
pub(crate) fn cpui_font(font: &FontSpec) -> cpui::Font {
    let base = if font.monospace {
        cpui::Font::mono(font.size)
    } else {
        cpui::Font::ui(font.size)
    };
    let mut out = base.weight(cpui::FontWeight(font.weight));
    if font.italic {
        out = out.italic();
    }
    if font.tabular_nums {
        out = out.tabular_nums();
    }
    out
}

/// app `ReadingStyle` → 核心 `RenderStyle`（调色板取核心真源，界面前景色由 app 主题映射）。
pub(crate) fn render_style(style: &ReadingStyle) -> RenderStyle {
    let is_dark = style.colors.is_dark;
    RenderStyle {
        colors: aimio_markdown::render::colors::colors(is_dark),
        typo: style.typo,
        strike: style.strike,
        still: style.still,
        ui_foreground: to_core_color(crate::ui::tokens::app_theme(is_dark, false).foreground),
    }
}

/// cpui `FontSystem` 的 `TextEngine` 适配器。
pub(crate) struct CpuiText<'a>(pub(crate) &'a cpui::FontSystem);

impl TextEngine for CpuiText<'_> {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        self.0.measure(cpui_font(font), text)
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        let metrics = self.0.metrics(cpui_font(font));
        FontMetrics {
            ascent: metrics.ascent,
            descent: metrics.descent,
            line_gap: 0.0,
            x_height: metrics.x_height,
            cap_height: metrics.cap_height,
            cell: metrics.cell,
        }
    }
}

pub(crate) struct Host<'a> {
    pub(crate) fonts: &'a cpui::FontSystem,
    pub(crate) style: &'a ReadingStyle,
    pub(crate) math: &'a RefCell<MathCache>,
    pub(crate) mermaid: &'a RefCell<MermaidCache>,
    pub(crate) images: &'a RefCell<LayoutImageCache>,
    pub(crate) previous: &'a RefCell<LayoutImageCache>,
    pub(crate) remote: &'a RefCell<LayoutRemoteCache>,
}

fn image_asset(content: Rc<ImageContent>) -> ImageAsset {
    let (width, height) = content.size();
    ImageAsset {
        handle: MediaHandle::new(content),
        width,
        height,
    }
}

impl MediaProvider for Host<'_> {
    fn load_image(&self, request: &ImageRequest<'_>) -> Option<ImageAsset> {
        use aimio_markdown::typeset::image::resolve_image;
        let url = request.url.trim();
        if url.is_empty() {
            return None;
        }
        if url.starts_with("http://") || url.starts_with("https://") {
            let cached = self.remote.borrow().get(url).cloned();
            return cached.map(image_asset);
        }
        let key = local_image_key(url, request.max_px);
        let cached = self.images.borrow().get(&key).cloned();
        if let Some(cached) = cached {
            return cached.map(image_asset);
        }
        // 上一代复用（审计 27·8）：位图宽度已满足新上限，或解码未受旧上限
        // 约束（位图宽小于旧上限 = 已是原图全宽）时，重解码不会更清晰——
        // 直接把上一代解码搬进当前代；否则按新上限重新解码（按需换代）。
        let carried = self
            .previous
            .borrow()
            .iter()
            .find(|((previous_url, old_px), content)| {
                *previous_url == key.0
                    && content.as_ref().is_some_and(|content| {
                        let (content_w, _) = content.size();
                        content_w >= request.max_px as f32 || content_w < *old_px as f32
                    })
            })
            .map(|(_, content)| content.clone());
        if let Some(carried) = carried {
            self.images.borrow_mut().insert(key, carried.clone());
            return carried.map(image_asset);
        }
        let result: Option<Rc<ImageContent>> = if url.starts_with("data:") {
            decode::decode_data_url_scaled(url, Some(ScaleTo::Width(request.max_px)))
                .ok()
                .map(Rc::new)
        } else {
            request
                .base_path
                .and_then(|base| resolve_image(base, url))
                .and_then(|path| {
                    let svg = path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
                    let limit = if svg {
                        None
                    } else {
                        Some(ScaleTo::Width(request.max_px))
                    };
                    decode::load_file_scaled_raw(&path, limit)
                        .ok()
                        .map(|image| Rc::new(image.into_content()))
                })
        };
        let out = result.as_ref().map(|content| image_asset(content.clone()));
        self.images.borrow_mut().insert(key, result);
        out
    }

    fn image_error(&self, request: &ImageRequest<'_>) -> Option<String> {
        use aimio_markdown::typeset::image::resolve_image;
        let url = request.url.trim();
        if url.starts_with("http://") || url.starts_with("https://") {
            return None;
        }
        if url.starts_with("data:") {
            return decode::decode_data_url_scaled(url, Some(ScaleTo::Width(request.max_px)))
                .err()
                .map(|error| error.message());
        }
        let path = request
            .base_path
            .and_then(|base| resolve_image(base, url))?;
        let svg = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
        let limit = if svg {
            None
        } else {
            Some(ScaleTo::Width(request.max_px))
        };
        decode::load_file_scaled_raw(&path, limit)
            .err()
            .map(|error| error.message())
    }

    fn layout_math(
        &self,
        source: &str,
        display: bool,
        size: f32,
        color: CoreColor,
    ) -> Option<MathAsset> {
        let math =
            self.math
                .borrow_mut()
                .layout(source, display, size, to_cpui(color), self.fonts)?;
        let math = Rc::clone(&math);
        Some(MathAsset {
            handle: MediaHandle::new(math.clone()),
            width: math.w,
            ascent: math.asc,
            descent: math.desc,
        })
    }

    fn layout_mermaid(
        &self,
        source: &str,
        width: f32,
        background: CoreColor,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        let result = self.mermaid.borrow_mut().layout(
            source,
            self.style,
            width,
            to_cpui(background),
            self.fonts,
        );
        match result {
            Ok(layout) => {
                let (w, h) = layout.canvas_size();
                Ok(DiagramAsset {
                    handle: MediaHandle::new(layout),
                    width: w,
                    height: h,
                })
            }
            Err(error) => Err(mermaid::error_message(&error)),
        }
    }
}

pub(crate) struct Strings;

impl Localizer for Strings {
    fn text(&self, key: &str) -> String {
        match key {
            "preview-code-scroll" => t!("preview-code-scroll").to_string(),
            "preview-code-wrap" => t!("preview-code-wrap").to_string(),
            "preview-code-copy" => t!("preview-code-copy").to_string(),
            "preview-code-copied" => t!("preview-code-copied").to_string(),
            "richtext-code-language-action" => t!("richtext-code-language-action").to_string(),
            "preview-table-copy" => t!("preview-table-copy").to_string(),
            "preview-table-copied" => t!("preview-table-copied").to_string(),
            "richtext-frontmatter-expand" => t!("richtext-frontmatter-expand").to_string(),
            "richtext-callout-edit" => t!("richtext-callout-edit").to_string(),
            "richtext-frontmatter-fold" => t!("richtext-frontmatter-fold").to_string(),
            "richtext-image-remote" => t!("richtext-image-remote").to_string(),
            "richtext-image-failed" => t!("richtext-image-failed").to_string(),
            "preview-image-loading" => t!("preview-image-loading").to_string(),
            "preview-callout-note" => t!("preview-callout-note").to_string(),
            "preview-callout-tip" => t!("preview-callout-tip").to_string(),
            "preview-callout-important" => t!("preview-callout-important").to_string(),
            "preview-callout-warning" => t!("preview-callout-warning").to_string(),
            "preview-callout-caution" => t!("preview-callout-caution").to_string(),
            _ => key.to_owned(),
        }
    }

    fn text_with(&self, key: &str, arg: &str) -> String {
        match key {
            "preview-task-toggle" => t!("preview-task-toggle", text = arg).to_string(),
            _ => format!("{} {}", self.text(key), arg),
        }
    }
}

/// 场景生成门面：核心 `Scene` 生成 + app 本地化端口（`Strings`）。
pub(crate) fn build_scene(
    laid: &LaidDoc,
    viewport: (f32, f32),
    ui_state: &UiState,
) -> aimio_markdown::scene::Scene {
    aimio_markdown::scene::build(laid, viewport, ui_state, &Strings)
}
