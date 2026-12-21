//! app 侧 `LayoutCache`：核心块缓存 + 端口适配（cpui 文本测量 / 媒体图像解码与公式图表缓存 /
//! 文案键）。只做适配与缓存状态管理，排版几何全部来自 `aimio_markdown::typeset`。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use aimio_i18n::t;
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaHandle, MediaProvider,
    TextEngine,
};
use aimio_markdown::scene::{Color as CoreColor, FontMetrics, FontSpec};
use aimio_markdown::typeset::{
    DisplayOptions, LaidDoc, LayoutCache as CoreLayoutCache, LayoutEnv, RenderStyle, UiState,
};

use crate::preview::document_theme::{ReadingStyle, to_cpui};
use crate::preview::math::MathCache;
use crate::preview::md_image::ImageContent;
use crate::preview::md_image::decode::{self, ScaleTo};
use crate::preview::mermaid::{self, MermaidCache};

pub(crate) type LayoutImageCache = HashMap<(String, u32), Option<Rc<ImageContent>>>;
pub(crate) type LayoutRemoteCache = HashMap<String, Rc<ImageContent>>;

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

struct Host<'a> {
    fonts: &'a cpui::FontSystem,
    style: &'a ReadingStyle,
    math: &'a RefCell<MathCache>,
    mermaid: &'a RefCell<MermaidCache>,
    images: &'a RefCell<LayoutImageCache>,
    remote: &'a RefCell<LayoutRemoteCache>,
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
        let key = (url.to_owned(), request.max_px);
        let cached = self.images.borrow().get(&key).cloned();
        if let Some(cached) = cached {
            return cached.map(image_asset);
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

/// 共享本地化端口（编辑页/覆盖层取文案键走同一实现）。
pub(crate) fn localizer() -> &'static dyn Localizer {
    static STRINGS: Strings = Strings;
    &STRINGS
}

