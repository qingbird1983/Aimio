//! 图片只读查看器页（Phase-28）：适应窗口、缩放、平移、GIF 播放与状态栏。
//!
//! 几何纯函数在 `aimio_markdown::media::image::viewer`；绘制复用 `cpui_bitmap` + `ui.image`。

use std::rc::Rc;

use aimio_i18n::t;
use aimio_markdown::media::image::ImageContent;
use aimio_markdown::media::image::viewer as geo;
use cpui::{CursorIcon, Shortcut, Sizing, Ui};

use super::{ViewerState, render_error};
use crate::app::App;
use crate::md_base::cpui_bitmap;
use crate::workspace::status_bar::HEIGHT as STATUS_HEIGHT;

enum ImageMode {
    Loading,
    Failed(aimio_workspace::ViewerError),
    Image(Rc<ImageContent>),
    Other,
}

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let mode = match app.viewer.as_ref().map(|viewer| &viewer.state) {
        None | Some(ViewerState::Loading) => ImageMode::Loading,
        Some(ViewerState::Failed(error)) => ImageMode::Failed(error.clone()),
        Some(ViewerState::Image { content, .. }) => ImageMode::Image(Rc::clone(content)),
        Some(ViewerState::Text) => ImageMode::Other,
    };
    let content = match mode {
        ImageMode::Loading => {
            crate::workspace::panes::render_document_skeleton(ui);
            return;
        }
        ImageMode::Failed(error) => {
            render_error(app, ui, &error);
            return;
        }
        ImageMode::Image(content) => content,
        ImageMode::Other => return,
    };
    let (img_w, img_h) = content.size();
    // GIF 帧推进（reduce_motion / 单帧停在首帧，不排重绘）。
    let gif_frame = match &*content {
        ImageContent::Gif(animation) => {
            let now = ui.elapsed().as_secs_f64();
            let (index, wait) = app.gifs.advance(
                animation,
                Rc::as_ptr(animation) as usize,
                now,
                app.config.reduce_motion,
            );
            if let Some(wait) = wait {
                ui.request_repaint_after(wait);
            }
            index
        }
        ImageContent::Bitmap(_) => 0,
    };
    let (bg, muted, size) = {
        let theme = ui.theme();
        (theme.background, theme.muted_foreground, theme.font_size_sm)
    };
    let Some(viewer) = app.viewer.as_mut() else {
        return;
    };
    let ViewerState::Image {
        scale,
        fit,
        pan,
        drag,
        last_click,
        ..
    } = &mut viewer.state
    else {
        return;
    };
    ui.column().w_fill().h_fill().children(|ui| {
        let area_w = ui.available_width().max(1.0);
        let area_h =
            (ui.window_size().1 - crate::shell::title_bar::BAR_HEIGHT - STATUS_HEIGHT).max(1.0);
        // 初始 / 视口变化（用户未手动缩放时）保持适应窗口。
        let fit_now = geo::fit_scale((img_w, img_h), (area_w, area_h));
        if *scale <= 0.0 || (*scale - *fit).abs() < 1e-4 {
            *scale = fit_now;
        }
        *fit = fit_now;
        let mut reset_view = false;
        let ((), _) = ui
            .column()
            .w_fill()
            .h(area_h)
            .bg(bg)
            .children_with_response(|ui| {
                // 命中层铺满视口：滚轮缩放、双击复位、按住拖动平移都落在它上面；
                // 图片元素后声明绘制在其上（装饰，不抢命中和拖动）。
                let hit = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {});
                let rect = hit.rect();
                let pointer_rel = ui
                    .pointer()
                    .map(|(px, py)| (px - rect.x - rect.w / 2.0, py - rect.y - rect.h / 2.0))
                    .unwrap_or((0.0, 0.0));
                // 滚轮按指针是否在视口内判定（不依赖上一帧 hover 状态，单帧即生效）。
                let in_area = ui.pointer().is_some_and(|(px, py)| {
                    px >= rect.x && px <= rect.x + rect.w && py >= rect.y && py <= rect.y + rect.h
                });
                if in_area && ui.input().scroll != 0.0 {
                    let next = geo::wheel_scale(*scale, ui.input().scroll);
                    *pan = geo::zoom_around(*scale, *pan, pointer_rel, next);
                    *scale = next;
                }
                // 键盘：+/- 缩放（10%~800%），0 或 Ctrl+0 恢复适应窗口。
                let typed = ui.input().text.clone();
                if ui.shortcut_pressed(Shortcut::command('0')) || typed.contains('0') {
                    reset_view = true;
                } else if typed.contains('+') || typed.contains('=') {
                    let next = geo::clamp_scale(*scale * 1.25);
                    *pan = geo::zoom_around(*scale, *pan, pointer_rel, next);
                    *scale = next;
                } else if typed.contains('-') {
                    let next = geo::clamp_scale(*scale / 1.25);
                    *pan = geo::zoom_around(*scale, *pan, pointer_rel, next);
                    *scale = next;
                }
                // 按下：同点短时按两次 = 双击复位；否则开始拖动平移（整页视口内按下即可拖）。
                if ui.input().pressed
                    && in_area
                    && let Some(pointer) = ui.pointer()
                {
                    let now = ui.elapsed().as_secs_f64();
                    let double = last_click.is_some_and(|(x, y, at)| {
                        now - at <= 0.4
                            && (pointer.0 - x).abs() <= 6.0
                            && (pointer.1 - y).abs() <= 6.0
                    });
                    if double {
                        reset_view = true;
                        *last_click = None;
                        *drag = None;
                    } else {
                        *last_click = Some((pointer.0, pointer.1, now));
                        if drag.is_none() {
                            *drag = Some((pointer, *pan));
                        }
                    }
                }
                if !ui.input().down {
                    *drag = None;
                }
                if let Some((start_pointer, start_pan)) = *drag
                    && let Some(pointer) = ui.pointer()
                {
                    let raw = (
                        start_pan.0 + pointer.0 - start_pointer.0,
                        start_pan.1 + pointer.1 - start_pointer.1,
                    );
                    *pan = geo::clamp_pan(raw, (img_w, img_h), (area_w, area_h), *scale);
                } else {
                    *pan = geo::clamp_pan(*pan, (img_w, img_h), (area_w, area_h), *scale);
                }
                let (x, y, w, h) = geo::image_rect((img_w, img_h), (area_w, area_h), *scale, *pan);
                ui.column()
                    .absolute()
                    .left(x)
                    .top(y)
                    .w(w)
                    .h(h)
                    .children(|ui| draw_image(ui, &content, gif_frame, w, h));
                if in_area {
                    ui.set_cursor(if ui.input().down {
                        CursorIcon::Grabbing
                    } else {
                        CursorIcon::Grab
                    });
                }
            });
        if reset_view {
            *scale = fit_now;
            *pan = (0.0, 0.0);
        }
        let pct = (*scale * 100.0).round() as i32;
        let status = format!(
            "{} · {}",
            t!("viewer-readonly"),
            t!(
                "viewer-image-status",
                w = img_w.round() as u32,
                h = img_h.round() as u32,
                zoom = pct
            )
        );
        ui.row()
            .w_fill()
            .h(STATUS_HEIGHT)
            .items_center()
            .justify_end()
            .px(12.)
            .children(|ui| {
                ui.text(status).text_size(size - 1.).text_color(muted);
            });
    });
}

fn draw_image(ui: &mut Ui<'_>, content: &ImageContent, gif_frame: usize, w: f32, h: f32) {
    match content {
        ImageContent::Bitmap(raster) => {
            if let Some(bitmap) = cpui_bitmap(raster) {
                let _ = ui.image(&bitmap).size(w, h);
            }
        }
        ImageContent::Gif(animation) => {
            if let Some(frame) = animation.frames.get(gif_frame)
                && let Some(bitmap) = cpui_bitmap(&frame.pixels)
            {
                let _ = ui.image(&bitmap).size(w, h);
            }
        }
    }
}
