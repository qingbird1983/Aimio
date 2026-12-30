//! 查看器渲染帧（Q-245 自 mod.rs 拆出守体量）：遮罩 overlay、图片/图表绘制、缩放/平移/旋转输入、
//! 图集切换与后台上限补解码。

use std::path::PathBuf;
use std::rc::Rc;

use aimio_i18n::t;
use aimio_markdown::media::image::decode::{self, ScaleTo};
use aimio_markdown::media::image::viewer as geo;
use aimio_markdown::media::image::{ImageContent, RasterImage, transform};
use cpui::accesskit::Role;
use cpui::{CursorIcon, Key, Place, Style, Ui};

use crate::app::App;
use crate::md_base::{CpuiCodec, cpui_bitmap};
use crate::ui::{motion, tokens};

use super::gallery;
use super::toolbar::{self, ToolbarActions, ToolbarView};
use super::{Item, Lightbox, ViewerContent, header_full_text, header_text};

/// 根层渲染 lightbox（顶层 `overlay` 层：屏蔽正文滚轮/点击，`Place::Fill` 覆盖整窗）。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if app.lightbox.open.is_none() {
        let _ = motion::fold(ui, "lightbox", false);
        return;
    }
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    let cache_root = aimio_config::cache_dir();
    let lightbox = &mut app.lightbox;
    let closing = lightbox.closing;
    if ui.take_key(Key::Escape) {
        if lightbox.rotate_menu {
            lightbox.rotate_menu = false;
            ui.request_repaint();
        } else if !closing {
            lightbox.close();
        }
    }
    let closing = lightbox.closing;
    let progress = motion::fold(ui, "lightbox", !closing);
    if closing && progress <= 0.0 {
        lightbox.open = None;
        lightbox.load = None;
        lightbox.gallery.clear();
        lightbox.index = 0;
        return;
    }
    poll_loading(lightbox);
    let gallery_len = lightbox.gallery.len();
    let current_index = lightbox.index;
    let Some(item) = lightbox.open.as_mut() else {
        return;
    };
    poll_hi_res(item);
    start_hi_res(item, ui);

    let (ww, wh) = ui.window_size();
    let mut close = false;
    let mut switch_delta: i32 = 0;
    let mut open_source = false;
    let mut rotate_menu = lightbox.rotate_menu;

    // 键盘（模态内；全局动作在查看器打开时被门控跳过）：左右翻页、+/- 缩放、0 适应、R 旋转。
    let keys: Vec<Key> = ui.input().keys.clone();
    let typed = ui.input().text.clone();
    let ready = !item.loading && item.load_error.is_none() && item.base_size().is_some();
    if !closing && !rotate_menu && ready {
        if keys.contains(&Key::Left) && gallery_len > 1 {
            switch_delta = -1;
        } else if keys.contains(&Key::Right) && gallery_len > 1 {
            switch_delta = 1;
        }
        if typed.contains('+') || typed.contains('=') {
            zoom_by_factor(item, 1.25, (ww, wh));
        } else if typed.contains('-') {
            zoom_by_factor(item, 1.0 / 1.25, (ww, wh));
        }
        if typed.contains('0') || ui.shortcut_pressed(cpui::Shortcut::command('0')) {
            reset_fit(item);
        }
        if (typed.contains('r') || typed.contains('R')) && item.can_orient() {
            let next = item.orientation.rotate_cw();
            item.apply_orientation(next);
        }
    }
    let source_path = item.source.clone();
    let can_orient = item.can_orient();
    let can_open_source = source_path.as_ref().is_some_and(|path| path.is_file());

    // 视口自适应（沿用 Phase-28 图片查看器：用户未手动缩放时跟随窗口）。
    let content_size = if ready { item.display_size() } else { None };
    if let Some(size) = content_size {
        let fit_now = geo::fit_scale(size, (ww, wh));
        if item.scale <= 0.0 || (item.scale - item.fit).abs() < 1e-4 {
            item.scale = fit_now;
        }
        item.fit = fit_now;
        // 滚轮缩放：以指针为锚，10%~800% 夹取。
        let scroll = if closing || rotate_menu {
            0.0
        } else {
            ui.input().scroll
        };
        if scroll != 0.0 {
            let pointer = ui.pointer().unwrap_or((ww / 2.0, wh / 2.0));
            let pointer_rel = (pointer.0 - ww / 2.0, pointer.1 - wh / 2.0);
            let next = geo::wheel_scale(item.scale, scroll);
            item.pan = geo::zoom_around(item.scale, item.pan, pointer_rel, next);
            item.scale = next;
            item.pan = geo::clamp_pan(item.pan, size, (ww, wh), item.scale);
            ui.request_repaint();
        }
        item.pan = geo::clamp_pan(item.pan, size, (ww, wh), item.scale);
    }
    let (left, top, draw_w, draw_h) = match content_size {
        Some(size) => geo::image_rect(size, (ww, wh), item.scale, item.pan),
        None => (ww / 2.0, wh / 2.0, 0.0, 0.0),
    };
    let fonts = ui.font_system().clone();
    let header = header_text(item);
    let header_full = header_full_text(item);
    let toolbar_view = ToolbarView {
        scale_percent: (item.scale * 100.0).round() as i32,
        index: if gallery_len == 0 {
            1
        } else {
            current_index + 1
        },
        total: gallery_len.max(1),
        content_ready: ready,
        can_orient,
        can_open_source,
        rotate_menu_open: rotate_menu,
        orientation: item.orientation,
        window: (ww, wh),
    };
    let mut actions = ToolbarActions::default();
    let mut toggle_rotate = false;

    let ((), overlay) = ui
        .overlay(Place::Fill)
        .style(
            Style::column()
                .w(ww)
                .h(wh)
                .bg(tokens::lightbox_scrim())
                .opacity(progress),
        )
        .children_with_response(|ui| {
            if content_size.is_some() {
                let ((), image) = ui
                    .column()
                    .absolute()
                    .left(left)
                    .top(top)
                    .w(draw_w)
                    .h(draw_h)
                    .children_with_response(|ui| draw_item(ui, item, draw_w, draw_h, &fonts));
                if !closing && let Some(size) = content_size {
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
                        item.pan = geo::clamp_pan(raw, size, (ww, wh), item.scale);
                    }
                    if image.hovered() {
                        let cursor = if ui.input().down {
                            CursorIcon::Grabbing
                        } else {
                            CursorIcon::Grab
                        };
                        ui.set_cursor(cursor);
                    }
                    if image.clicked() && rotate_menu {
                        rotate_menu = false;
                        ui.request_repaint();
                    }
                    if image.clicked() && image.clicks() >= 2 {
                        if (item.scale - item.fit).abs() < 1e-3 {
                            item.scale = geo::clamp_scale(1.0);
                        } else {
                            item.scale = item.fit;
                        }
                        item.pan = (0.0, 0.0);
                        ui.request_repaint();
                    }
                }
            } else {
                // 加载中 / 失败占位（居中提示）。
                let message = if item.load_error.is_some() {
                    t!("preview-image-viewer-load-failed").to_string()
                } else {
                    t!("preview-image-loading").to_string()
                };
                ui.row()
                    .absolute()
                    .left(0.)
                    .top(0.)
                    .w(ww)
                    .h(wh)
                    .justify_center()
                    .items_center()
                    .children(|ui| {
                        ui.text(message)
                            .text_color(tokens::lightbox_fg().alpha(0.8))
                            .text_size(13.);
                    });
            }
            toolbar::header(ui, ww, &header, &header_full);
            if !closing {
                toolbar::toolbar(ui, &toolbar_view, &mut actions);
            }
        });
    let pointer = ui.pointer();
    let on_content = pointer.is_some_and(|p| {
        content_size.is_some_and(|_| {
            p.0 >= left && p.0 <= left + draw_w && p.1 >= top && p.1 <= top + draw_h
        })
    });
    let on_toolbar = pointer.is_some_and(|p| toolbar::on_toolbar(p, (ww, wh), rotate_menu));
    if !closing && overlay.clicked() && !on_content && !on_toolbar {
        if rotate_menu {
            rotate_menu = false;
        } else if overlay.clicks() < 2 {
            // 双击预览图打开查看器时，第二击落在遮罩上（多击序列）不关闭；单击遮罩照常关闭。
            close = true;
        }
    }
    let toggle_requested = actions.toggle_rotate_menu || actions.orientation.is_some();
    if !closing {
        if actions.close {
            close = true;
        }
        if actions.switch_delta != 0 {
            switch_delta += actions.switch_delta;
        }
        if actions.open_source {
            open_source = true;
        }
        if actions.toggle_rotate_menu {
            toggle_rotate = true;
        }
        if ready && content_size.is_some() {
            let mut zoom_changed = false;
            if actions.zoom_factor != 0.0 {
                zoom_by_factor(item, actions.zoom_factor, (ww, wh));
                rotate_menu = false;
                zoom_changed = true;
            }
            if actions.fit {
                reset_fit(item);
                rotate_menu = false;
                zoom_changed = true;
            }
            if actions.actual {
                item.scale = 1.0;
                item.pan = (0.0, 0.0);
                rotate_menu = false;
                zoom_changed = true;
            }
            if let Some(orientation) = actions.orientation
                && can_orient
            {
                item.apply_orientation(orientation);
                rotate_menu = false;
                zoom_changed = true;
            }
            if zoom_changed {
                ui.request_repaint();
            }
        }
        if toggle_rotate {
            rotate_menu = !rotate_menu;
        }
    }
    // 记录面板状态后释放 item 借用，处理切图与关闭等会话级动作。
    lightbox.rotate_menu = if closing { false } else { rotate_menu };
    if toggle_requested {
        ui.request_repaint();
    }
    if switch_delta != 0 && !closing {
        switch_gallery(lightbox, switch_delta, ui, proxy, cache_root);
    }
    if open_source && let Some(path) = source_path {
        crate::workspace::reading_base::open_in_default_app(&path);
    }
    if close && !lightbox.closing {
        lightbox.close();
    }
}

