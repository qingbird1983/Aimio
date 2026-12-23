//! app `PaintBackend` 适配：把核心 `Scene` 的 `DrawOp` 映射到 cpui 画布 / 位图元素。
//!
//! 非媒体原语在单一主画布 `Painter` 上逐项绘制；公式/Mermaid/图片从核心类型化场景资产
//! （`SceneAsset`）还原绘制（含圆角裁剪/阴影/静态首帧/GIF 推进），覆盖层不再按块或
//! 图片类型二次绘制。引擎布局/解析/解码全部在 `aimio-markdown::media`。

use aimio_markdown::media::image::ImageContent;
use aimio_markdown::media::image::gif::GifPlayer;
use aimio_markdown::media::math::MathBox;
use aimio_markdown::ports::PaintBackend;
use aimio_markdown::scene::{
    A11yRole, AssetId, BorderSpec, Color as CoreColor, Corners as CoreCorners, DrawOp, FontSpec,
    IconName as CoreIcon, ImageOp, PathCommand, Rect as CoreRect, Scene, SceneAsset, TextOp,
    VectorAsset, VectorItem, VectorOp,
};
use cpui::accesskit::Role;
use cpui::{FontSystem, LineCap, LineJoin, Painter, Path, Rect, StrokeStyle, Ui};

use crate::preview::document_theme::to_cpui;
use crate::preview::lightbox::Lightbox;

use super::adapters::{cpui_bitmap, cpui_font};

/// app 绘制适配配置（画布尺寸、内容原点偏移、阴影缩放、静态模式与 GIF 播放器）。
pub(crate) struct PaintConfig<'a> {
    pub(crate) width: f32,
    pub(crate) height: f32,
    /// 绝对定位媒体元素相对当前父容器的偏移（阅读页 `(0, page_top)`；缩略图 `(margin, top)`）。
    pub(crate) offset: (f32, f32),
    /// 排版缩放因子（图片阴影/圆角随字号缩放）。
    pub(crate) z: f32,
    pub(crate) shadow: cpui::Color,
    /// 静态缩略模式：图片/GIF 取首帧、不推进动画、不请求重绘。
    pub(crate) still: bool,
    /// 主画布不拦截指针（缩略卡片点击落到卡片本身）。
    pub(crate) passive: bool,
    pub(crate) gifs: Option<&'a mut GifPlayer>,
}

/// cpui `PaintBackend` 实现：`paint(scene)` 先画主画布（非媒体原语），再叠加媒体元素。
pub(crate) struct CpuiPaint<'a, 'b> {
    ui: &'a mut Ui<'b>,
    fonts: &'a FontSystem,
    config: PaintConfig<'a>,
    canvas: Option<cpui::Response>,
}

impl<'a, 'b> CpuiPaint<'a, 'b> {
    pub(crate) fn new(ui: &'a mut Ui<'b>, fonts: &'a FontSystem, config: PaintConfig<'a>) -> Self {
        Self {
            ui,
            fonts,
            config,
            canvas: None,
        }
    }

    /// 取回主画布响应（交互覆盖层复用点击/滚动命中）。
    pub(crate) fn into_response(self) -> Option<cpui::Response> {
        self.canvas
    }

