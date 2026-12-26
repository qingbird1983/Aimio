//! 图片 lightbox（W5）：全窗遮罩居中显示图片，Esc / 点遮罩 / 关闭按钮退出，
//! 滚轮与按钮 1x~3x 缩放，放大后拖动平移（不新开窗口）。

use aimio_i18n::t;
use cpui::{Color, CursorIcon, IconName, Key, Sizing, Ui, accesskit::Role};

use std::path::PathBuf;
use std::rc::Rc;

use crate::app::App;
use aimio_markdown::document::BlockId;
use aimio_markdown::media::image::decode::{self, DecodedImage, ScaleTo};
use aimio_markdown::media::image::{ImageContent, ImageError};
use aimio_markdown::scene::{DrawOp, HitPayload, Scene, SceneAsset, VectorAsset};

use crate::md_base::{CpuiCodec, cpui_bitmap};
use crate::ui::motion;

const MASK: u32 = 0x000000;
const MASK_ALPHA: f32 = 0.78;
const OVERLAY_FG: u32 = 0xffffff;
/// 遮罩与覆盖层前景色集中出口（裸 hex 只留在常量定义处）。
fn scrim() -> Color {
    Color::hex(MASK).alpha(MASK_ALPHA)
}
fn overlay_fg() -> Color {
    Color::hex(OVERLAY_FG)
}
const MIN_ZOOM: f32 = 1.0;
const MAX_ZOOM: f32 = 3.0;
const ZOOM_STEP: f32 = 0.25;
const WHEEL_ZOOM: f32 = 0.002;
/// 1x 适配视口时四周留白。
const FIT_MARGIN: f32 = 48.0;
/// lightbox 按需补解码的高清上限（长边像素）：3× 放大仍清晰，单张 ≤ 约 26 MB。
const HI_RES_MAX_EDGE: u32 = 2560;

enum ViewerContent {
    Image(ImageContent),
    Diagram(Rc<VectorAsset>),
}

impl ViewerContent {
    fn size(&self) -> (f32, f32) {
        match self {
            Self::Image(content) => content.size(),
            Self::Diagram(vector) => (vector.width.max(1.0), vector.height.max(1.0)),
        }
    }
}

struct Item {
    content: ViewerContent,
    alt: String,
    zoom: f32,
    pan: (f32, f32),
    /// 拖动：按下时的 pointer 与当时的 pan。
    drag: Option<((f32, f32), (f32, f32))>,
    /// 本地源路径：当前位图被缩过时用于后台补高清。
    source: Option<PathBuf>,
    hi_res: Option<std::sync::mpsc::Receiver<Result<DecodedImage, ImageError>>>,
    hi_res_started: bool,
}

/// lightbox 会话状态（`App.lightbox`）。
#[derive(Default)]
pub(crate) struct Lightbox {
    open: Option<Item>,
    /// Q-204-A：关闭淡出中（只绘制不接输入；进度归零后才清空会话）。
    closing: bool,
}

impl Lightbox {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some() && !self.closing
    }

    pub(crate) fn open(&mut self, content: ImageContent, alt: String, source: Option<PathBuf>) {
        self.closing = false;
        self.open = Some(Item {
            content: ViewerContent::Image(content),
            alt,
            zoom: MIN_ZOOM,
            pan: (0.0, 0.0),
            drag: None,
            source,
            hi_res: None,
            hi_res_started: false,
        });
    }

    pub(crate) fn open_diagram(&mut self, vector: Rc<VectorAsset>, label: String) {
        self.closing = false;
        self.open = Some(Item {
            content: ViewerContent::Diagram(vector),
            alt: label,
            zoom: MIN_ZOOM,
            pan: (0.0, 0.0),
            drag: None,
            source: None,
            hi_res: None,
            hi_res_started: false,
        });
    }

    pub(crate) fn close(&mut self) {
        if self.open.is_some() {
            self.closing = true;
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

/// 点击编辑态媒体放大按钮：按媒体槽 rect 定位对应资产，打开图表矢量 / 图片 viewer（只读）。
pub(crate) fn open_media_zoom(app: &mut App, scene: &Scene, block: BlockId, media_index: u32) {
    let Some(laid) = app.rich_editor.laid.as_ref() else {
        return;
    };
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
            app.lightbox.open_diagram(Rc::clone(vector), label);
        }
        Some(SceneAsset::Raster(_)) | Some(SceneAsset::Gif(_)) => {
            if let Some(HitPayload::ImageLightbox {
                asset, alt, source, ..
            }) = scene.hits.iter().find_map(|hit| {
                matches!(hit.payload, HitPayload::ImageLightbox { asset, .. } if asset == asset_id)
                    .then_some(&hit.payload)
            }) {
                crate::md_base::open_image_lightbox(
                    scene,
                    *asset,
                    alt,
                    source.clone(),
                    &mut app.lightbox,
                );
            }
        }
        None => {}
    }
}

