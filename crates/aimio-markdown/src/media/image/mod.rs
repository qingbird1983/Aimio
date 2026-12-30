//! 图片引擎（Phase-18 从 app `preview/md_image` 迁入）：解码编排、SVG 完整解码、GIF 动画、
//! 本地/data/远程缓存与远程状态机。零 UI/零 cpui：位图用自有 RGBA `RasterImage`，
//! PNG/JPEG/WebP 字节解码经 `ports::RasterCodec`，SVG 在后台经 resvg 光栅为位图。

pub mod cache;
pub mod decode;
pub mod encode;
pub mod gif;
pub mod orientation;
pub mod remote;
pub mod svg;
pub mod thumb;
pub mod transform;
pub mod viewer;

use std::rc::Rc;
use std::sync::Arc;

use crate::ports::Localizer;

pub use cache::{ImageCache, LocalDecodeOutcome, decode_local_outcome};
pub use decode::{DecodedImage, ScaleTo};
pub use gif::{GifAnimation, GifFrame, GifPlayer};
pub use remote::{RemoteImageService, RemoteLookup};
pub use svg::SvgError;

/// URL 是否 data URL（scheme 大小写不敏感；与 `semantic::image::classify_origin` 同口径）。
pub fn is_data_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed
        .as_bytes()
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"data:"))
}

/// URL 是否远程（http/https/协议相对 `//`；scheme 大小写不敏感）。
pub fn is_remote_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.starts_with("//") {
        return true;
    }
    let bytes = trimmed.as_bytes();
    bytes
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"http://"))
        || bytes
            .get(..8)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"https://"))
}

/// 解码错误（占位提示由 `Localizer` 映射文案）。
#[derive(Debug, Clone)]
pub enum ImageError {
    /// SVG 子集外元素/特性。
    SvgUnsupported(String),
    /// 其他解码/读取失败原因。
    Decode(String),
}

impl ImageError {
    pub fn from_svg(error: SvgError) -> Self {
        match error {
            SvgError::Unsupported(feature) => Self::SvgUnsupported(feature),
            SvgError::Invalid(reason) => Self::Decode(reason),
        }
    }

    /// 本地化文案（兼容旧 `preview-svg-unsupported` / `preview-image-load-failed` 键）。
    pub fn message(&self, localizer: &dyn Localizer) -> String {
        match self {
            Self::SvgUnsupported(feature) => {
                localizer.text_with("preview-svg-unsupported", feature)
            }
            Self::Decode(reason) => localizer.text_with("preview-image-load-failed", reason),
        }
    }
}

/// RGBA8 位图内容：`width/height` 是实际存储像素尺寸，`logical_*` 是原图逻辑尺寸
/// （排版 / lightbox 适配口径）；存储像素可已在解码时按显示尺寸缩小。
#[derive(Clone)]
pub struct RasterImage {
    width: u32,
    height: u32,
    logical_width: u32,
    logical_height: u32,
    pixels: Arc<[u8]>,
}

impl RasterImage {
    /// 创建与原图同尺寸的 RGBA 位图；长度不符返回 `None`。
    pub fn from_rgba(width: u32, height: u32, pixels: impl Into<Arc<[u8]>>) -> Option<Self> {
        let pixels = pixels.into();
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|count| count.checked_mul(4))?;
        (width > 0 && height > 0 && pixels.len() == expected).then_some(Self {
            width,
            height,
            logical_width: width,
            logical_height: height,
            pixels,
        })
    }

    /// 以原始逻辑尺寸搭配缩小后的像素构造（解码缩放路径）。
    pub fn from_parts(
        pixels: impl Into<Arc<[u8]>>,
        width: u32,
        height: u32,
        logical_width: u32,
        logical_height: u32,
    ) -> Option<Self> {
        let pixels = pixels.into();
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|count| count.checked_mul(4))?;
        (width > 0 && height > 0 && pixels.len() == expected).then_some(Self {
            width,
            height,
            logical_width,
            logical_height,
            pixels,
        })
    }

    pub fn pixel_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// 原图逻辑宽高（像素，布局/lightbox 适配用）。
    pub fn size(&self) -> (f32, f32) {
        (self.logical_width as f32, self.logical_height as f32)
    }

    /// 存储像素是否已比原图小（lightbox 据此决定是否补解码高清）。
    pub fn is_downscaled(&self) -> bool {
        self.width < self.logical_width || self.height < self.logical_height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// 共享像素切片（UI 适配器转平台位图，零拷贝克隆）。
    pub fn pixel_arc(&self) -> Arc<[u8]> {
        Arc::clone(&self.pixels)
    }

    pub fn byte_len(&self) -> usize {
        self.pixels.len()
    }
}

/// 已解码图片内容（`Clone` 廉价；像素 Arc 共享，GIF 走 `Rc`）。
#[derive(Clone)]
pub enum ImageContent {
    Bitmap(RasterImage),
    Gif(Rc<GifAnimation>),
}

impl ImageContent {
    pub fn size(&self) -> (f32, f32) {
        match self {
            Self::Bitmap(raster) => raster.size(),
            Self::Gif(animation) => (animation.width as f32, animation.height as f32),
        }
    }

    /// 实际存储位图宽（像素）：位图 = 解码后存储宽（可已按显示上限缩小），
    /// GIF = 首帧实际像素宽（帧已按目标缩小，不等于逻辑画布宽；审计 45·20）。
    /// 缓存复用判定与「是否满足更大上限」都必须用它，而不是 [`Self::size`] 的原图逻辑尺寸。
    pub fn stored_width(&self) -> f32 {
        match self {
            Self::Bitmap(raster) => raster.pixel_size().0 as f32,
            Self::Gif(animation) => animation
                .frames
                .first()
                .map(|frame| frame.pixels.pixel_size().0 as f32)
                .unwrap_or(animation.width as f32),
        }
    }

    /// 存储位图是否已满足请求宽：达到请求宽，或已是原图全尺寸（存储宽 ≥ 逻辑宽，
    /// 重解码不可能更清晰）（审计 33·2/33·3 的统一判定）。
    pub fn covers(&self, max_px: u32) -> bool {
        let stored = self.stored_width();
        stored >= max_px as f32 || stored >= self.size().0
    }

    pub fn bytes(&self) -> usize {
        match self {
            Self::Bitmap(raster) => raster.byte_len(),
            Self::Gif(animation) => animation.total_bytes,
        }
    }
}

/// 图片字节编码格式提示（`RasterCodec` 只负责 PNG/JPEG/WebP 字节 → RGBA）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RasterFormat {
    Png,
    Jpeg,
    Webp,
}
