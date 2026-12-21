//! app 侧 `LayoutCache`：核心块缓存与窗口化状态管理（端口适配在 `adapters.rs`）。
//! 排版几何全部来自 `aimio_markdown::typeset`。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use aimio_markdown::typeset::{
    DisplayOptions, LaidDoc, LayoutCache as CoreLayoutCache, LayoutEnv, UiState,
};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::math::MathCache;
use crate::preview::md_image::ImageContent;
use crate::preview::mermaid::MermaidCache;

use super::adapters::{CpuiText, Host, LayoutImageCache, LayoutRemoteCache, Strings, render_style};

/// 基座排版缓存与统计（跨帧保留；覆盖层不持有第二份高度表）。
pub(crate) struct LayoutCache {
    core: CoreLayoutCache,
    math: RefCell<MathCache>,
    mermaid: RefCell<MermaidCache>,
    images: RefCell<LayoutImageCache>,
    /// 上一代本地图片解码（宽度/缩放 reset 时移入）：拖拽窗口期间两级查找复用，
    /// 避免逐帧磁盘重读重解码；最多两代，内存仍有界（审计 27·8）。
    previous_images: RefCell<LayoutImageCache>,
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
            previous_images: RefCell::new(HashMap::new()),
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
            // 路径基准变了：两代解码都指向旧文档目录，全部作废。
            self.images.borrow_mut().clear();
            self.previous_images.borrow_mut().clear();
            self.core.clear();
        }
    }

    /// 本轮排版遇到的远程图片需求（url, 解码像素宽）。
    pub(crate) fn remote_wanted(&self) -> Vec<(String, u32)> {
        self.remote_wanted.borrow().clone()
    }

    /// 浮层预览用行内公式布局（与基座共用同一 `MathCache`；`None` 表示渲染失败）。
    pub(crate) fn layout_math(
        &self,
        source: &str,
        display: bool,
        size: f32,
        color: cpui::Color,
        fonts: &cpui::FontSystem,
    ) -> Option<Rc<crate::preview::math::MathBox>> {
        self.math
            .borrow_mut()
            .layout(source, display, size, color, fonts)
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
    ///
    /// 本地图片解码保留最近一代（审计 27·8）：解码（磁盘读 + 解码）是最贵的
    /// 一步，不必随宽度作废——当前代移入 `previous_images` 供两级查找复用；
    /// 位图清晰度不再提升（见 `load_image`）时才换代重解码，最多两代。
    fn reset_layout_caches(&mut self) {
        self.core.clear();
        *self.math.borrow_mut() = MathCache::default();
        *self.mermaid.borrow_mut() = MermaidCache::default();
        let current = std::mem::take(&mut *self.images.borrow_mut());
        *self.previous_images.borrow_mut() = current;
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
    #[cfg(test)]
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
    #[cfg(test)]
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
            previous_images,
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
            previous: previous_images,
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

    /// 审计 27·8：宽度 reset 把本地图片解码移入上一代并按需复用——宽度变小时
    /// 上一代位图清晰度已满足新上限，同一 `Rc` 直接跨代搬移，不再磁盘重读重解码。
    #[test]
    fn width_reset_keeps_previous_generation_of_local_image_decodes() {
        let doc = import("![](assets/brand/aimio-md.png)\n").unwrap();
        let fonts = cpui::FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts");
        let style = ReadingStyle::new(false, 16, 1.625);
        let options = DisplayOptions::default();
        let mut cache = LayoutCache::default();
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf();
        cache.set_base_path(Some(base));
        let first = cache.layout(&doc, &style, &fonts, 400.0, options);
        assert!(
            first.blocks[0]
                .items
                .iter()
                .any(|item| matches!(item, crate::md_base::types::Item::Image { .. })),
            "local image decodes on first layout"
        );
        assert!(
            !cache.images.borrow().is_empty(),
            "current generation has the decode"
        );

        let image_content = |laid: &LaidDoc| -> std::rc::Rc<ImageContent> {
            laid.blocks[0]
                .items
                .iter()
                .find_map(|item| match item {
                    crate::md_base::types::Item::Image { content, .. } => {
                        content.downcast::<ImageContent>()
                    }
                    _ => None,
                })
                .expect("image item")
        };
        let first_content = image_content(&first);

        // 宽度变化触发 reset：解码移入上一代；本帧从上一代搬回，不重新解码
        let second = cache.layout(&doc, &style, &fonts, 380.0, options);
        assert_eq!(
            cache.width_clears, 1,
            "width change still resets layout caches"
        );
        assert!(
            !cache.previous_images.borrow().is_empty(),
            "decode survives the reset as the previous generation"
        );
        assert!(
            !cache.images.borrow().is_empty(),
            "carried decode fills the current generation"
        );
        let second_content = image_content(&second);
        assert!(
            std::rc::Rc::ptr_eq(&first_content, &second_content),
            "width change must not re-decode local images (audit 27·8)"
        );

        // base_path 变化：两代全部作废（url 解析目标变了，旧解码不可复用）
        cache.set_base_path(None);
        assert!(cache.images.borrow().is_empty());
        assert!(cache.previous_images.borrow().is_empty());
    }
}