fn clamp_zoom(zoom: f32) -> f32 {
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
}

fn apply_zoom(zoom: &mut f32, pan: &mut (f32, f32), next: f32) {
    *zoom = clamp_zoom(next);
    if (*zoom - MIN_ZOOM).abs() < 1e-4 {
        *pan = (0.0, 0.0);
    }
}

/// 平移收界：图像比窗口大时最多移动到边角贴窗口边；不大于窗口时固定居中。
fn clamp_pan(pan: (f32, f32), draw: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    let max_x = ((draw.0 - window.0) / 2.0).max(0.0);
    let max_y = ((draw.1 - window.1) / 2.0).max(0.0);
    (pan.0.clamp(-max_x, max_x), pan.1.clamp(-max_y, max_y))
}

/// 1x 时的适配缩放（只缩小不放大），再乘 zoom。
fn draw_scale(img: (f32, f32), window: (f32, f32), zoom: f32) -> f32 {
    let fit_x = (window.0 - FIT_MARGIN * 2.0).max(1.0) / img.0.max(1.0);
    let fit_y = (window.1 - FIT_MARGIN * 2.0).max(1.0) / img.1.max(1.0);
    fit_x.min(fit_y).min(1.0) * zoom
}

/// 根层渲染 lightbox（作为覆盖全窗的遮罩层，最顶层）。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if app.lightbox.open.is_none() {
        // cpui 的 `animate_with` 首次见键即落在 target：未打开时以 0 预热，打开首帧才能从 0 淡入。
        let _ = motion::panel(ui, "lightbox", false);
        return;
    }
    if ui.take_key(Key::Escape) {
        app.lightbox.close();
    }
    // Q-204-A：关闭淡出中也要绘制到进度归零；会话数据归零后才清空，重开从 0 起播。
    let closing = app.lightbox.closing;
    let progress = motion::panel(ui, "lightbox", !closing);
    if closing && progress <= 0.0 {
        app.lightbox.open = None;
        return;
    }
    let Some(mut item) = app.lightbox.open.take() else {
        return;
    };
    poll_hi_res(&mut item);
    if !item.hi_res_started
        && item.source.is_some()
        && matches!(&item.content, ViewerContent::Image(ImageContent::Bitmap(raster)) if raster.is_downscaled())
    {
        item.hi_res_started = true;
        if let Some(path) = item.source.clone() {
            let (tx, rx) = std::sync::mpsc::channel();
            let waker = ui.waker();
            std::thread::spawn(move || {
                let codec = CpuiCodec;
                let result = decode::load_file_scaled_raw(
                    &path,
                    Some(ScaleTo::Edge(HI_RES_MAX_EDGE)),
                    &codec,
                );
                let _ = tx.send(result);
                waker.wake();
            });
            item.hi_res = Some(rx);
        }
    }
    let (ww, wh) = ui.window_size();
    let scroll = if closing { 0.0 } else { ui.input().scroll };
    if scroll != 0.0 {
        let next = item.zoom * (-scroll * WHEEL_ZOOM).exp();
        apply_zoom(&mut item.zoom, &mut item.pan, next);
    }
    let (img_w, img_h) = item.content.size();
    let scale = draw_scale((img_w, img_h), (ww, wh), item.zoom);
    let fonts = ui.font_system().clone();
    let draw_w = (img_w * scale).max(1.0);
    let draw_h = (img_h * scale).max(1.0);
    item.pan = clamp_pan(item.pan, (draw_w, draw_h), (ww, wh));
    let left = (ww - draw_w) / 2.0 + item.pan.0;
    let top = (wh - draw_h) / 2.0 + item.pan.1;
    let mut close = false;
    let ((), overlay) = ui
        .column()
        .absolute()
        .left(0.)
        .top(0.)
        .w(ww)
        .h(wh)
        .bg(scrim())
        .opacity(progress)
        .children_with_response(|ui| {
            let ((), image) = ui
                .column()
                .absolute()
                .left(left)
                .top(top)
                .w(draw_w)
                .h(draw_h)
                .children_with_response(|ui| draw_item(ui, &item, draw_w, draw_h, &fonts));
            if !closing
                && image.pressed()
                && item.drag.is_none()
                && let Some(pointer) = ui.pointer()
            {
                item.drag = Some((pointer, item.pan));
            }
            if !ui.input().down {
                item.drag = None;
            }
            if !closing
                && let Some((start_pointer, start_pan)) = item.drag
                && let Some(pointer) = ui.pointer()
            {
                let raw = (
                    start_pan.0 + pointer.0 - start_pointer.0,
                    start_pan.1 + pointer.1 - start_pointer.1,
                );
                item.pan = clamp_pan(raw, (draw_w, draw_h), (ww, wh));
            }
            if !closing && image.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }

            // 右上关闭按钮。
            let close_hint = t!("preview-lightbox-close");
            ui.column().absolute().right(20.).top(20.).children(|ui| {
                if overlay_button(ui, close_hint, 36.0, |ui| {
                    crate::ui::icons::icon(ui, IconName::Close, 16., overlay_fg());
                }) && !closing
                {
                    close = true;
                }
            });

            // 底部居中缩放控制条。
            let zoom_in_hint = t!("preview-lightbox-zoom-in");
            let zoom_out_hint = t!("preview-lightbox-zoom-out");
            let reset_hint = t!("preview-lightbox-zoom-reset");
            ui.row()
                .absolute()
                .bottom(24.)
                .left(0.)
                .w(ww)
                .justify_center()
                .children(|ui| {
                    ui.row()
                        .rounded(18.)
                        .bg(overlay_fg().alpha(0.12))
                        .px(8.)
                        .py(6.)
                        .gap(4.)
                        .items_center()
                        .children(|ui| {
                            if overlay_button(ui, zoom_out_hint, 32.0, |ui| {
                                glyph(ui, "−");
                            }) && !closing
                            {
                                let next = item.zoom - ZOOM_STEP;
                                apply_zoom(&mut item.zoom, &mut item.pan, next);
                            }
                            ui.column()
                                .w(56.)
                                .h(32.)
                                .justify_center()
                                .items_center()
                                .children(|ui| {
                                    let size = ui.theme().font_size;
                                    ui.text(format!("{:.0}%", item.zoom * 100.0))
                                        .text_color(overlay_fg())
                                        .text_size(size);
                                });
                            if overlay_button(ui, zoom_in_hint, 32.0, |ui| {
                                glyph(ui, "+");
                            }) && !closing
                            {
                                let next = item.zoom + ZOOM_STEP;
                                apply_zoom(&mut item.zoom, &mut item.pan, next);
                            }
                            if overlay_button(ui, reset_hint, 32.0, |ui| {
                                glyph(ui, "1x");
                            }) && !closing
                            {
                                apply_zoom(&mut item.zoom, &mut item.pan, MIN_ZOOM);
                            }
                        });
                });
        });
    if !closing && overlay.clicked() {
        close = true;
    }
    // 关闭淡出期间保留会话，等进度归零（本函数顶部）再清空。
    app.lightbox.open = Some(item);
    if close {
        app.lightbox.close();
    }
}