    fn paint_image(&mut self, scene: &Scene, op: &ImageOp) {
        let Some(asset) = scene.asset(op.asset) else {
            return;
        };
        let x = self.config.offset.0 + op.rect.x;
        let y = self.config.offset.1 + op.rect.y;
        let w = op.rect.width;
        let h = op.rect.height;
        let radius = op.radius;
        let shadow = self.config.shadow;
        let z = self.config.z;
        let still = self.config.still;
        let gifs = self.config.gifs.as_deref_mut();
        let pad = IMAGE_SHADOW_PAD * z;
        self.ui
            .column()
            .absolute()
            .left(x)
            .top(y)
            .w(w.max(1.0))
            .h(h.max(1.0))
            .children(|ui| {
                // 图片阴影自绘圆角层：cpui 元素 shadow 会在圆角四角留下方形残影。
                if shadow.a > 0.0 {
                    ui.column()
                        .absolute()
                        .left(-pad)
                        .top(-pad)
                        .w(w + pad * 2.0)
                        .h(h + pad * 2.0)
                        .children(|ui| {
                            ui.canvas(w + pad * 2.0, h + pad * 2.0)
                                .pointer_events_none()
                                .paint(move |p| {
                                    paint_image_shadow(
                                        p,
                                        Rect::new(pad, pad, w, h),
                                        radius,
                                        shadow,
                                        z,
                                    );
                                });
                        });
                }
                ui.column()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(w.max(1.0))
                    .h(h.max(1.0))
                    .rounded(radius)
                    .overflow_hidden()
                    .children(|ui| match asset {
                        SceneAsset::Raster(raster) => {
                            if let Some(bitmap) = cpui_bitmap(raster) {
                                let _ = ui.image(&bitmap).size(w, h);
                            }
                        }
                        SceneAsset::Gif(animation) => {
                            let index = if still {
                                0
                            } else {
                                let key = std::rc::Rc::as_ptr(animation) as *const () as usize;
                                let now = ui.elapsed().as_secs_f64();
                                let reduce = ui.theme().motion <= 0.0;
                                let (index, wait) = match gifs {
                                    Some(player) => player.advance(animation, key, now, reduce),
                                    None => (0, None),
                                };
                                if let Some(wait) = wait {
                                    ui.request_repaint_after(wait);
                                }
                                index
                            };
                            if let Some(frame) = animation.frames.get(index)
                                && let Some(bitmap) = cpui_bitmap(&frame.pixels)
                            {
                                let _ = ui.image(&bitmap).size(w, h);
                            }
                        }
                        SceneAsset::Svg(doc) => {
                            let system = ui.font_system().clone();
                            let scale = (w / doc.width.max(1.0)).min(h / doc.height.max(1.0));
                            let doc = doc.clone();
                            ui.canvas(w.max(1.0), h.max(1.0))
                                .pointer_events_none()
                                .paint(move |p| {
                                    crate::preview::svg_paint::paint(
                                        p,
                                        &doc,
                                        (0.0, 0.0),
                                        scale,
                                        &system,
                                    );
                                });
                        }
                        SceneAsset::Vector(_) => {}
                    });
            });
    }

    fn paint_images(&mut self, scene: &Scene) {
        for op in &scene.ops {
            paint_image_ops(self, scene, std::slice::from_ref(op));
        }
    }
}

/// 图片自绘阴影层相对图片的外扩余量(含 grow 3 + 下移 2 的余量,×z)。
const IMAGE_SHADOW_PAD: f32 = 6.0;
/// 图片自绘阴影下移与两层扩散(与目录浮层同一口径,随 z 缩放)。
const IMAGE_SHADOW_DROP: f32 = 2.0;
const IMAGE_SHADOW_LAYERS: [(f32, f32); 2] = [(3.0, 0.28), (1.0, 0.42)];

fn paint_image_shadow(p: &mut Painter<'_>, image: Rect, radius: f32, shadow: cpui::Color, z: f32) {
    let drop = IMAGE_SHADOW_DROP * z;
    for (grow, weight) in IMAGE_SHADOW_LAYERS {
        let grow = grow * z;
        p.rounded(
            Rect::new(
                image.x - grow,
                image.y + drop - grow,
                image.w + grow * 2.0,
                image.h + grow * 2.0,
            ),
            radius + grow,
            shadow.alpha(shadow.a * weight),
        );
    }
}

fn paint_image_ops(painter: &mut CpuiPaint<'_, '_>, scene: &Scene, ops: &[DrawOp]) {
    for op in ops {
        match op {
            DrawOp::Image(image) => painter.paint_image(scene, image),
            DrawOp::Clip { ops, .. } => paint_image_ops(painter, scene, ops),
            _ => {}
        }
    }
}

impl PaintBackend for CpuiPaint<'_, '_> {
    fn paint(&mut self, scene: &Scene, _viewport: CoreRect) {
        let fonts = self.fonts;
        let width = self.config.width;
        let height = self.config.height;
        let canvas = self.ui.canvas(width, height);
        let canvas = if self.config.passive {
            canvas.pointer_events_none()
        } else {
            canvas
        };
        let response = canvas.paint(move |p| paint_ops(p, fonts, scene));
        self.canvas = Some(response);
        self.paint_images(scene);
    }
}

fn cpui_rect(rect: &CoreRect) -> Rect {
    Rect::new(rect.x, rect.y, rect.width, rect.height)
}