impl Localizer for Strings {
    fn text(&self, key: &str) -> String {
        match key {
            "preview-code-scroll" => t!("preview-code-scroll").to_string(),
            "preview-code-wrap" => t!("preview-code-wrap").to_string(),
            "preview-code-copy" => t!("preview-code-copy").to_string(),
            "preview-code-copied" => t!("preview-code-copied").to_string(),
            "preview-table-copy" => t!("preview-table-copy").to_string(),
            "preview-table-copied" => t!("preview-table-copied").to_string(),
            "richtext-frontmatter-expand" => t!("richtext-frontmatter-expand").to_string(),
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

/// 基座排版缓存与统计（跨帧保留；覆盖层不持有第二份高度表）。
pub(crate) struct LayoutCache {
    core: CoreLayoutCache,
    math: RefCell<MathCache>,
    mermaid: RefCell<MermaidCache>,
    images: RefCell<LayoutImageCache>,
    remote: RefCell<LayoutRemoteCache>,
    remote_wanted: RefCell<Vec<(String, u32)>>,
    base_path: Option<PathBuf>,
    scale_factor: f32,
    /// 上次排版宽度:宽度变化时旧宽度的块/媒体缓存不再命中,清掉避免随窗口缩放累积（Q-169）。
    last_width: Option<f32>,
    #[cfg(test)]
    pub(crate) width_clears: usize,
    pub(crate) last_hits: usize,
    pub(crate) last_misses: usize,
    pub(crate) last_estimated: usize,
}

impl Default for LayoutCache {
    fn default() -> Self {
        Self {
            core: CoreLayoutCache::default(),
            math: RefCell::new(MathCache::default()),
            mermaid: RefCell::new(MermaidCache::default()),
            images: RefCell::new(HashMap::new()),
            remote: RefCell::new(HashMap::new()),
            remote_wanted: RefCell::new(Vec::new()),
            base_path: None,
            scale_factor: 1.0,
            last_width: None,
            #[cfg(test)]
            width_clears: 0,
            last_hits: 0,
            last_misses: 0,
            last_estimated: 0,
        }
    }
}

impl LayoutCache {
    /// 设置图片相对路径解析的文档目录（阅读/缩略图宿主的文档路径）。
    pub(crate) fn set_base_path(&mut self, base: Option<PathBuf>) {
        if self.base_path != base {
            self.base_path = base;
            self.images.borrow_mut().clear();
            self.core.clear();
        }
    }

    /// 本轮排版遇到的远程图片需求（url, 解码像素宽）。
    pub(crate) fn remote_wanted(&self) -> Vec<(String, u32)> {
        self.remote_wanted.borrow().clone()
    }

    /// 注入远程图片内容；首次出现时清块缓存以便下帧按真实尺寸重排。
    pub(crate) fn set_remote_image(&mut self, url: String, content: Rc<ImageContent>) -> bool {
        if self.remote.borrow().contains_key(&url) {
            return false;
        }
        self.remote.borrow_mut().insert(url, content);
        self.core.clear();
        true
    }

    /// 设置显示缩放因子（图片解码上限按物理像素换算；默认 1.0）。
    pub(crate) fn set_scale_factor(&mut self, scale: f32) {
        let scale = scale.max(0.1);
        if (self.scale_factor - scale).abs() > f32::EPSILON {
            self.scale_factor = scale;
            self.reset_layout_caches();
        }
    }

    /// 丢弃与当前宽度/缩放绑定的缓存（核心块、公式/图表布局、本地图片解码）。
    /// 远端图片按 URL 复用且不随宽度增长，保留。
    fn reset_layout_caches(&mut self) {
        self.core.clear();
        *self.math.borrow_mut() = MathCache::default();
        *self.mermaid.borrow_mut() = MermaidCache::default();
        self.images.borrow_mut().clear();
        #[cfg(test)]
        {
            self.width_clears += 1;
        }
    }

    /// 整篇排版（所有块实排，未变块命中缓存）。
    pub(crate) fn layout(
        &mut self,
        doc: &aimio_richtext::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
    ) -> LaidDoc {
        let ui = UiState::default();
        self.run(doc, style, fonts, width, options, None, &ui)
    }

    /// 带覆盖层交互状态（悬停/复制/折行/frontmatter 展开）的整篇排版。
    pub(crate) fn layout_with_ui(
        &mut self,
        doc: &aimio_richtext::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        ui: &UiState,
    ) -> LaidDoc {
        self.run(doc, style, fonts, width, options, None, ui)
    }

    /// 窗口化排版：视口（含上下余量）外的未命中块用估算高度占位，进入视口再实排。
    pub(crate) fn layout_windowed(
        &mut self,
        doc: &aimio_richtext::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        viewport: (f32, f32),
    ) -> LaidDoc {
        let ui = UiState::default();
        self.run(doc, style, fonts, width, options, Some(viewport), &ui)
    }

    /// 带交互状态的窗口化排版（阅读页主入口）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn layout_windowed_with_ui(
        &mut self,
        doc: &aimio_richtext::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        viewport: (f32, f32),
        ui: &UiState,
    ) -> LaidDoc {
        self.run(doc, style, fonts, width, options, Some(viewport), ui)
    }

    #[allow(clippy::too_many_arguments)]
    fn run(
        &mut self,
        doc: &aimio_richtext::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        viewport: Option<(f32, f32)>,
        ui: &UiState,
    ) -> LaidDoc {
        let width = width.max(1.0);
        if self.last_width.is_some_and(|last| last != width) {
            self.reset_layout_caches();
        }
        self.last_width = Some(width);
        self.remote_wanted.borrow_mut().clear();
        let render_style = render_style(style);
        let text = CpuiText(fonts);
        let Self {
            core,
            math,
            mermaid,
            images,
            remote,
            remote_wanted,
            base_path,
            scale_factor,
            last_width: _,
            #[cfg(test)]
                width_clears: _,
            last_hits,
            last_misses,
            last_estimated,
        } = self;
        let host = Host {
            fonts,
            style,
            math,
            mermaid,
            images,
            remote,
        };
        let env = LayoutEnv {
            style: &render_style,
            text: &text,
            media: &host,
            localizer: &Strings,
            width,
            options,
            base_path: base_path.as_deref(),
            scale_factor: *scale_factor,
        };
        let laid = core.layout(doc, &env, viewport, ui);
        let mut wanted: Vec<(String, u32)> = Vec::new();
        for block in &laid.blocks {
            for request in &block.media_requests {
                if request.origin != aimio_markdown::semantic::ImageOrigin::Remote {
                    continue;
                }
                let px = request
                    .target_px_width
                    .unwrap_or(0.0)
                    .ceil()
                    .clamp(1.0, f32::from(u16::MAX)) as u32;
                if let Some((_, existing)) =
                    wanted.iter_mut().find(|(url, _)| url == &request.source)
                {
                    *existing = (*existing).max(px);
                } else {
                    wanted.push((request.source.clone(), px));
                }
            }
        }
        *remote_wanted.borrow_mut() = wanted;
        *last_hits = core.last_hits;
        *last_misses = core.last_misses;
        *last_estimated = core.last_estimated;
        laid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_richtext::import;

    #[test]
    fn width_change_drops_layout_caches_instead_of_accumulating() {
        let doc = import("# Title\n\nAlpha **bold** paragraph\n").unwrap();
        let fonts = cpui::FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts");
        let style = ReadingStyle::new(false, 16, 1.625);
        let options = DisplayOptions::default();
        let mut cache = LayoutCache::default();
        let _ = cache.layout(&doc, &style, &fonts, 400.0, options);
        assert!(cache.last_misses > 0);
        let _ = cache.layout(&doc, &style, &fonts, 400.0, options);
        assert_eq!(cache.last_misses, 0, "same width reuses cached blocks");
        let _ = cache.layout(&doc, &style, &fonts, 401.0, options);
        assert_eq!(cache.width_clears, 1, "width change drops old-width caches");
        assert!(
            cache.last_misses > 0,
            "new width lays out fresh blocks instead of keeping old entries"
        );
        let _ = cache.layout(&doc, &style, &fonts, 401.0, options);
        assert_eq!(cache.last_misses, 0);
    }
}
