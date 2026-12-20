//! 缩略图静态图片层：按基座 `Item::Image` 的矩形叠加位图/GIF 首帧/SVG（不接交互）。

use cpui::Ui;
use cpui::accesskit::Role;

use super::ImageContent;

/// 在 `ui` 的当前容器坐标 `(x, y)` 处绘制一个基座图片项（无 lightbox、无动画、不拦截指针）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_static(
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
            ui.image(raster.bitmap()).size(w, h).alt(alt.to_owned());
        }
        ImageContent::Gif(animation) => {
            let Some(frame) = animation.frames.first() else {
                return;
            };
            ui.image(&frame.bitmap).size(w, h).alt(alt.to_owned());
        }
        ImageContent::Svg(doc) => {
            let system = ui.font_system().clone();
            let label = if alt.is_empty() {
                "SVG".to_owned()
            } else {
                alt.to_owned()
            };
            let w = w.max(1.0);
            let h = h.max(1.0);
            let scale = (w / doc.width.max(1.0)).min(h / doc.height.max(1.0));
            ui.canvas(w, h)
                .pointer_events_none()
                .aria_role(Role::Image)
                .aria_label(label)
                .paint(move |p| {
                    super::svg::paint(p, doc, (0.0, 0.0), scale, &system);
                });
        }
    });
}
