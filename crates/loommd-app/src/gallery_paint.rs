//! 文件夹卡的 canvas 绘制：背板 + tab、三张倾斜纸、玻璃前片。
//!
//! 参数照 quiet-md `folder_card.rs`（MIT，只学参数与形状，不搬代码）：
//! tab 高 6% 卡高、宽 40%；纸张 80% × 64%，三张倾斜 0° / 2.5° / −3°；
//! 玻璃前片上缘左高（49%）右低（54.5%），半透明白从 78% 渐变到 97%。

use gpui_kit::gpui::{
    Bounds, BoxShadow, Corners, Hsla, Path as GPath, PathBuilder, Pixels, Point, Window,
    linear_color_stop, linear_gradient, point, px, size,
};

/// 文件夹背板 / 玻璃前片的圆角与 tab 高度占比。
pub(crate) const FOLDER_RADIUS: f32 = 18.;
pub(crate) const FOLDER_TAB: f32 = 0.06;

/// 纸张姿态（后 → 前）：`(dx, top, tilt°)`。纸张数量少时只取最后几张，前纸恒不倾斜。
const PAPER_POSES: [(f32, f32, f32); 3] =
    [(-0.035, 0.115, -3.0), (0.03, 0.135, 2.5), (0.0, 0.16, 0.0)];

/// 文件夹卡底层：背板 + `papers` 张纸（0 张 = 空文件夹；最多 3 张）。
pub(crate) fn paint_folder(
    o: Point<Pixels>,
    w: f32,
    h: f32,
    papers: usize,
    colors: [Hsla; 7],
    window: &mut Window,
) {
    let [plate, paper, edge, shadow, ..] = colors;
    back_plate(o, w, h, plate, window);

    let (pw, ph) = (w * 0.8, h * 0.64);
    let papers = papers.min(PAPER_POSES.len());
    for (dx, top, tilt) in PAPER_POSES.iter().skip(PAPER_POSES.len() - papers) {
        let cx = w / 2. + dx * w;
        let cy = top * h + ph / 2.;
        let bounds = Bounds::new(
            o + point(px(cx - pw / 2.), px(cy - ph / 2.)),
            size(px(pw), px(ph)),
        );
        window.paint_drop_shadows(
            bounds,
            Corners::all(px(10.)),
            &[BoxShadow {
                color: shadow,
                offset: point(px(0.), px(3.)),
                blur_radius: px(10.),
                spread_radius: px(0.),
                inset: false,
            }],
        );
        if let Some(path) = rounded_path(o, cx, cy, pw + 1., ph + 1., 10.5, *tilt) {
            window.paint_path(path, edge);
        }
        if let Some(path) = rounded_path(o, cx, cy, pw, ph, 10., *tilt) {
            window.paint_path(path, paper);
        }
    }
}

/// 文件夹卡上层：玻璃前片（单独一次 canvas，前纸内容画在两层之间）。
pub(crate) fn paint_glass(
    o: Point<Pixels>,
    w: f32,
    h: f32,
    colors: [Hsla; 7],
    window: &mut Window,
) {
    let [_, _, edge, _, glass_top, glass_bottom, highlight] = colors;
    glass(o, w, h, glass_top, glass_bottom, edge, highlight, window);
}

/// 背板：左上角凸起的 tab + 圆角主体。
fn back_plate(o: Point<Pixels>, w: f32, h: f32, fill: Hsla, window: &mut Window) {
    let r = FOLDER_RADIUS;
    let top = FOLDER_TAB * h;
    let tab = 0.40 * w;
    let at = |x: f32, y: f32| o + point(px(x), px(y));
    let mut pb = PathBuilder::fill();
    pb.move_to(at(0., h - r));
    pb.line_to(at(0., r));
    pb.curve_to(at(r, 0.), at(0., 0.));
    pb.line_to(at(tab - 22., 0.));
    pb.cubic_bezier_to(at(tab + 14., top), at(tab - 6., 0.), at(tab - 2., top));
    pb.line_to(at(w - r, top));
    pb.curve_to(at(w, top + r), at(w, top));
    pb.line_to(at(w, h - r));
    pb.curve_to(at(w - r, h), at(w, h));
    pb.line_to(at(r, h));
    pb.curve_to(at(0., h - r), at(0., h));
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, fill);
    }
}

/// 玻璃前片：上缘左高右低的斜前缘，半透明白盖住纸张下半，顶边高光。
#[allow(clippy::too_many_arguments)]
fn glass(
    o: Point<Pixels>,
    w: f32,
    h: f32,
    top: Hsla,
    bottom: Hsla,
    edge: Hsla,
    highlight: Hsla,
    window: &mut Window,
) {
    let r = FOLDER_RADIUS;
    let (yl, yr) = (0.49 * h, 0.545 * h);
    let step = 0.44 * w;
    let at = |x: f32, y: f32| o + point(px(x), px(y));
    let build = |stroke: Option<Pixels>| -> Option<GPath> {
        let mut pb = match stroke {
            Some(width) => PathBuilder::stroke(width),
            None => PathBuilder::fill(),
        };
        pb.move_to(at(0., yl + r));
        pb.curve_to(at(r, yl), at(0., yl));
        pb.line_to(at(step - 16., yl));
        pb.cubic_bezier_to(at(step + 26., yr), at(step + 6., yl), at(step + 6., yr));
        pb.line_to(at(w - r, yr));
        pb.curve_to(at(w, yr + r), at(w, yr));
        pb.line_to(at(w, h - r));
        pb.curve_to(at(w - r, h), at(w, h));
        pb.line_to(at(r, h));
        pb.curve_to(at(0., h - r), at(0., h));
        pb.close();
        pb.build().ok()
    };
    if let Some(path) = build(None) {
        window.paint_path(
            path,
            linear_gradient(
                180.,
                linear_color_stop(top, 0.),
                linear_color_stop(bottom, 1.),
            ),
        );
    }
    if let Some(path) = build(Some(px(1.))) {
        window.paint_path(path, edge);
    }
    // 顶边高光：玻璃前沿的一条亮线。
    let mut lit = PathBuilder::stroke(px(1.5));
    lit.move_to(at(0., yl + r));
    lit.curve_to(at(r, yl), at(0., yl));
    lit.line_to(at(step - 16., yl));
    lit.cubic_bezier_to(at(step + 26., yr), at(step + 6., yl), at(step + 6., yr));
    if let Ok(path) = lit.build() {
        window.paint_path(path, highlight);
    }
}

/// 以 (cx, cy) 为中心、按 `tilt` 度旋转的圆角矩形。
fn rounded_path(
    o: Point<Pixels>,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    r: f32,
    tilt: f32,
) -> Option<GPath> {
    let (sin, cos) = tilt.to_radians().sin_cos();
    let r = r.min(w / 2.).min(h / 2.);
    let mut pb = PathBuilder::fill();
    let mut first = true;
    for (ox, oy, start) in [
        (w / 2. - r, -h / 2. + r, -90f32),
        (w / 2. - r, h / 2. - r, 0.),
        (-w / 2. + r, h / 2. - r, 90.),
        (-w / 2. + r, -h / 2. + r, 180.),
    ] {
        for i in 0..=6 {
            let angle = (start + 15. * i as f32).to_radians();
            let (x, y) = (ox + r * angle.cos(), oy + r * angle.sin());
            let p = o + point(px(cx + x * cos - y * sin), px(cy + x * sin + y * cos));
            if first {
                pb.move_to(p);
                first = false;
            } else {
                pb.line_to(p);
            }
        }
    }
    pb.close();
    pb.build().ok()
}
