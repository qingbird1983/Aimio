//! 端口 trait：由 `aimio-app`（cpui 适配器）实现；核心只经这些端口测量/取媒体/取文案/绘制。

use std::fmt;
use std::path::Path;
use std::rc::Rc;

use crate::scene::{Color, FontMetrics, FontSpec, Rect, Scene};
use crate::semantic::image::{ImageOrigin, MediaRequest, MediaState};

/// 文本测量与字体度量（字体加载/回退由适配器负责；L3 折行/行宽全来自同一度量）。
pub trait TextEngine {
    fn measure(&self, text: &str, font: &FontSpec) -> f32;
    fn metrics(&self, font: &FontSpec) -> FontMetrics;
}

/// 媒体内容的不透明句柄（M2b 过渡：核心排版只持有/传递，不解释内部类型；
/// app 绘制与覆盖层按类型还原；M2c `Item → Scene` 时收口为 `DrawOp`/`AssetId`）。
#[derive(Clone)]
pub struct MediaHandle(Rc<dyn std::any::Any>);

impl MediaHandle {
    pub fn new<T: 'static>(value: Rc<T>) -> Self {
        Self(value)
    }

    pub fn downcast<T: 'static>(&self) -> Option<Rc<T>> {
        self.0.clone().downcast::<T>().ok()
    }
}

impl PartialEq for MediaHandle {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for MediaHandle {}

impl fmt::Debug for MediaHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MediaHandle")
    }
}

/// 图片加载请求：本地相对路径/绝对路径、data URL 或远程 URL。
#[derive(Clone, Copy, Debug)]
pub struct ImageRequest<'a> {
    pub url: &'a str,
    pub max_px: u32,
    pub base_path: Option<&'a Path>,
}

/// 已加载图片：自然尺寸（像素）与适配器持有的解码内容。
#[derive(Clone, Debug)]
pub struct ImageAsset {
    pub handle: MediaHandle,
    pub width: f32,
    pub height: f32,
}

/// 已排版公式盒：宽、基线上方高、基线下方深与 app 持有的公式布局结果。
#[derive(Clone, Debug)]
pub struct MathAsset {
    pub handle: MediaHandle,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
}

/// 已排版图表：画布尺寸（已乘缩放）与 app 持有的图表布局结果。
#[derive(Clone, Debug)]
pub struct DiagramAsset {
    pub handle: MediaHandle,
    pub width: f32,
    pub height: f32,
}

/// 媒体读取/解码/布局端口：图片解码/SVG/GIF/远程缓存、TeX 公式布局、Mermaid 布局由适配器
/// 实现，核心不联网、不做 IO/解码。缓存/内部可变性由适配器负责（方法取 `&self`）。
pub trait MediaProvider {
    /// 加载图片（未就绪的远程图登记需求后返回 `None`）。
    fn load_image(&self, request: &ImageRequest<'_>) -> Option<ImageAsset>;
    /// 图片加载失败提示（仅本地/data 解码失败返回原因；远程/未解析为 `None`）。
    fn image_error(&self, request: &ImageRequest<'_>) -> Option<String>;
    /// 公式盒布局（行内 `display=false` / 块级 `display=true`）；失败返回 `None`。
    fn layout_math(
        &self,
        source: &str,
        display: bool,
        size: f32,
        color: Color,
    ) -> Option<MathAsset>;
    /// Mermaid 图表布局；失败返回已本地化的错误文案。
    fn layout_mermaid(
        &self,
        source: &str,
        width: f32,
        background: Color,
        dark: bool,
    ) -> Result<DiagramAsset, String>;
}

/// 本地化端口：核心只输出文案键/参数，app 用 `aimio-i18n` 适配。
pub trait Localizer {
    fn text(&self, key: &str) -> String;

    /// 带一个参数的文案键（如 `preview-task-toggle` 的任务文本）；默认拼接便于独立测试。
    fn text_with(&self, key: &str, arg: &str) -> String {
        format!("{} {}", self.text(key), arg)
    }
}

/// 绘制端口：逐 `DrawOp`/命中/无障碍映射到 cpui 画布，不解释块类型或图片语法。
pub trait PaintBackend {
    fn paint(&mut self, scene: &Scene, viewport: Rect);
}

impl MediaRequest {
    /// 便捷构造：按图片分类轴登记一条媒体需求。
    pub fn new(
        source: &str,
        origin: ImageOrigin,
        format: crate::semantic::image::ImageFormat,
        target_px_width: Option<f32>,
    ) -> Self {
        Self {
            source: source.to_owned(),
            origin,
            format,
            target_px_width,
        }
    }
}

impl MediaState {
    /// 是否已就绪（便于适配器/测试判断）。
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready(_))
    }
}