fn cpui_color(color: CoreColor) -> cpui::Color {
    to_cpui(color)
}

fn cpui_corners(corners: &CoreCorners) -> cpui::Corners {
    cpui::Corners {
        top_left: corners.top_left,
        top_right: corners.top_right,
        bottom_right: corners.bottom_right,
        bottom_left: corners.bottom_left,
    }
}

fn cpui_icon(name: CoreIcon) -> cpui::IconName {
    match name {
        CoreIcon::ChevronDown => cpui::IconName::ChevronDown,
        CoreIcon::ChevronRight => cpui::IconName::ChevronRight,
        CoreIcon::ChevronUp => cpui::IconName::ChevronUp,
        CoreIcon::Check => cpui::IconName::Check,
        CoreIcon::Copy => cpui::IconName::Copy,
        CoreIcon::ArrowLeftRight => cpui::IconName::ArrowLeftRight,
        CoreIcon::Text => cpui::IconName::Text,
        CoreIcon::Info => cpui::IconName::Info,
        CoreIcon::Lightbulb => cpui::IconName::Lightbulb,
        CoreIcon::Alert => cpui::IconName::Alert,
        CoreIcon::Warning => cpui::IconName::Warning,
        CoreIcon::Stop => cpui::IconName::Stop,
    }
}

/// 字形自身基线偏移（题注/基线换算；与核心 `baseline_in` 同口径）。
fn font_box(fonts: &FontSystem, font: &FontSpec) -> (f32, f32) {
    let metrics = fonts.metrics(cpui_font(font));
    let own = match metrics.cap_height > 0.0 {
        true => (metrics.ascent + metrics.descent + metrics.cap_height) / 2.0,
        false => metrics.ascent,
    };
    (own, metrics.x_height)
}

/// 核心场景 → 核心 `AccessKit` 角色映射（覆盖层/缩略图声明无障碍节点）。
pub(crate) fn a11y_role(role: A11yRole) -> Role {
    match role {
        A11yRole::Label => Role::Label,
        A11yRole::Heading => Role::Heading,
        A11yRole::Image => Role::Image,
        A11yRole::Button => Role::Button,
        A11yRole::Link => Role::Link,
        A11yRole::Checkbox => Role::CheckBox,
        A11yRole::List => Role::List,
        A11yRole::ListItem => Role::ListItem,
        A11yRole::Table => Role::Table,
        A11yRole::Cell => Role::Cell,
        A11yRole::Code => Role::Code,
    }
}

/// 从场景资产表还原图片内容并打开 lightbox（交互覆盖层只转发点击）。
pub(crate) fn open_image_lightbox(
    scene: &Scene,
    asset: AssetId,
    alt: &str,
    source: Option<std::path::PathBuf>,
    lightbox: &mut Lightbox,
) {
    let content = match scene.asset(asset) {
        Some(SceneAsset::Raster(raster)) => ImageContent::Bitmap(raster.clone()),
        Some(SceneAsset::Gif(animation)) => ImageContent::Gif(animation.clone()),
        Some(SceneAsset::Svg(doc)) => ImageContent::Svg(doc.clone()),
        _ => return,
    };
    lightbox.open(content, alt.to_owned(), source);
}

/// 绘制场景中非媒体 `DrawOp`（测试/主画布闭包共用；图片由 `CpuiPaint` 元素层绘制）。
pub(crate) fn paint_ops(p: &mut Painter<'_>, fonts: &FontSystem, scene: &Scene) {
    paint_ops_list(p, fonts, scene, &scene.ops);
}

/// 仅叠加场景媒体元素（图片/GIF/SVG）：编辑页主画布自建（带 IME/无障碍/覆盖层）时
/// 与阅读页共用同一元素绘制口径，保证图片/网络图片/徽标与预览一比一。
pub(crate) fn paint_media<'a, 'b>(
    ui: &'a mut Ui<'b>,
    fonts: &'a FontSystem,
    scene: &Scene,
    config: PaintConfig<'a>,
) {
    let mut painter = CpuiPaint::new(ui, fonts, config);
    painter.paint_images(scene);
}

