//! app 侧 `LayoutCache`：转发核心块/媒体缓存（公式/图表/图片/远程会话状态机）与窗口化状态。
//! 排版几何与缓存策略全部来自 `aimio_markdown::typeset`/`media`；本模块只剩胶水。

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use aimio_markdown::media::image::ImageContent;
use aimio_markdown::media::math::MathBox;
use aimio_markdown::typeset::{
    DisplayOptions, LaidDoc, LayoutCache as CoreLayoutCache, LayoutEnv, MarkerTransient,
    SourceDisplay, UiState,
};

use crate::preview::document_theme::ReadingStyle;

use super::adapters::{CpuiCodec, CpuiText, Strings, render_style, to_core_color};

/// 排版登记的本地/data 图片后台解码需求（url、目标像素宽、相对路径基准）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LocalImageWant {
    pub(crate) url: String,
    pub(crate) max_px: u32,
    pub(crate) base_path: Option<PathBuf>,
}

/// 基座排版缓存与统计（跨帧保留；覆盖层不持有第二份高度表）。
pub(crate) struct LayoutCache {
    core: CoreLayoutCache,
    remote_wanted: RefCell<Vec<(String, u32)>>,
    local_wanted: RefCell<Vec<LocalImageWant>>,
    base_path: Option<PathBuf>,
    scale_factor: f32,
    /// 上次排版宽度:宽度变化时旧宽度的块/媒体缓存不再命中,清掉避免随窗口缩放累积（Q-169）。
    last_width: Option<f32>,
    /// 上次排版所用字体系统版本；换字体（Q-225-B）后旧量测/排版缓存全部作废。
    font_revision: Option<u64>,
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
            remote_wanted: RefCell::new(Vec::new()),
            local_wanted: RefCell::new(Vec::new()),
            base_path: None,
            scale_factor: 1.0,
            last_width: None,
            font_revision: None,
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
            // 路径基准变了：本地图片两代解码全部作废（核心 `set_base_path_changed`）。
            self.core.set_base_path_changed();
        }
    }

    /// 本轮排版遇到的远程图片需求（url, 解码像素宽）。
    pub(crate) fn remote_wanted(&self) -> Vec<(String, u32)> {
        self.remote_wanted.borrow().clone()
    }

    /// 本轮排版遇到的本地/data 图片需求（延迟解码，由后台线程完成）。
    pub(crate) fn local_wanted(&self) -> Vec<LocalImageWant> {
        self.local_wanted.borrow().clone()
    }

    /// 本地/data 请求是否已有定论（缓存命中/失败/悬空），后台任务不重复发起。
    pub(crate) fn local_settled(&self, url: &str, max_px: u32) -> bool {
        self.core.images().borrow().local_settled(url, max_px)
    }

    /// 开启延迟本地/data 解码（阅读/编辑页由后台解码后回填；缩略图保持同步）。
    pub(crate) fn set_deferred_local_images(&mut self, defer: bool) {
        self.core.set_deferred_local_images(defer);
    }

    /// 注入后台解码好的本地/data 图片；返回是否需重绘/重排。
    pub(crate) fn apply_local_outcome(
        &mut self,
        url: &str,
        max_px: u32,
        outcome: aimio_markdown::media::image::LocalDecodeOutcome,
    ) -> bool {
        self.core.apply_local_outcome(url, max_px, outcome)
    }

    /// 浮层预览用行内公式布局（与基座共用同一核心公式缓存；`None` 表示渲染失败）。
    pub(crate) fn layout_math(
        &self,
        source: &str,
        display: bool,
        size: f32,
        color: cpui::Color,
        fonts: &cpui::FontSystem,
    ) -> Option<Rc<MathBox>> {
        self.core.layout_math(
            source,
            display,
            size,
            to_core_color(color),
            &CpuiText(fonts),
        )
    }

    /// 注入远程图片内容（覆盖式）；首次出现或升级时清块缓存以便下帧按真实尺寸重排。
    pub(crate) fn set_remote_image(&mut self, url: String, content: Rc<ImageContent>) -> bool {
        self.core.set_remote_image(url, content)
    }

    /// 清空注入的远程图片（切文档/清文档时调用；审计 33·2——注入条目无预算，
    /// 跨文档存活会让会话内存随浏览无界增长）。
    pub(crate) fn clear_remote_images(&mut self) {
        self.core.clear_remote_images();
    }

    /// 切文档/清文档：释放上一份文档的全部块/图片/公式/图表缓存与宽度记录（内存回收）。
    pub(crate) fn clear_all(&mut self) {
        self.core.clear_all();
        self.remote_wanted.borrow_mut().clear();
        self.local_wanted.borrow_mut().clear();
        self.last_width = None;
    }

    /// 离开文档正文页：释放不在屏的实排块/图片/公式/图表缓存（保留宽度身份，
    /// 返回文档时由窗口化骨架按当前视口懒回填；Q-211 内存回收）。
    pub(crate) fn release_offscreen(&mut self) {
        self.core.clear_all();
        self.remote_wanted.borrow_mut().clear();
        self.local_wanted.borrow_mut().clear();
    }

    /// 设置显示缩放因子（图片解码上限按物理像素换算；默认 1.0）。
    pub(crate) fn set_scale_factor(&mut self, scale: f32) {
        let scale = scale.max(0.1);
        if (self.scale_factor - scale).abs() > f32::EPSILON {
            self.scale_factor = scale;
            self.reset_layout_caches();
        }
    }

    /// 丢弃与当前宽度/缩放绑定的缓存（核心块/公式/图表清空、本地图片移入上一代，远程保留）。
    fn reset_layout_caches(&mut self) {
        self.core.reset_for_width();
        #[cfg(test)]
        {
            self.width_clears += 1;
        }
    }

    /// 整篇排版（所有块实排，未变块命中缓存）。
    #[cfg(test)]
    pub(crate) fn layout(
        &mut self,
        doc: &aimio_markdown::document::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
    ) -> LaidDoc {
        let ui = UiState::default();
        self.run(
            doc,
            style,
            fonts,
            width,
            options,
            SourceDisplay::empty(),
            MarkerTransient::empty(),
            None,
            &ui,
        )
    }

    /// 带覆盖层交互状态（悬停/复制/折行/frontmatter 展开）的整篇排版。
    #[cfg(test)]
    pub(crate) fn layout_with_ui(
        &mut self,
        doc: &aimio_markdown::document::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        ui: &UiState,
    ) -> LaidDoc {
        self.run(
            doc,
            style,
            fonts,
            width,
            options,
            SourceDisplay::empty(),
            MarkerTransient::empty(),
            None,
            ui,
        )
    }

    /// 窗口化排版：视口（含上下余量）外的未命中块用估算高度占位，进入视口再实排。
    #[cfg(test)]
    pub(crate) fn layout_windowed(
        &mut self,
        doc: &aimio_markdown::document::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        viewport: (f32, f32),
    ) -> LaidDoc {
        let ui = UiState::default();
        self.run(
            doc,
            style,
            fonts,
            width,
            options,
            SourceDisplay::empty(),
            MarkerTransient::empty(),
            Some(viewport),
            &ui,
        )
    }

    /// 带交互状态的窗口化排版（阅读页主入口）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn layout_windowed_with_ui(
        &mut self,
        doc: &aimio_markdown::document::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        display: &SourceDisplay,
        transient: &MarkerTransient,
        viewport: (f32, f32),
        ui: &UiState,
    ) -> LaidDoc {
        self.run(
            doc,
            style,
            fonts,
            width,
            options,
            display,
            transient,
            Some(viewport),
            ui,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn run(
        &mut self,
        doc: &aimio_markdown::document::RichDoc,
        style: &ReadingStyle,
        fonts: &cpui::FontSystem,
        width: f32,
        options: DisplayOptions,
        display: &SourceDisplay,
        transient: &MarkerTransient,
        viewport: Option<(f32, f32)>,
        ui: &UiState,
    ) -> LaidDoc {
        let width = width.max(1.0);
        if self.last_width.is_some_and(|last| last != width) {
            self.reset_layout_caches();
        }
        self.last_width = Some(width);
        let font_revision = fonts.revision();
        if self
            .font_revision
            .is_some_and(|previous| previous != font_revision)
        {
            self.reset_layout_caches();
        }
        self.font_revision = Some(font_revision);
        self.remote_wanted.borrow_mut().clear();
        let render_style = render_style(style);
        let text = CpuiText(fonts);
        let codec = CpuiCodec;
        let env = LayoutEnv {
            style: &render_style,
            text: &text,
            codec: &codec,
            localizer: &Strings,
            width,
            options,
            display,
            transient,
            base_path: self.base_path.as_deref(),
            scale_factor: self.scale_factor,
        };
        let laid = self.core.layout(doc, &env, viewport, ui);
        let mut wanted: Vec<(String, u32)> = Vec::new();
        let mut local: Vec<LocalImageWant> = Vec::new();
        for (index, block) in laid.blocks.iter().enumerate() {
            // 图片需求只登记当前视口内块（Q-211）：先出首屏文字，回填首屏图片；
            // 视口外块（含滚动余量里已预算排版的块）不提前下载/解码，滚动接近再按需登记。
            if let Some((v0, v1)) = viewport {
                let top = laid.tops.get(index).copied().unwrap_or(0.0);
                let bottom = top + block.height;
                if bottom < v0 || top > v1 {
                    continue;
                }
            }
            for request in &block.media_requests {
                let px = request
                    .target_px_width
                    .unwrap_or(0.0)
                    .ceil()
                    .clamp(1.0, f32::from(u16::MAX)) as u32;
                match request.origin {
                    aimio_markdown::semantic::ImageOrigin::Remote => {
                        if let Some((_, existing)) =
                            wanted.iter_mut().find(|(url, _)| url == &request.source)
                        {
                            *existing = (*existing).max(px);
                        } else {
                            wanted.push((request.source.clone(), px));
                        }
                    }
                    aimio_markdown::semantic::ImageOrigin::Unresolved => {}
                    _ => {
                        if self
                            .core
                            .images()
                            .borrow()
                            .local_settled(&request.source, px)
                        {
                            continue;
                        }
                        if !local
                            .iter()
                            .any(|want| want.url == request.source && want.max_px == px)
                        {
                            local.push(LocalImageWant {
                                url: request.source.clone(),
                                max_px: px,
                                base_path: self.base_path.clone(),
                            });
                        }
                    }
                }
            }
        }
        *self.remote_wanted.borrow_mut() = wanted;
        *self.local_wanted.borrow_mut() = local;
        self.last_hits = self.core.last_hits;
        self.last_misses = self.core.last_misses;
        self.last_estimated = self.core.last_estimated;
        laid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::document::import;

    #[test]
    fn font_revision_change_drops_layout_caches() {
        let doc = import("# Title\n\nAlpha **bold** paragraph\n").unwrap();
        let mut renderer = cpui_render::Renderer::offscreen(
            400.0,
            300.0,
            1.0,
            cpui_render::Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
        )
        .expect("renderer");
        let fonts = renderer.font_system().clone();
        let style = ReadingStyle::new(false, 15, 1.4);
        let options = DisplayOptions::default();
        let mut cache = LayoutCache::default();
        let _ = cache.layout(&doc, &style, &fonts, 400.0, options);
        let _ = cache.layout(&doc, &style, &fonts, 400.0, options);
        assert_eq!(cache.last_misses, 0, "same fonts reuse cached blocks");

        let mut set = crate::preview::fonts::document_fonts();
        set.weights = cpui::FontWeights::uniform(cpui::FontWeight(700));
        let before = fonts.revision();
        renderer.set_fonts(&set).expect("set fonts");
        assert_ne!(fonts.revision(), before);
        let _ = cache.layout(&doc, &style, &fonts, 400.0, options);
        assert!(
            cache.last_misses > 0,
            "changed font revision invalidates cached blocks"
        );
        let _ = cache.layout(&doc, &style, &fonts, 400.0, options);
        assert_eq!(cache.last_misses, 0);
    }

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
    /// 上一代位图清晰度已满足新上限，同一像素共享直接跨代搬移，不再磁盘重读重解码。
    #[test]
    fn width_reset_keeps_previous_generation_of_local_image_decodes() {
        let doc = import("![](assets/brand/aimio.png)\n").unwrap();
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
            cache.core.images().borrow().local_len() > 0,
            "current generation has the decode"
        );

        let image_content = |laid: &LaidDoc| -> ImageContent {
            laid.blocks[0]
                .items
                .iter()
                .find_map(|item| match item {
                    crate::md_base::types::Item::Image { content, .. } => Some(content.clone()),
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
            cache.core.images().borrow().previous_len() > 0,
            "decode survives the reset as the previous generation"
        );
        assert!(
            cache.core.images().borrow().local_len() > 0,
            "carried decode fills the current generation"
        );
        let second_content = image_content(&second);
        let pixel_ptr = |content: &ImageContent| match content {
            ImageContent::Bitmap(raster) => raster.pixels().as_ptr(),
            _ => panic!("expected bitmap"),
        };
        assert_eq!(
            pixel_ptr(&first_content),
            pixel_ptr(&second_content),
            "width change must not re-decode local images (audit 27·8)"
        );

        // base_path 变化：两代全部作废（url 解析目标变了，旧解码不可复用）
        cache.set_base_path(None);
        assert_eq!(cache.core.images().borrow().local_len(), 0);
        assert_eq!(cache.core.images().borrow().previous_len(), 0);
    }
}
