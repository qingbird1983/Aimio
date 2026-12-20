//! 阅读页基座覆盖层图片层（Phase-12 M2b 自 `overlay.rs` 拆出守单文件 600 行上限）：
//! 按基座 `Item::Image` 的矩形绘制位图 / GIF 帧 / SVG，点击打开 lightbox。

use cpui::accesskit::Role;
use cpui::{CursorIcon, Ui};

use crate::preview::lightbox::Lightbox;
use crate::preview::md_image::gif::GifPlayer;
use crate::preview::md_image::{ImageContent, Raster};

/// 绘制一个 `Item::Image`（位图 / GIF 帧 / SVG），点击打开 lightbox。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_image(
    ui: &mut Ui<'_>,
    content: &ImageContent,
    alt: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    shadow: cpui::Color,
    z: f32,
    source: Option<std::path::PathBuf>,
    lightbox: &mut Lightbox,
    gifs: &mut GifPlayer,
) {
    let cell = ui
        .column()
        .absolute()
        .left(x)
        .top(y)
        .w(w.max(1.0))
        .h(h.max(1.0))
        .rounded(radius)
        .overflow_hidden()
        .shadow(10.0 * z, 2.0 * z, shadow);
    cell.children(|ui| match content {
        ImageContent::Bitmap(raster) => {
            let response = ui
                .image(raster.bitmap())
                .size(w, h)
                .alt(alt.to_owned())
                .response();
            if response.clicked() {
                lightbox.open(content.clone(), alt.to_owned(), source.clone());
            }
            if response.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
        ImageContent::Gif(animation) => {
            let key = std::rc::Rc::as_ptr(animation) as *const () as usize;
            let now = ui.elapsed().as_secs_f64();
            let reduce = ui.theme().motion <= 0.0;
            let (index, wait) = gifs.advance(animation, key, now, reduce);
            let bitmap = animation
                .frames
                .get(index)
                .map_or(&animation.frames[0].bitmap, |frame| &frame.bitmap);
            let response = ui.image(bitmap).size(w, h).alt(alt.to_owned()).response();
            if let Some(wait) = wait {
                ui.request_repaint_after(wait);
            }
            if response.clicked() {
                let open = ImageContent::Bitmap(Raster::from_parts(
                    bitmap.clone(),
                    (animation.width, animation.height),
                ));
                lightbox.open(open, alt.to_owned(), None);
            }
            if response.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
        ImageContent::Svg(doc) => {
            let system = ui.font_system().clone();
            let label = if alt.is_empty() {
                "SVG".to_owned()
            } else {
                alt.to_owned()
            };
            let open = content.clone();
            let open_alt = alt.to_owned();
            let response = ui
                .canvas(w.max(1.0), h.max(1.0))
                .aria_role(Role::Image)
                .aria_label(label)
                .paint(move |p| {
                    let scale = (w / doc.width.max(1.0)).min(h / doc.height.max(1.0));
                    crate::preview::md_image::svg::paint(p, doc, (0.0, 0.0), scale, &system);
                });
            if response.clicked() {
                lightbox.open(open, open_alt, None);
            }
            if response.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
    });
}