fn zoom_by_factor(item: &mut Item, factor: f32, window: (f32, f32)) {
    let Some(size) = item.display_size() else {
        return;
    };
    let next = geo::clamp_scale(item.scale * factor);
    item.pan = geo::zoom_around(item.scale, item.pan, (0.0, 0.0), next);
    item.scale = next;
    item.pan = geo::clamp_pan(item.pan, size, window, item.scale);
}

fn reset_fit(item: &mut Item) {
    if item.fit > 0.0 {
        item.scale = item.fit;
    }
    item.pan = (0.0, 0.0);
    item.drag = None;
}

/// 图集切页（循环）：发起后台加载并重置元信息；加载结果由 `poll_loading` 收割。
fn switch_gallery(
    lightbox: &mut Lightbox,
    delta: i32,
    ui: &mut Ui<'_>,
    proxy: Option<String>,
    cache_root: Option<PathBuf>,
) {
    let len = lightbox.gallery.len();
    if len <= 1 {
        return;
    }
    let next = ((lightbox.index as i64 + i64::from(delta)).rem_euclid(len as i64)) as usize;
    if next == lightbox.index {
        return;
    }
    lightbox.index = next;
    lightbox.rotate_menu = false;
    let meta = lightbox.gallery[next].clone();
    let waker = ui.waker();
    lightbox.load = Some(gallery::spawn_load(waker, meta.clone(), cache_root, proxy));
    lightbox.open = Some(Item::new_loading(&meta));
    ui.request_repaint();
}

