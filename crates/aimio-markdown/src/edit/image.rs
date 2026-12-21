//! 编辑页独占图片：显示几何（按可用列宽只缩小不放）+ 媒体状态解析（经 `MediaProvider`）。

use crate::ports::{ImageAsset, ImageRequest, MediaProvider};
use crate::render::colors::DocumentColors;
use crate::render::typography::Typography;
use crate::scene::FontSpec as Font;
use crate::typeset::text::TextEngineExt;

use super::inline::{StyleSpan, font_box, wrap_text};

/// 图片块的加载/解码状态。
#[derive(Clone)]
pub enum ImageVisual {
    Pending,
    /// 远程图片不在编辑页加载。
    Remote,
    Error,
    Ready {
        asset: ImageAsset,
        svg: bool,
    },
}

impl ImageVisual {
    /// 布局缓存失效戳。
    pub fn stamp(&self) -> u64 {
        image_stamp(self)
    }
}

/// 布局缓存失效戳：加载态或原图尺寸/类型变化才触发重排。
pub fn image_stamp(visual: &ImageVisual) -> u64 {
    use std::hash::{Hash, Hasher};
    match visual {
        ImageVisual::Pending => 1,
        ImageVisual::Remote => 2,
        ImageVisual::Error => 3,
        ImageVisual::Ready { asset, svg } => {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            (asset.width.to_bits(), asset.height.to_bits(), *svg).hash(&mut hash);
            hash.finish()
        }
    }
}

/// 解析编辑页图片视觉状态（远程不加载；本地/data 经 `MediaProvider`）。
pub fn resolve_visual(
    media: &dyn MediaProvider,
    base_path: Option<&std::path::Path>,
    url: &str,
    max_px: u32,
) -> ImageVisual {
    let url = url.trim();
    if url.is_empty() {
        return ImageVisual::Error;
    }
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("//") {
        return ImageVisual::Remote;
    }
    let request = ImageRequest {
        url,
        max_px,
        base_path,
    };
    if let Some(asset) = media.load_image(&request) {
        let svg = url
            .split(['?', '#'])
            .next()
            .is_some_and(|path| path.to_ascii_lowercase().ends_with(".svg"));
        ImageVisual::Ready { asset, svg }
    } else if media.image_error(&request).is_some() {
        ImageVisual::Error
    } else {
        ImageVisual::Pending
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageLayoutKind {
    Bitmap,
    Vector,
    Placeholder,
}

#[derive(Clone)]
pub struct ImageCaption {
    pub y: f32,
    /// 每行题注：(alt 字节范围起点, 终点, 行左缘相对列左)。
    pub lines: Vec<(usize, usize, f32)>,
}

/// 图片显示几何（`x`/`y` 相对列左/块顶；题注在图片下方居中折行）。
#[derive(Clone)]
pub struct LayoutImage {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: ImageLayoutKind,
    pub caption: Option<ImageCaption>,
    pub visual: ImageVisual,
}

pub struct ImageGeometry {
    pub total_h: f32,
    pub image: LayoutImage,
}

pub fn image_radius(z: f32) -> f32 {
    8.0 * z
}

/// 按可用列宽（图片只缩小不放大）计算显示尺寸、占位与题注位置。
pub fn image_geometry(
    visual: ImageVisual,
    base_x: f32,
    width: f32,
    alt: &str,
    engine: &dyn crate::ports::TextEngine,
    typo: &Typography,
    colors: &DocumentColors,
) -> ImageGeometry {
    let body = typo.body;
    let z = body.size / 16.0;
    let max_w = (width - base_x).max(40.0);
    let (w, h, kind) = match &visual {
        ImageVisual::Ready { asset, svg } => {
            let nw = asset.width;
            let nh = asset.height;
            let scale = if nw > 0.0 { (max_w / nw).min(1.0) } else { 1.0 };
            let kind = if *svg {
                ImageLayoutKind::Vector
            } else {
                ImageLayoutKind::Bitmap
            };
            ((nw * scale).max(1.0), (nh * scale).max(1.0), kind)
        }
        _ => (max_w.min(240.0), 120.0, ImageLayoutKind::Placeholder),
    };
    let x = base_x + ((max_w - w) * 0.5).max(0.0);
    let (caption, caption_h) = if alt.is_empty() {
        (None, 0.0)
    } else {
        let font = Font::ui(body.size);
        let (own_baseline, x_height) = font_box(engine, font);
        let span = StyleSpan {
            model: 0..alt.len(),
            range: 0..alt.len(),
            font,
            color: colors.caption,
            bg: None,
            bg_radius: 0.0,
            pad_x: 0.0,
            strike: false,
            object: None,
            object_text: None,
            shift: 0.0,
            border: None,
            hidden: false,
            own_baseline,
            x_height,
        };
        let wrapped = wrap_text(
            engine,
            alt,
            std::slice::from_ref(&span),
            max_w,
            body.line_height,
        );
        let lines: Vec<(usize, usize, f32)> = wrapped
            .iter()
            .map(|line| {
                let slice = alt.get(line.range.clone()).unwrap_or_default();
                let text_w = engine.width(font, slice);
                let x = base_x + ((max_w - text_w) * 0.5).max(0.0);
                (line.range.start, line.range.end, x)
            })
            .collect();
        let caption_h = 8.0 * z + wrapped.len().max(1) as f32 * body.line_height;
        (
            Some(ImageCaption {
                y: h + 8.0 * z,
                lines,
            }),
            caption_h,
        )
    };
    ImageGeometry {
        total_h: h + caption_h,
        image: LayoutImage {
            x,
            y: 0.0,
            w,
            h,
            kind,
            caption,
            visual,
        },
    }
}
