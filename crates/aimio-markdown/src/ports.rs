//! 端口 trait（Phase-18 收窄）：核心只经四个端口接触平台能力——
//! `TextEngine`（字体度量）、`RasterCodec`（位图字节解码）、`Localizer`（文案）、
//! `PaintBackend`（场景绘制）。其它媒体引擎/缓存/状态机均在 `media` 核心内。

use std::path::Path;

use crate::media::image::{RasterFormat, RasterImage};
use crate::scene::{FontMetrics, FontSpec, Rect, Scene};
use crate::semantic::image::{ImageFormat, ImageOrigin};

/// 文本测量与字体度量（字体加载/回退由适配器负责；L3 折行/行宽全来自同一度量）。
pub trait TextEngine {
    fn measure(&self, text: &str, font: &FontSpec) -> f32;
    fn metrics(&self, font: &FontSpec) -> FontMetrics;
}

/// 位图字节解码端口：PNG/JPEG/WebP → 核心 RGBA `RasterImage`（平台编解码能力由适配器提供）。
pub trait RasterCodec {
    fn decode(&self, bytes: &[u8], format: RasterFormat) -> Result<RasterImage, String>;
}

/// 图片加载请求：本地相对路径/绝对路径、data URL 或远程 URL。
#[derive(Clone, Copy, Debug)]
pub struct ImageRequest<'a> {
    pub url: &'a str,
    pub max_px: u32,
    pub base_path: Option<&'a Path>,
}

/// 本地化端口：核心只输出文案键/参数，app 用 `aimio-i18n` 适配。
pub trait Localizer {
    fn text(&self, key: &str) -> String;

    /// 带一个参数的文案键（如 `preview-task-toggle` 的任务文本）；默认拼接便于独立测试。
    fn text_with(&self, key: &str, arg: &str) -> String {
        format!("{} {}", self.text(key), arg)
    }
}

/// 绘制端口：逐 `DrawOp`/命中/无障碍映射到平台画布，不解释块类型或图片语法。
pub trait PaintBackend {
    fn paint(&mut self, scene: &Scene, viewport: Rect);
}

impl crate::semantic::image::MediaRequest {
    /// 便捷构造：按图片分类轴登记一条媒体需求。
    pub fn new(
        source: &str,
        origin: ImageOrigin,
        format: ImageFormat,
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