fn poll_loading(lightbox: &mut Lightbox) {
    let Some(rx) = lightbox.load.as_ref() else {
        return;
    };
    let outcome = match rx.try_recv() {
        Ok(result) => Some(result),
        Err(std::sync::mpsc::TryRecvError::Empty) => None,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("load task lost".to_owned())),
    };
    let Some(result) = outcome else {
        return;
    };
    lightbox.load = None;
    let Some(item) = lightbox.open.as_mut() else {
        return;
    };
    if !item.loading {
        return;
    }
    item.loading = false;
    match result {
        Ok(decoded) => {
            item.content = ViewerContent::Image(decoded.into_content());
            item.scale = 0.0;
            item.fit = 0.0;
            item.pan = (0.0, 0.0);
            item.drag = None;
            item.orientation = geo::Orientation::default();
            item.oriented = None;
            item.hi_res = None;
            // 图集项已按查看器上限解码：不再触发补解码（避免同上限重复加载）。
            item.hi_res_started = true;
            item.load_error = None;
        }
        Err(_) => {
            item.content = ViewerContent::Empty;
            item.load_error = Some("load failed".to_owned());
        }
    }
}

fn poll_hi_res(item: &mut Item) {
    let Some(rx) = &item.hi_res else {
        return;
    };
    match rx.try_recv() {
        Ok(Ok(decoded)) => {
            item.content = ViewerContent::Image(decoded.into_content());
            item.oriented = None;
            item.hi_res = None;
        }
        Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => item.hi_res = None,
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
    }
}

