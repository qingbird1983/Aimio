//! app `PaintBackend` 适配：把核心 `Scene` 的 `DrawOp` 映射到 cpui 画布 / 位图元素。
//!
//! 非媒体原语在单一主画布 `Painter` 上逐项绘制；图片/GIF/SVG 元素按场景资产表统一
//! 定位绘制（含圆角裁剪/阴影/静态首帧/GIF 推进），覆盖层不再按块或图片类型二次绘制。

use aimio_markdown::ports::PaintBackend;
use aimio_markdown::scene::{
    A11yRole, AssetId, BorderSpec, Color as CoreColor, Corners as CoreCorners, DiagramOp, DrawOp,
    FontSpec, IconName as CoreIcon, ImageOp, MathOp, PathCommand, Rect as CoreRect, Scene, TextOp,
    VectorOp,
};
use cpui::accesskit::Role;
use cpui::{FontSystem, LineCap, LineJoin, Painter, Path, Rect, StrokeStyle, Ui};

use crate::preview::document_theme::to_cpui;
use crate::preview::lightbox::Lightbox;
use crate::preview::math::MathBox;
use crate::preview::md_image::ImageContent;
use crate::preview::md_image::gif::GifPlayer;
use crate::preview::mermaid::DiagramLayout;

use super::adapters::cpui_font;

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
        let Some(handle) = scene.asset(op.asset).cloned() else {
            return;
        };
        let Some(content) = handle.downcast::<ImageContent>() else {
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
        self.ui
            .column()
            .absolute()
            .left(x)
            .top(y)
            .w(w.max(1.0))
            .h(h.max(1.0))
            .rounded(radius)
            .overflow_hidden()
            .shadow(10.0 * z, 2.0 * z, shadow)
            .children(|ui| match &*content {
                ImageContent::Bitmap(raster) => {
                    let _ = ui.image(raster.bitmap()).size(w, h);
                }
                ImageContent::Gif(animation) => {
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
                    if let Some(frame) = animation.frames.get(index) {
                        let _ = ui.image(&frame.bitmap).size(w, h);
                    }
                }
                ImageContent::Svg(doc) => {
                    let system = ui.font_system().clone();
                    let scale = (w / doc.width.max(1.0)).min(h / doc.height.max(1.0));
                    ui.canvas(w.max(1.0), h.max(1.0))
                        .pointer_events_none()
                        .paint(move |p| {
                            crate::preview::md_image::svg::paint(
                                p,
                                doc,
                                (0.0, 0.0),
                                scale,
                                &system,
                            );
                        });
                }
            });
    }

    fn paint_images(&mut self, scene: &Scene) {
        for op in &scene.ops {
            paint_image_ops(self, scene, std::slice::from_ref(op));
        }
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
    let Some(handle) = scene.asset(asset) else {
        return;
    };
    let Some(content) = handle.downcast::<ImageContent>() else {
        return;
    };
    lightbox.open((*content).clone(), alt.to_owned(), source);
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
            DrawOp::Math(math) => paint_math(p, fonts, scene, math),
            DrawOp::Diagram(diagram) => paint_diagram(p, fonts, scene, diagram),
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

fn paint_math(p: &mut Painter<'_>, fonts: &FontSystem, scene: &Scene, op: &MathOp) {
    let Some(handle) = scene.asset(op.asset) else {
        return;
    };
    let Some(math) = handle.downcast::<MathBox>() else {
        return;
    };
    crate::preview::math::draw_box(p, &math, op.x, op.baseline, fonts);
}

fn paint_diagram(p: &mut Painter<'_>, fonts: &FontSystem, scene: &Scene, op: &DiagramOp) {
    let Some(handle) = scene.asset(op.asset) else {
        return;
    };
    let Some(layout) = handle.downcast::<DiagramLayout>() else {
        return;
    };
    crate::preview::mermaid::draw_layout_at(p, &layout, op.rect.x, op.rect.y, fonts);
}
