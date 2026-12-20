//! 端口 trait：由 `aimio-app`（cpui 适配器）实现；核心只经这些端口测量/取媒体/取文案/绘制。

use crate::scene::{FontMetrics, FontSpec, Rect, Scene};
use crate::semantic::image::{ImageOrigin, MediaRequest, MediaState};

/// 文本测量与字体度量（字体加载/回退由适配器负责；L3 折行/行宽全来自同一度量）。
pub trait TextEngine {
    fn measure(&self, text: &str, font: &FontSpec) -> f32;
    fn metrics(&self, font: &FontSpec) -> FontMetrics;
}

/// 媒体读取/解码端口：本地/data/远程缓存、SVG/GIF/位图解码由适配器实现，核心不联网。
pub trait MediaProvider {
    fn resolve(&mut self, request: &MediaRequest) -> MediaState;
}

/// 本地化端口：核心只输出文案键/参数，app 用 `aimio-i18n` 适配。
pub trait Localizer {
    fn text(&self, key: &str) -> String;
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
