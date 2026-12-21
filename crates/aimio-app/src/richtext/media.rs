//! 编辑页媒体适配：`MediaProvider`（公式/Mermaid 布局缓存）、独占图片异步解码状态、
//! 以及消费核心 `Scene` 的位图/矢量图元素叠加（`custom_area` + `App::paint` 直通像素）。

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use aimio_markdown::edit::ImageVisual;
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, MathAsset, MediaHandle, MediaProvider,
};
use aimio_markdown::scene::{Color as CoreColor, DrawOp, Scene as CoreScene};
use cpui::{Bitmap, FontSystem, Ui, Waker};

use crate::preview::document_theme::{ReadingStyle, to_cpui};
use crate::preview::md_image::decode::{DecodedImage, ScaleTo};
use crate::preview::md_image::{CacheLookup, ImageCache, ImageContent, decode};

use super::RichEditorState;
use super::preview::PreviewCaches;

/// 位图叠加层 `custom_area` tag 前缀（低 16 位 = `image_paints` 下标）。
pub(crate) const IMAGE_PAINT_TAG_PREFIX: u32 = 0x494D_0000;

/// 编辑页媒体端口适配：几何排版只发起公式/Mermaid 布局请求，结果由 app 缓存持有。
pub(crate) struct EditMedia<'a> {
    pub(crate) fonts: &'a FontSystem,
    pub(crate) style: &'a ReadingStyle,
    pub(crate) preview: &'a RefCell<PreviewCaches>,
}

impl MediaProvider for EditMedia<'_> {
    fn load_image(&self, _request: &ImageRequest<'_>) -> Option<ImageAsset> {
        None
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        None
    }

    fn layout_math(
        &self,
        source: &str,
        display: bool,
        size: f32,
        color: CoreColor,
    ) -> Option<MathAsset> {
        let math = self.preview.borrow_mut().math.layout(
            source,
            display,
            size,
            to_cpui(color),
            self.fonts,
        )?;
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
        let result = self.preview.borrow_mut().mermaid.layout(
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
            Err(error) => Err(crate::preview::mermaid::error_message(&error)),
        }
    }
}

/// 整篇编辑布局（端口适配 + 缓存/重排由核心 `EditLayout::ensure` 负责）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn ensure_layout(
    state: &mut RichEditorState,
    fonts: &FontSystem,
    style: &ReadingStyle,
    column: f32,
    base: &Path,
    scale_factor: f32,
    viewport: (f32, f32),
    now_ms: u64,
) {
    let render_style = crate::md_base::render_style(style);
    let source_bytes = state
        .editor
        .as_ref()
        .map_or(0, |editor| editor.doc.source.len());
    let caret_block = state
        .editor
        .as_ref()
        .map(|editor| editor.selection.caret.block);
    let copied_code = state.copied_code;
    let mut hscroll = std::mem::take(&mut state.table_hscroll);
    {
        let media = EditMedia {
            fonts,
            style,
            preview: &state.preview,
        };
        let engine = crate::md_base::CpuiText(fonts);
        let env = aimio_markdown::edit::EditEnv {
            style: &render_style,
            engine: &engine,
            media: &media,
            localizer: crate::md_base::localizer(),
            col_x: state.col_x,
            width: column,
            scale_factor,
            base_path: Some(base),
            mark_visibility: if state.show_markup {
                aimio_markdown::edit::MarkVisibility::Shown
            } else {
                aimio_markdown::edit::MarkVisibility::Hidden
            },
        };
        state.layout.ensure(
            &env,
            source_bytes,
            viewport,
            caret_block,
            copied_code,
            now_ms,
            &mut hscroll,
        );
    }
    state.table_hscroll = hscroll;
}

fn ready_visual(content: ImageContent) -> ImageVisual {
    let (width, height) = content.size();
    let svg = matches!(content, ImageContent::Svg(_));
    ImageVisual::Ready {
        asset: ImageAsset {
            handle: MediaHandle::new(Rc::new(content)),
            width,
            height,
        },
        svg,
    }
}

/// 为视口附近（含上下各一屏 overscan）的独占图片块刷新解码/加载状态；离屏清状态，
/// 避免长文档一次解码全篇图片（复用 `App.image_cache` 缓存命中）。返回视觉状态是否变化
/// （变化时调用方需重跑布局以纳入图片真实尺寸）。
pub(crate) fn prepare_images(
    state: &mut RichEditorState,
    cache: &mut ImageCache,
    base: &Path,
    max_px: u32,
    waker: Waker,
    view_top: f32,
    view_h: f32,
) -> bool {
    cache.clear_for(base);
    let old_stamps: Vec<(u64, u64)> = state
        .layout
        .blocks
        .iter()
        .filter(|block| block.image.is_some())
        .map(|block| {
            (
                block.key,
                state
                    .layout
                    .images
                    .get(&block.key)
                    .map_or(0, ImageVisual::stamp),
            )
        })
        .collect();
    let overscan = view_h.max(300.0);
    let visible_top = view_top - overscan;
    let visible_bottom = view_top + view_h + overscan;
    let items: Vec<(u64, String)> = state
        .layout
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let meta = block.image.as_ref()?;
            let origin_y = *state.layout.ys.get(index)?;
            let height = state
                .layout
                .cache
                .get(&block.key)
                .map_or(0.0, |cached| cached.layout.height);
            let near = origin_y + height >= visible_top && origin_y <= visible_bottom;
            near.then(|| (block.key, meta.url.clone()))
        })
        .collect();
    if items.is_empty() {
        state.layout.images.clear();
    } else {
        let mut next = std::collections::HashMap::with_capacity(items.len());
        for (key, url) in items {
            let visual = load_visual(cache, base, &url, max_px, &waker);
            next.insert(key, visual);
        }
        state.layout.images = next;
    }
    old_stamps.into_iter().any(|(key, old)| {
        let new = state.layout.images.get(&key).map_or(0, ImageVisual::stamp);
        new != old
    })
}