fn paint_ops_list(p: &mut Painter<'_>, fonts: &FontSystem, scene: &Scene, ops: &[DrawOp]) {
    for op in ops {
        match op {
            DrawOp::Text(text) => paint_text(p, fonts, text),
            DrawOp::Rect(rect) => paint_rect(p, rect),
            DrawOp::Circle(circle) => {
                p.circle(
                    (circle.center.x, circle.center.y),
                    circle.radius,
                    circle.width,
                    cpui_color(circle.color),
                );
            }
            DrawOp::Vector(vector) => paint_vector(p, vector),
            DrawOp::Icon(icon) => {
                let abs = cpui_rect(&icon.rect);
                let color = cpui_color(icon.color);
                if icon.native {
                    p.icon(cpui_icon(icon.name), abs, color);
                } else {
                    crate::ui::icons::paint_doc(p, cpui_icon(icon.name), abs, color, 1.0);
                }
            }
            DrawOp::Math(math) => {
                paint_vector_op(p, fonts, scene, math.asset, math.x, math.baseline, true)
            }
            DrawOp::Diagram(diagram) => paint_vector_op(
                p,
                fonts,
                scene,
                diagram.asset,
                diagram.rect.x,
                diagram.rect.y,
                false,
            ),
            // 位图/GIF/SVG 元素由 `CpuiPaint::paint_images` 统一声明。
            DrawOp::Image(_) => {}
            DrawOp::Clip { ops, .. } => paint_ops_list(p, fonts, scene, ops),
        }
    }
}

fn paint_text(p: &mut Painter<'_>, fonts: &FontSystem, text: &TextOp) {
    let (own, _) = font_box(fonts, &text.font);
    p.text(
        cpui_font(&text.font),
        (text.rect.x, text.baseline - own),
        &text.text,
        cpui_color(text.color),
    );
}

fn paint_rect(p: &mut Painter<'_>, op: &aimio_markdown::scene::RectOp) {
    if let Some(fill) = op.fill {
        let rect = cpui_rect(&op.rect);
        if op.corners.max() <= 0.0 {
            p.rect(rect, cpui_color(fill));
        } else {
            p.rounded(rect, cpui_corners(&op.corners), cpui_color(fill));
        }
    }
    if let Some(border) = op.border {
        let mut path = Path::new();
        path.rounded_rect(cpui_rect(&op.rect), cpui_corners(&op.corners));
        let style = border_style(&border);
        p.stroke_path(&path, style, cpui_color(border.color));
    }
}

fn border_style(border: &BorderSpec) -> StrokeStyle<'static> {
    let style = StrokeStyle::new(border.width);
    if border.round {
        style.cap(LineCap::Round).join(LineJoin::Round)
    } else {
        style
    }
}

fn paint_vector(p: &mut Painter<'_>, op: &VectorOp) {
    let mut path = Path::new();
    for command in &op.commands {
        match command {
            PathCommand::MoveTo(point) => {
                path.move_to(point.x, point.y);
            }
            PathCommand::LineTo(point) => {
                path.line_to(point.x, point.y);
            }
            PathCommand::CubicTo(a, b, c) => {
                path.cubic_to(a.x, a.y, b.x, b.y, c.x, c.y);
            }
            PathCommand::Close => {
                path.close();
            }
        }
    }
    if let Some(fill) = op.fill {
        p.fill_path(&path, cpui::FillRule::NonZero, cpui_color(fill));
    }
    if let Some(stroke) = op.stroke {
        p.stroke_path(&path, border_style(&stroke), cpui_color(stroke.color));
    }
}

fn unit(a: (f32, f32), b: (f32, f32)) -> (f32, (f32, f32)) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        (0.0, (0.0, 0.0))
    } else {
        (len, (dx / len, dy / len))
    }
}

/// 场景矢量资产绘制（按 `AssetId` 取核心 `VectorAsset`；`by_baseline` 时 `origin_y` 是基线）。
fn paint_vector_op(
    p: &mut Painter<'_>,
    fonts: &FontSystem,
    scene: &Scene,
    asset: AssetId,
    origin_x: f32,
    origin_y: f32,
    by_baseline: bool,
) {
    let Some(SceneAsset::Vector(asset)) = scene.asset(asset) else {
        return;
    };
    let origin_y = if by_baseline {
        origin_y - asset.baseline
    } else {
        origin_y
    };
    paint_vector_asset(p, fonts, asset, origin_x, origin_y);
}

