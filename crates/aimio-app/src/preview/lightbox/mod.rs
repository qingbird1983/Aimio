//! 图片 / 图表放大查看器（W5 升级 Q-245）：全窗遮罩、图集翻页、10%~800% 绝对缩放、
//! 旋转翻转、底部工具条、顶部信息胶囊；打开期间为顶层 `overlay` 层（屏蔽正文滚轮/点击）。
//!
//! 几何全部复用核心 `media::image::viewer` 纯函数；内容加载（本地/data/远程）走 `gallery` 后台线程。

mod gallery;
mod render;
mod toolbar;

pub(crate) use gallery::load_for_actions;
pub(crate) use render::render;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Receiver;

use aimio_markdown::document::meta::doc_meta;
use aimio_markdown::document::{BlockId, RichDoc};
use aimio_markdown::media::image::decode::DecodedImage;
use aimio_markdown::media::image::viewer as geo;
use aimio_markdown::media::image::{ImageContent, ImageError, RasterImage};
use aimio_markdown::scene::{DrawOp, HitPayload, Scene, SceneAsset, VectorAsset};
use aimio_markdown::semantic::{ImageGalleryItem, gallery_index, image_gallery};

use crate::app::App;
use crate::md_base::LaidDoc;

const HEADER_MAX_CHARS: usize = 60;

enum ViewerContent {
    Image(ImageContent),
    Diagram(Rc<VectorAsset>),
    /// 图集切换加载中或失败：保留元信息，正文显示占位。
    Empty,
}

struct Item {
    content: ViewerContent,
    /// 无障碍名（alt 回退 URL / image）。
    alt: String,
    raw_alt: String,
    url: String,
    source: Option<PathBuf>,
    filename: Option<String>,
    /// 相对原图 1:1 的绝对显示比例（0 = 尚未初始化 fit）。
    scale: f32,
    fit: f32,
    pan: (f32, f32),
    drag: Option<((f32, f32), (f32, f32))>,
    orientation: geo::Orientation,
    /// 旋转/翻转后的位图缓存（静态位图；GIF/图表不用）。
    oriented: Option<(geo::Orientation, RasterImage)>,
    hi_res: Option<Receiver<Result<DecodedImage, ImageError>>>,
    hi_res_started: bool,
    loading: bool,
    load_error: Option<String>,
}

impl Item {
    fn new_image(content: ImageContent, meta: &ImageGalleryItem) -> Self {
        let raw_alt = meta.alt.clone();
        let alt = if !raw_alt.trim().is_empty() {
            raw_alt.trim().to_owned()
        } else if !meta.url.trim().is_empty() {
            meta.url.trim().to_owned()
        } else {
            "image".to_owned()
        };
        Self {
            content: ViewerContent::Image(content),
            alt,
            raw_alt,
            url: meta.url.clone(),
            source: meta.source.clone(),
            filename: display_filename(meta),
            scale: 0.0,
            fit: 0.0,
            pan: (0.0, 0.0),
            drag: None,
            orientation: geo::Orientation::default(),
            oriented: None,
            hi_res: None,
            hi_res_started: false,
            loading: false,
            load_error: None,
        }
    }

    fn new_loading(meta: &ImageGalleryItem) -> Self {
        let mut item = Self::new_image(ImageContent::Bitmap(empty_raster()), meta);
        item.loading = true;
        item
    }

    fn new_diagram(vector: Rc<VectorAsset>, label: String) -> Self {
        Self {
            content: ViewerContent::Diagram(vector),
            alt: label.clone(),
            raw_alt: label,
            url: String::new(),
            source: None,
            filename: None,
            scale: 0.0,
            fit: 0.0,
            pan: (0.0, 0.0),
            drag: None,
            orientation: geo::Orientation::default(),
            oriented: None,
            hi_res: None,
            hi_res_started: false,
            loading: false,
            load_error: None,
        }
    }