fn glyph(ui: &mut Ui<'_>, text: &str) {
    let size = ui.theme().font_size + 1.;
    ui.text(text.to_owned())
        .text_color(overlay_fg())
        .text_size(size);
}

fn overlay_button(
    ui: &mut Ui<'_>,
    hint: impl std::fmt::Display,
    size: f32,
    draw: impl FnOnce(&mut Ui<'_>),
) -> bool {
    let fg = overlay_fg();
    let label = hint.to_string();
    let aria = label.clone();
    // 视觉保持原容器；透明覆盖层承载焦点/键盘/读屏语义。
    let (hit, _) = ui
        .row()
        .w(size)
        .h(size)
        .rounded(size / 2.0)
        .justify_center()
        .items_center()
        .bg(fg.alpha(0.12))
        .hover(|style| style.bg(fg.alpha(0.24)))
        .children_with_response(|ui| {
            draw(ui);
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w_fill()
                .h_fill()
                .children_with_response(|ui| {
                    ui.canvas(Sizing::FILL, Sizing::FILL)
                        .rounded(size / 2.0)
                        .focusable()
                        .keys(&[Key::Enter, Key::Space])
                        .aria_role(Role::Button)
                        .aria_label(aria)
                        .paint(|_| {})
                })
                .0
        });
    ui.tooltip(&hit, label.as_str());
    crate::ui::components::activated(ui, &hit)
}

fn poll_hi_res(item: &mut Item) {
    let Some(rx) = &item.hi_res else {
        return;
    };
    match rx.try_recv() {
        Ok(Ok(decoded)) => {
            item.content = ViewerContent::Image(decoded.into_content());
            item.hi_res = None;
        }
        Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => item.hi_res = None,
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
    }
}

fn draw_item(ui: &mut Ui<'_>, item: &Item, draw_w: f32, draw_h: f32, fonts: &cpui::FontSystem) {
    match &item.content {
        ViewerContent::Image(ImageContent::Bitmap(raster)) => {
            if let Some(bitmap) = cpui_bitmap(raster) {
                ui.image(&bitmap).size(draw_w, draw_h).alt(item.alt.clone());
            }
        }
        ViewerContent::Image(ImageContent::Gif(animation)) => {
            if let Some(frame) = animation.frames.first()
                && let Some(bitmap) = cpui_bitmap(&frame.pixels)
            {
                ui.image(&bitmap).size(draw_w, draw_h).alt(item.alt.clone());
            }
        }
        ViewerContent::Diagram(vector) => {
            let scale = if vector.width > 0.0 {
                draw_w / vector.width
            } else {
                1.0
            };
            let alt = item.alt.clone();
            let vector = Rc::clone(vector);
            let fonts = fonts.clone();
            ui.canvas(draw_w, draw_h)
                .aria_role(Role::Image)
                .aria_label(alt)
                .paint(move |p| {
                    crate::md_base::paint_vector_asset(&mut *p, &fonts, &vector, 0.0, 0.0, scale);
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_clamps_between_one_and_three() {
        assert_eq!(clamp_zoom(0.5), MIN_ZOOM);
        assert_eq!(clamp_zoom(9.0), MAX_ZOOM);
        assert_eq!(clamp_zoom(2.0), 2.0);
    }

    #[test]
    fn pan_clamps_to_image_overflow_and_resets_at_one() {
        assert_eq!(
            clamp_pan((100.0, -100.0), (400.0, 300.0), (200.0, 200.0)),
            (100.0, -50.0)
        );
        // 图不大于窗口：固定居中。
        assert_eq!(
            clamp_pan((10.0, -10.0), (150.0, 150.0), (200.0, 200.0)),
            (0.0, 0.0)
        );
        let (mut zoom, mut pan) = (2.0, (12.0, -8.0));
        apply_zoom(&mut zoom, &mut pan, 1.0);
        assert_eq!((zoom, pan), (1.0, (0.0, 0.0)));
        apply_zoom(&mut zoom, &mut pan, 5.0);
        assert_eq!(zoom, 3.0);
    }

    #[test]
    fn fit_scale_only_shrinks_large_images() {
        // 小图 1x 不放大。
        assert_eq!(draw_scale((100.0, 50.0), (800.0, 600.0), 1.0), 1.0);
        // 大图按较紧的轴缩进留有 48px 边距的窗口内。
        let scale = draw_scale((1200.0, 600.0), (800.0, 600.0), 1.0);
        assert!((scale - (800.0 - 96.0) / 1200.0).abs() < 1e-6, "{scale}");
        // zoom 倍率线性放大。
        let zoomed = draw_scale((1200.0, 600.0), (800.0, 600.0), 2.0);
        assert!((zoomed - scale * 2.0).abs() < 1e-6);
    }
}