fn start_hi_res(item: &mut Item, ui: &Ui<'_>) {
    if item.hi_res_started || item.source.is_none() {
        return;
    }
    let ViewerContent::Image(ImageContent::Bitmap(raster)) = &item.content else {
        return;
    };
    if !raster.is_downscaled() {
        return;
    }
    item.hi_res_started = true;
    if let Some(path) = item.source.clone() {
        let (tx, rx) = std::sync::mpsc::channel();
        let waker = ui.waker();
        std::thread::spawn(move || {
            let codec = CpuiCodec;
            let result = decode::load_file_scaled_raw(
                &path,
                Some(ScaleTo::Edge(gallery::VIEWER_EDGE)),
                &codec,
            );
            let _ = tx.send(result);
            waker.wake();
        });
        item.hi_res = Some(rx);
    }
}

/// 取当前项旋转后的位图（懒变换 + 缓存）。
fn oriented_raster(item: &mut Item) -> Option<RasterImage> {
    let ViewerContent::Image(ImageContent::Bitmap(raster)) = &item.content else {
        return None;
    };
    if item.orientation.is_identity() {
        return Some(raster.clone());
    }
    if let Some((cached_orientation, cached)) = &item.oriented
        && *cached_orientation == item.orientation
    {
        return Some(cached.clone());
    }
    let (pixel_w, pixel_h) = raster.pixel_size();
    let (logical_w, logical_h) = raster.size();
    let (out_w, out_h) = item.orientation.size(logical_w, logical_h);
    let (pixels, new_w, new_h) =
        transform::transform_rgba(raster.pixels(), pixel_w, pixel_h, item.orientation)?;
    let rotated = RasterImage::from_parts(
        std::sync::Arc::<[u8]>::from(pixels),
        new_w,
        new_h,
        out_w.round() as u32,
        out_h.round() as u32,
    )?;
    item.oriented = Some((item.orientation, rotated.clone()));
    Some(rotated)
}

fn draw_item(ui: &mut Ui<'_>, item: &mut Item, draw_w: f32, draw_h: f32, fonts: &cpui::FontSystem) {
    let alt = item.alt.clone();
    match &item.content {
        ViewerContent::Image(ImageContent::Gif(animation)) => {
            if let Some(frame) = animation.frames.first()
                && let Some(bitmap) = cpui_bitmap(&frame.pixels)
            {
                ui.image(&bitmap).size(draw_w, draw_h).alt(alt);
            }
        }
        ViewerContent::Image(ImageContent::Bitmap(_)) => {
            if let Some(raster) = oriented_raster(item)
                && let Some(bitmap) = cpui_bitmap(&raster)
            {
                ui.image(&bitmap).size(draw_w, draw_h).alt(alt);
            }
        }
        ViewerContent::Diagram(vector) => {
            let pad = 12.0_f32.min(draw_w / 6.0).min(draw_h / 6.0);
            let scale = if vector.width > 0.0 {
                (draw_w - pad * 2.0) / vector.width
            } else {
                1.0
            };
            let vector = Rc::clone(vector);
            let fonts = fonts.clone();
            let alt = alt.clone();
            ui.canvas(draw_w, draw_h)
                .aria_role(Role::Image)
                .aria_label(alt)
                .paint(move |p| {
                    // 图表矢量是透明底：放大查看器里铺白色圆角底（需求 6；深色遮罩下清晰可读）。
                    p.rounded(
                        cpui::Rect::new(0.0, 0.0, draw_w, draw_h),
                        8.0,
                        tokens::lightbox_diagram_bg(),
                    );
                    crate::md_base::paint_vector_asset(&mut *p, &fonts, &vector, pad, pad, scale);
                });
        }
        ViewerContent::Empty => {}
    }
}