    /// 内容原始逻辑尺寸（不含旋转）；占位为空时 `None`。
    fn base_size(&self) -> Option<(f32, f32)> {
        match &self.content {
            ViewerContent::Image(content) => Some(content.size()),
            ViewerContent::Diagram(vector) => Some((vector.width.max(1.0), vector.height.max(1.0))),
            ViewerContent::Empty => None,
        }
    }

    /// 旋转/翻转后的显示逻辑尺寸。
    fn display_size(&self) -> Option<(f32, f32)> {
        self.base_size().map(|(w, h)| self.orientation.size(w, h))
    }

    fn can_orient(&self) -> bool {
        matches!(&self.content, ViewerContent::Image(ImageContent::Bitmap(_)))
    }

    fn apply_orientation(&mut self, orientation: geo::Orientation) {
        self.orientation = orientation;
        self.oriented = None;
        self.pan = (0.0, 0.0);
        self.drag = None;
    }
}

fn empty_raster() -> RasterImage {
    RasterImage::from_rgba(1, 1, vec![0u8; 4]).expect("1x1 raster")
}

/// 本地源文件名或 URL 末段（data URL 不取）。
fn display_filename(item: &ImageGalleryItem) -> Option<String> {
    if let Some(name) = item
        .source
        .as_deref()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
    {
        return Some(name.to_owned());
    }
    let clean = item.url.split(['?', '#']).next().unwrap_or("").trim();
    if clean.is_empty() || clean.to_ascii_lowercase().starts_with("data:") {
        return None;
    }
    let segment = clean.rsplit(['/', '\\']).next().unwrap_or(clean).trim();
    if segment.is_empty() {
        None
    } else {
        Some(segment.to_owned())
    }
}

/// 顶部信息全文：`文件名 · alt`（有文件名）；Mermaid 图表为 `Mermaid · label`。
fn header_full_text(item: &Item) -> String {
    if matches!(item.content, ViewerContent::Diagram(_)) {
        let label = item.raw_alt.trim();
        return if label.is_empty() {
            "Mermaid".to_owned()
        } else {
            format!("Mermaid · {label}")
        };
    }
    let alt = item.raw_alt.trim();
    match &item.filename {
        Some(name) if !alt.is_empty() => format!("{name} · {alt}"),
        Some(name) => name.clone(),
        None if !alt.is_empty() => alt.to_owned(),
        None if !item.url.trim().is_empty() => item.url.trim().to_owned(),
        None => "image".to_owned(),
    }
}

fn header_text(item: &Item) -> String {
    truncate_chars(&header_full_text(item), HEADER_MAX_CHARS)
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// lightbox 会话状态（`App.lightbox`）。
#[derive(Default)]
pub(crate) struct Lightbox {
    open: Option<Item>,
    /// Q-204-A：关闭淡出中（只绘制不接输入；进度归零后才清空会话）。
    closing: bool,
    /// 文档图片图集（文档顺序；表格/行内/HTML 图；图表与单图退化为空/单元素）。
    gallery: Vec<ImageGalleryItem>,
    index: usize,
    /// 图集切换的后台加载通道（与当前 index 绑定，渲染帧收割）。
    load: Option<Receiver<Result<DecodedImage, String>>>,
    /// 旋转与翻转弹出面板是否展开。
    rotate_menu: bool,
}

impl Lightbox {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some() && !self.closing
    }

    /// 图集切换的后台加载是否在途（测试等待判据）。
    pub(crate) fn loading(&self) -> bool {
        self.load.is_some()
    }

    /// 当前视图状态 `(绝对比例, 平移)`，未打开时 `None`（测试断言用；cpui 0.5 起无障碍
    /// 矩形裁到视口，放大后图片 rect 不再反映完整尺寸与平移量）。
    pub(crate) fn view(&self) -> Option<(f32, (f32, f32))> {
        let item = self.open.as_ref()?;
        self.is_open().then_some((item.scale, item.pan))
    }

    /// 带文档图集打开图片：当前项按 url+alt 定位；图集里找不到时追加为末项（不丢翻页）。
    pub(crate) fn open_image_gallery(
        &mut self,
        mut gallery: Vec<ImageGalleryItem>,
        current: ImageGalleryItem,
        content: ImageContent,
    ) {
        self.closing = false;
        self.rotate_menu = false;
        self.load = None;
        let index = if gallery.is_empty() {
            gallery.push(current.clone());
            0
        } else {
            gallery_index(&gallery, &current.url, &current.alt).unwrap_or_else(|| {
                gallery.push(current.clone());
                gallery.len() - 1
            })
        };
        self.gallery = gallery;
        self.index = index;
        self.open = Some(Item::new_image(content, &self.gallery[index]));
    }

    pub(crate) fn open_diagram(&mut self, vector: Rc<VectorAsset>, label: String) {
        self.closing = false;
        self.rotate_menu = false;
        self.load = None;
        self.gallery.clear();
        self.index = 0;
        self.open = Some(Item::new_diagram(vector, label));
    }

    pub(crate) fn close(&mut self) {
        if self.open.is_some() {
            self.closing = true;
            self.rotate_menu = false;
        }
    }
}

