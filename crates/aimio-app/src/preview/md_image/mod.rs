//! 块级图片（Phase-3 W3 / Q-154）：本地/data/远程来源解析、按显示尺寸解码缓存
//! （含 SVG 子集 / GIF 帧缩小）；绘制由基座 `Scene`/`PaintBackend` 与 lightbox 完成。
//! `decode` 负责各格式解码为 [`ImageContent`]，`remote` 负责后台下载与磁盘缓存，
//! `gif` 持有播放状态，`svg` 绘制 SVG 子集。

pub(crate) mod decode;
pub(crate) mod gif;
pub(crate) mod remote;
pub(crate) mod svg;

pub(crate) use cache::{CacheLookup, ImageCache};

mod cache;

use aimio_i18n::t;
use std::rc::Rc;

use cpui::Bitmap;

/// 解码错误（占位提示用本地化文案）。
#[derive(Debug, Clone)]
pub(crate) enum ImageError {
    /// SVG 子集外元素/特性。
    SvgUnsupported(String),
    /// 其他解码/读取失败原因。
    Decode(String),
}

impl ImageError {
    pub(crate) fn from_svg(error: svg::SvgError) -> Self {
        match error {
            svg::SvgError::Unsupported(feature) => Self::SvgUnsupported(feature),
            svg::SvgError::Invalid(reason) => Self::Decode(reason),
        }
    }

    pub(crate) fn message(&self) -> String {
        match self {
            Self::SvgUnsupported(feature) => {
                t!("preview-svg-unsupported", feature = feature).to_string()
            }
            Self::Decode(reason) => t!("preview-image-load-failed", reason = reason).to_string(),
        }
    }
}

/// 位图内容：`size` 恒为原图像素尺寸（排版 / lightbox 适配口径），`bitmap` 可已在解码时
/// 按显示尺寸缩小；常驻内存只按缩小后的像素计。
#[derive(Clone)]
pub(crate) struct Raster {
    bitmap: Bitmap,
    size: (u32, u32),
}

impl Raster {
    pub(crate) fn new(bitmap: Bitmap) -> Self {
        let (width, height) = bitmap.size();
        Self {
            bitmap,
            size: (width, height),
        }
    }

    /// 以原始尺寸 `size` 搭配缩小后的像素构造（解码缩放路径）。
    pub(crate) fn from_parts(bitmap: Bitmap, size: (u32, u32)) -> Self {
        Self { bitmap, size }
    }

    pub(crate) fn bitmap(&self) -> &Bitmap {
        &self.bitmap
    }

    /// 原图宽高（像素，布局/lightbox 适配用）。
    pub(crate) fn size(&self) -> (f32, f32) {
        (self.size.0 as f32, self.size.1 as f32)
    }

    /// 存储像素是否已比原图小（lightbox 据此决定是否补解码高清）。
    pub(crate) fn is_downscaled(&self) -> bool {
        let (w, h) = self.bitmap.size();
        w < self.size.0 || h < self.size.1
    }

    fn byte_len(&self) -> usize {
        let (width, height) = self.bitmap.size();
        width as usize * height as usize * 4
    }
}

/// 已解码图片内容（`Clone` 廉价；`Bitmap` 共享像素，GIF/SVG 走 `Rc`）。
#[derive(Clone)]
pub(crate) enum ImageContent {
    Bitmap(Raster),
    Gif(Rc<gif::GifAnimation>),
    Svg(Rc<svg::SvgDoc>),
}

impl ImageContent {
    pub(crate) fn size(&self) -> (f32, f32) {
        match self {
            Self::Bitmap(raster) => raster.size(),
            Self::Gif(animation) => (animation.width as f32, animation.height as f32),
            Self::Svg(doc) => (doc.width, doc.height),
        }
    }

    pub(crate) fn bytes(&self) -> usize {
        match self {
            Self::Bitmap(raster) => raster.byte_len(),
            Self::Gif(animation) => animation.total_bytes,
            Self::Svg(_) => 4096,
        }
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