/// 通用 `VectorAsset` 图元绘制（公式/Mermaid/SVG 统一口径；坐标相对资产左上）。
pub(crate) fn paint_vector_asset(
    p: &mut Painter<'_>,
    fonts: &FontSystem,
    asset: &VectorAsset,
    origin_x: f32,
    origin_y: f32,
) {
    for item in &asset.ops {
        match item {
            VectorItem::Fill {
                rect,
                radius,
                color,
            } => {
                p.rounded(
                    Rect::new(
                        origin_x + rect.x,
                        origin_y + rect.y,
                        rect.width,
                        rect.height,
                    ),
                    *radius,
                    cpui_color(*color),
                );
            }
            VectorItem::Outline {
                rect,
                radius,
                width,
                color,
            } => {
                let mut path = Path::new();
                path.rounded_rect(
                    Rect::new(
                        origin_x + rect.x,
                        origin_y + rect.y,
                        rect.width,
                        rect.height,
                    ),
                    *radius,
                );
                p.stroke_path(&path, StrokeStyle::new(*width), cpui_color(*color));
            }
            VectorItem::Polygon { points, color } => {
                if points.len() < 3 {
                    continue;
                }
                let mut path = Path::new();
                path.move_to(origin_x + points[0].x, origin_y + points[0].y);
                for point in &points[1..] {
                    path.line_to(origin_x + point.x, origin_y + point.y);
                }
                path.close();
                p.fill_path(&path, cpui::FillRule::NonZero, cpui_color(*color));
            }
            VectorItem::Lines {
                lines,
                width,
                color,
            } => {
                if lines.is_empty() {
                    continue;
                }
                let mut path = Path::new();
                for (a, b) in lines {
                    path.move_to(origin_x + a.x, origin_y + a.y)
                        .line_to(origin_x + b.x, origin_y + b.y);
                }
                p.stroke_path(&path, StrokeStyle::new(*width), cpui_color(*color));
            }
            VectorItem::Polyline {
                points,
                radius,
                width,
                color,
                dash,
            } => {
                if points.len() < 2 {
                    continue;
                }
                let mut path = Path::new();
                path.move_to(origin_x + points[0].x, origin_y + points[0].y);
                for i in 1..points.len() - 1 {
                    let (prev, cur, next) = (points[i - 1], points[i], points[i + 1]);
                    let (d1, u1) = unit((prev.x, prev.y), (cur.x, cur.y));
                    let (d2, u2) = unit((cur.x, cur.y), (next.x, next.y));
                    if d1 >= 2.0 && d2 >= 2.0 && *radius > 0.0 {
                        let r = radius.min(d1.min(d2) * 0.35);
                        path.line_to(origin_x + (cur.x - u1.0 * r), origin_y + (cur.y - u1.1 * r));
                        path.quad_to(
                            origin_x + cur.x,
                            origin_y + cur.y,
                            origin_x + (cur.x + u2.0 * r),
                            origin_y + (cur.y + u2.1 * r),
                        );
                    } else {
                        path.line_to(origin_x + cur.x, origin_y + cur.y);
                    }
                }
                let last = points[points.len() - 1];
                path.line_to(origin_x + last.x, origin_y + last.y);
                let stroke = StrokeStyle::new(*width);
                match dash {
                    Some((d, g)) => {
                        let dashes = [*d, *g];
                        p.stroke_path(&path, stroke.dash(&dashes, 0.0), cpui_color(*color));
                    }
                    None => p.stroke_path(&path, stroke, cpui_color(*color)),
                }
            }
            VectorItem::Text {
                x,
                baseline,
                text,
                font,
                color,
            } => {
                let font = cpui_font(font);
                let ascent = fonts.metrics(font).ascent;
                p.text(
                    font,
                    (origin_x + x, origin_y + baseline - ascent),
                    text.as_str(),
                    cpui_color(*color),
                );
            }
        }
    }
}

/// 绘制核心公式盒（左端 `origin_x`、基线 `baseline_y`）；供场景绘制与编辑页行内公式预览复用。
pub(crate) fn paint_math_box(
    p: &mut Painter<'_>,
    math: &MathBox,
    origin_x: f32,
    baseline_y: f32,
    fonts: &FontSystem,
) {
    let asset = aimio_markdown::media::math::to_vector_asset(math);
    paint_vector_asset(p, fonts, &asset, origin_x, baseline_y - asset.baseline);
}