fn same_rect(a: aimio_markdown::scene::Rect, b: aimio_markdown::scene::Rect) -> bool {
    (a.x - b.x).abs() < 1.0
        && (a.y - b.y).abs() < 1.0
        && (a.width - b.width).abs() < 1.5
        && (a.height - b.height).abs() < 1.5
}

fn find_media_op(
    ops: &[DrawOp],
    target: aimio_markdown::scene::Rect,
    found: &mut Option<(aimio_markdown::scene::AssetId, aimio_markdown::scene::Rect)>,
) {
    if found.is_some() {
        return;
    }
    for op in ops {
        match op {
            DrawOp::Diagram(diagram) if same_rect(diagram.rect, target) => {
                *found = Some((diagram.asset, diagram.rect));
                return;
            }
            DrawOp::Image(image) if same_rect(image.rect, target) => {
                *found = Some((image.asset, image.rect));
                return;
            }
            DrawOp::Clip { ops, .. } => find_media_op(ops, target, found),
            _ => {}
        }
    }
}

/// 从场景命中取图片元信息（URL/alt/title/链接/本地源）。
pub(crate) fn image_meta_from_scene(
    scene: &Scene,
    asset: aimio_markdown::scene::AssetId,
) -> Option<ImageGalleryItem> {
    scene.hits.iter().find_map(|hit| match &hit.payload {
        HitPayload::ImageLightbox {
            asset: hit_asset,
            raw_alt,
            title,
            source,
            url,
            link,
            ..
        } if *hit_asset == asset => Some(ImageGalleryItem {
            url: url.clone(),
            alt: raw_alt.clone(),
            title: title.clone(),
            link: link.clone(),
            source: source.clone(),
        }),
        _ => None,
    })
}

/// 打开场景里的图片（图集上下文可选：`None` 为单图退化；预览传文档/基准目录/暗色）。
pub(crate) fn open_scene_image(
    lightbox: &mut Lightbox,
    scene: &Scene,
    asset: aimio_markdown::scene::AssetId,
    meta: ImageGalleryItem,
    gallery_ctx: Option<(&RichDoc, &Path, bool)>,
) {
    let Some(content) = crate::preview::image_actions::image_content_at(scene, asset) else {
        return;
    };
    open_image_content(lightbox, meta, content, gallery_ctx);
}

