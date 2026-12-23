//! 图片 lightbox（W5）：全窗遮罩居中显示图片，Esc / 点遮罩 / 关闭按钮退出，
//! 滚轮与按钮 1x~3x 缩放，放大后拖动平移（不新开窗口）。

use aimio_i18n::t;
use cpui::{Color, CursorIcon, IconName, Key, Ui};

use std::path::PathBuf;

use crate::app::App;
use aimio_markdown::media::image::decode::{self, DecodedImage, ScaleTo};
use aimio_markdown::media::image::{ImageContent, ImageError};

use crate::md_base::{CpuiCodec, cpui_bitmap};

const MASK: u32 = 0x000000;
const MASK_ALPHA: f32 = 0.78;
const OVERLAY_FG: u32 = 0xffffff;
const MIN_ZOOM: f32 = 1.0;
const MAX_ZOOM: f32 = 3.0;
const ZOOM_STEP: f32 = 0.25;
const WHEEL_ZOOM: f32 = 0.002;
/// 1x 适配视口时四周留白。
const FIT_MARGIN: f32 = 48.0;
/// lightbox 按需补解码的高清上限（长边像素）：3× 放大仍清晰，单张 ≤ 约 26 MB。
const HI_RES_MAX_EDGE: u32 = 2560;

struct Item {
    content: ImageContent,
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
}

impl Lightbox {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub(crate) fn open(&mut self, content: ImageContent, alt: String, source: Option<PathBuf>) {
        self.open = Some(Item {
            content,
            alt,
            zoom: MIN_ZOOM,
            pan: (0.0, 0.0),
            drag: None,
            source,
            hi_res: None,
            hi_res_started: false,
        });
    }

    pub(crate) fn close(&mut self) {
        self.open = None;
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
    if !app.lightbox.is_open() {
        return;
    }
    if ui.take_key(Key::Escape) {
        app.lightbox.close();
        return;
    }
    let Some(mut item) = app.lightbox.open.take() else {
        return;
    };
    poll_hi_res(&mut item);
    if !item.hi_res_started
        && item.source.is_some()
        && matches!(&item.content, ImageContent::Bitmap(raster) if raster.is_downscaled())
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
    let scroll = ui.input().scroll;
    if scroll != 0.0 {
        let next = item.zoom * (-scroll * WHEEL_ZOOM).exp();
        apply_zoom(&mut item.zoom, &mut item.pan, next);
    }
    let (img_w, img_h) = item.content.size();
    let scale = draw_scale((img_w, img_h), (ww, wh), item.zoom);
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
        .bg(Color::hex(MASK).alpha(MASK_ALPHA))
        .children_with_response(|ui| {
            let ((), image) = ui
                .column()
                .absolute()
                .left(left)
                .top(top)
                .w(draw_w)
                .h(draw_h)
                .children_with_response(|ui| draw_item(ui, &item, draw_w, draw_h, scale));
            if image.pressed()
                && item.drag.is_none()
                && let Some(pointer) = ui.pointer()
            {
                item.drag = Some((pointer, item.pan));
            }
            if !ui.input().down {
                item.drag = None;
            }
            if let Some((start_pointer, start_pan)) = item.drag
                && let Some(pointer) = ui.pointer()
            {
                let raw = (
                    start_pan.0 + pointer.0 - start_pointer.0,
                    start_pan.1 + pointer.1 - start_pointer.1,
                );
                item.pan = clamp_pan(raw, (draw_w, draw_h), (ww, wh));
            }
            if image.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }

            // 右上关闭按钮。
            let close_hint = t!("preview-lightbox-close");
            ui.column().absolute().right(20.).top(20.).children(|ui| {
                if overlay_button(ui, ("lb", 0), close_hint, 36.0, |ui| {
                    crate::ui::icons::icon(ui, IconName::Close, 16., Color::hex(OVERLAY_FG));
                }) {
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
                        .bg(Color::hex(OVERLAY_FG).alpha(0.12))
                        .px(8.)
                        .py(6.)
                        .gap(4.)
                        .items_center()
                        .children(|ui| {
                            if overlay_button(ui, ("lb", 1), zoom_out_hint, 32.0, |ui| {
                                glyph(ui, "−");
                            }) {
                                let next = item.zoom - ZOOM_STEP;
                                apply_zoom(&mut item.zoom, &mut item.pan, next);
                            }
                            ui.column()
                                .w(56.)
                                .h(32.)
                                .justify_center()
                                .items_center()
                                .children(|ui| {
                                    ui.text(format!("{:.0}%", item.zoom * 100.0))
                                        .text_color(Color::hex(OVERLAY_FG))
                                        .text_size(13.);
                                });
                            if overlay_button(ui, ("lb", 2), zoom_in_hint, 32.0, |ui| {
                                glyph(ui, "+");
                            }) {
                                let next = item.zoom + ZOOM_STEP;
                                apply_zoom(&mut item.zoom, &mut item.pan, next);
                            }
                            if overlay_button(ui, ("lb", 3), reset_hint, 32.0, |ui| {
                                glyph(ui, "1x");
                            }) {
                                apply_zoom(&mut item.zoom, &mut item.pan, MIN_ZOOM);
                            }
                        });
                });
        });
    if overlay.clicked() {
        close = true;
    }
    if !close {
        app.lightbox.open = Some(item);
    }
}

fn glyph(ui: &mut Ui<'_>, text: &str) {
    ui.text(text.to_owned())
        .text_color(Color::hex(OVERLAY_FG))
        .text_size(14.);
}

fn overlay_button(
    ui: &mut Ui<'_>,
    key: (&'static str, u8),
    hint: impl std::fmt::Display,
    size: f32,
    draw: impl FnOnce(&mut Ui<'_>),
) -> bool {
    let hovered = crate::ui::components::hover_shown(ui, key);
    let fill = if hovered { 0.24 } else { 0.12 };
    let ((), response) = ui
        .row()
        .w(size)
        .h(size)
        .rounded(size / 2.0)
        .justify_center()
        .items_center()
        .bg(Color::hex(OVERLAY_FG).alpha(fill))
        .children_with_response(draw);
    crate::ui::components::hover_commit(ui, key, response.hovered());
    ui.tooltip(&response, hint);
    response.clicked()
}

fn poll_hi_res(item: &mut Item) {
    let Some(rx) = &item.hi_res else {
        return;
    };
    match rx.try_recv() {
        Ok(Ok(decoded)) => {
            item.content = decoded.into_content();
            item.hi_res = None;
        }
        Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => item.hi_res = None,
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
    }
}

fn draw_item(ui: &mut Ui<'_>, item: &Item, draw_w: f32, draw_h: f32, scale: f32) {
    match &item.content {
        ImageContent::Bitmap(raster) => {
            if let Some(bitmap) = cpui_bitmap(raster) {
                ui.image(&bitmap).size(draw_w, draw_h).alt(item.alt.clone());
            }
        }
        ImageContent::Gif(animation) => {
            if let Some(frame) = animation.frames.first()
                && let Some(bitmap) = cpui_bitmap(&frame.pixels)
            {
                ui.image(&bitmap).size(draw_w, draw_h).alt(item.alt.clone());
            }
        }
        ImageContent::Svg(doc) => {
            let system = ui.font_system().clone();
            let doc = doc.clone();
            let label = if item.alt.is_empty() {
                "SVG".to_owned()
            } else {
                item.alt.clone()
            };
            let _ = ui.canvas(draw_w, draw_h).aria_label(label).paint(move |p| {
                crate::preview::svg_paint::paint(p, &doc, (0.0, 0.0), scale, &system);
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