fn load_visual(
    cache: &mut ImageCache,
    base: &Path,
    url: &str,
    max_px: u32,
    waker: &Waker,
) -> ImageVisual {
    let url = url.trim();
    if url.is_empty() {
        return ImageVisual::Error;
    }
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("//") {
        return ImageVisual::Remote;
    }
    if url.starts_with("data:") {
        return match cache.sync_load(url, max_px, || {
            decode::decode_data_url_scaled(url, Some(ScaleTo::Width(max_px)))
        }) {
            Ok(content) => ready_visual(content),
            Err(_) => ImageVisual::Error,
        };
    }
    let Some(path) = aimio_markdown::typeset::image::resolve_image(base, url) else {
        return ImageVisual::Error;
    };
    let key = path.display().to_string();
    let svg_file = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    if svg_file {
        return match cache.sync_load(&key, max_px, || {
            decode::load_file_scaled_raw(&path, None).map(DecodedImage::into_content)
        }) {
            Ok(content) => ready_visual(content),
            Err(_) => ImageVisual::Error,
        };
    }
    let load_path = path.clone();
    match cache.spawn_load(&key, max_px, waker.clone(), move || {
        decode::load_file_scaled_raw(&load_path, Some(ScaleTo::Width(max_px)))
    }) {
        CacheLookup::Ready(Ok(content)) => ready_visual(content),
        CacheLookup::Ready(Err(_)) => ImageVisual::Error,
        CacheLookup::Pending | CacheLookup::Miss => ImageVisual::Pending,
    }
}

/// 测试/适配辅助：视觉状态的可绘制位图（GIF 取首帧；矢量/占位为 `None`）。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn visual_bitmap(visual: &ImageVisual) -> Option<Bitmap> {
    let ImageVisual::Ready { asset, .. } = visual else {
        return None;
    };
    let content = asset.handle.downcast::<ImageContent>()?;
    match &*content {
        ImageContent::Bitmap(raster) => Some(raster.bitmap().clone()),
        ImageContent::Gif(animation) => animation.frames.first().map(|frame| frame.bitmap.clone()),
        ImageContent::Svg(_) => None,
    }
}

/// 在滚动内容层叠加核心场景中的图片元素（canvas 之后声明；指针穿透，命中仍由 canvas 处理）。
pub(crate) fn overlay(ui: &mut Ui<'_>, state: &mut RichEditorState, scene: &CoreScene) {
    state.image_paints.clear();
    let mut images = Vec::new();
    collect_images(&scene.ops, &mut images);
    if images.is_empty() {
        return;
    }
    let view_h = state.view_h.max(ui.window_size().1).max(1.0);
    let visible_top = state.view_offset - view_h;
    let visible_bottom = state.view_offset + view_h * 2.0;
    for img in images {
        let rect = img.rect;
        if rect.y + rect.height < visible_top || rect.y > visible_bottom {
            continue;
        }
        let Some(handle) = scene.asset(img.asset) else {
            continue;
        };
        let Some(content) = handle.downcast::<ImageContent>() else {
            continue;
        };
        if let ImageContent::Svg(doc) = &*content {
            let doc = doc.clone();
            let scale = rect.width / doc.width.max(1.0);
            let system = ui.font_system().clone();
            ui.column()
                .absolute()
                .left(rect.x)
                .top(rect.y)
                .w(rect.width.max(1.0))
                .h(rect.height.max(1.0))
                .overflow_hidden()
                .rounded(img.radius)
                .children(|ui| {
                    let _ = ui
                        .canvas(rect.width.max(1.0), rect.height.max(1.0))
                        .aria_label("image")
                        .paint(move |p| {
                            crate::preview::md_image::svg::paint(
                                p,
                                &doc,
                                (0.0, 0.0),
                                scale,
                                &system,
                            );
                        });
                });
            continue;
        }
        let bitmap = match &*content {
            ImageContent::Bitmap(raster) => Some(raster.bitmap().clone()),
            ImageContent::Gif(animation) => {
                animation.frames.first().map(|frame| frame.bitmap.clone())
            }
            ImageContent::Svg(_) => None,
        };
        let Some(bitmap) = bitmap else {
            continue;
        };
        let slot = state.image_paints.len();
        state.image_paints.push(Some(bitmap));
        let w = rect.width.max(1.0);
        let h = rect.height.max(1.0);
        ui.column()
            .absolute()
            .left(rect.x)
            .top(rect.y)
            .w(w)
            .h(h)
            .overflow_hidden()
            .rounded(img.radius)
            .children(|ui| {
                ui.custom_area(IMAGE_PAINT_TAG_PREFIX | slot as u32, w, h)
                    .pointer_events_none();
            });
    }
}

fn collect_images<'a>(ops: &'a [DrawOp], out: &mut Vec<&'a aimio_markdown::scene::ImageOp>) {
    for op in ops {
        match op {
            DrawOp::Image(image) => out.push(image),
            DrawOp::Clip { ops, .. } => collect_images(ops, out),
            _ => {}
        }
    }
}