/// 以已快照的图片内容打开查看器（不按 `AssetId` 回查当前 `scene`；右键菜单快照路径，
/// 审计 45·14：菜单打开期间场景重排不会打开/操作到错误图片）。
pub(crate) fn open_image_content(
    lightbox: &mut Lightbox,
    meta: ImageGalleryItem,
    content: ImageContent,
    gallery_ctx: Option<(&RichDoc, &Path, bool)>,
) {
    let gallery = match gallery_ctx {
        Some((doc, base, dark)) => {
            let meta_all = doc_meta(doc);
            image_gallery(doc, &meta_all, Some(base), dark)
        }
        None => Vec::new(),
    };
    lightbox.open_image_gallery(gallery, meta, content);
}

/// 点击编辑态媒体放大按钮：按媒体槽 rect 定位对应资产，打开图表矢量 / 图片 viewer（只读）。
pub(crate) fn open_media_zoom(app: &mut App, scene: &Scene, block: BlockId, media_index: u32) {
    let Some(laid) = app.rich_editor.laid.as_ref() else {
        return;
    };
    open_media_zoom_impl(laid, &mut app.lightbox, scene, block, media_index, None);
}

/// 预览页媒体槽放大（图片带文档图集；图表退化）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn open_media_zoom_gallery(
    laid: &LaidDoc,
    lightbox: &mut Lightbox,
    scene: &Scene,
    block: BlockId,
    media_index: u32,
    doc: &RichDoc,
    base: &Path,
    dark: bool,
) {
    open_media_zoom_impl(
        laid,
        lightbox,
        scene,
        block,
        media_index,
        Some((doc, base, dark)),
    );
}

fn open_media_zoom_impl(
    laid: &LaidDoc,
    lightbox: &mut Lightbox,
    scene: &Scene,
    block: BlockId,
    media_index: u32,
    gallery_ctx: Option<(&RichDoc, &Path, bool)>,
) {
    let Some(bi) = laid.blocks.iter().position(|b| b.id == block) else {
        return;
    };
    let Some(slot) = laid.blocks[bi].media.get(media_index as usize) else {
        return;
    };
    let top = laid.tops.get(bi).copied().unwrap_or(0.0);
    let target = aimio_markdown::scene::Rect::new(
        slot.rect.x,
        top + slot.rect.y,
        slot.rect.width,
        slot.rect.height,
    );
    let mut target_op = None;
    find_media_op(&scene.ops, target, &mut target_op);
    let Some((asset_id, rect)) = target_op.or_else(|| {
        scene.hits.iter().find_map(|hit| match &hit.payload {
            HitPayload::ImageLightbox { asset, .. } if same_rect(hit.rect, target) => {
                Some((*asset, hit.rect))
            }
            _ => None,
        })
    }) else {
        return;
    };
    match scene.asset(asset_id) {
        Some(SceneAsset::Vector(vector)) => {
            let label = scene
                .a11y
                .iter()
                .find(|node| same_rect(node.rect, rect))
                .map(|node| node.name.clone())
                .unwrap_or_else(|| "diagram".to_owned());
            lightbox.open_diagram(Rc::clone(vector), label);
        }
        Some(SceneAsset::Raster(_)) | Some(SceneAsset::Gif(_)) => {
            // 优先按命中矩形取元信息（同图重复出现时 alt/链接各自精确），退回按资产查。
            let meta = scene.hits.iter().find_map(|hit| match &hit.payload {
                HitPayload::ImageLightbox {
                    asset,
                    url,
                    raw_alt,
                    title,
                    link,
                    source,
                    ..
                } if *asset == asset_id && same_rect(hit.rect, rect) => Some(ImageGalleryItem {
                    url: url.clone(),
                    alt: raw_alt.clone(),
                    title: title.clone(),
                    link: link.clone(),
                    source: source.clone(),
                }),
                _ => None,
            });
            if let Some(meta) = meta.or_else(|| image_meta_from_scene(scene, asset_id)) {
                open_scene_image(lightbox, scene, asset_id, meta, gallery_ctx);
            }
        }
        None => {}
    }
}

#[cfg(test)]
mod tests;
