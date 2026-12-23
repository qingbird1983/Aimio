//! 纯逻辑媒体引擎（Phase-18 / ADR-0019）：公式、图表、图片。零 UI/零 cpui。

use std::cell::RefCell;
use std::rc::Rc;

use crate::media::diagram::{DiagramCache, DiagramLayout};
use crate::media::image::{ImageCache, ImageContent};
use crate::media::math::{MathBox, MathCache};
use crate::ports::{ImageRequest, Localizer, RasterCodec, TextEngine};
use crate::render::diagram::DiagramStyle;
use crate::scene::Color;

pub mod diagram;
pub mod image;
pub mod math;

/// 排版期媒体环境（核心缓存 + 唯一解码端口；零 UI 适配器只需提供 `RasterCodec`）。
pub struct MediaEnv<'a> {
    pub codec: &'a dyn RasterCodec,
    pub math: &'a RefCell<MathCache>,
    pub diagram: &'a RefCell<DiagramCache>,
    pub images: &'a RefCell<ImageCache>,
}

impl MediaEnv<'_> {
    pub fn layout_math(
        &self,
        source: &str,
        display: bool,
        size: f32,
        color: Color,
        engine: &dyn TextEngine,
    ) -> Option<Rc<MathBox>> {
        self.math
            .borrow_mut()
            .layout(source, display, size, color, engine)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn layout_mermaid(
        &self,
        source: &str,
        style: &DiagramStyle,
        available: f32,
        background: Color,
        engine: &dyn TextEngine,
        localizer: &dyn Localizer,
    ) -> Result<Rc<DiagramLayout>, String> {
        self.diagram
            .borrow_mut()
            .layout(source, style, available, background, engine)
            .map_err(|error| crate::media::diagram::error_message(&error, localizer))
    }

    pub fn load_image(&self, request: &ImageRequest<'_>) -> Option<Rc<ImageContent>> {
        self.images.borrow_mut().load_image(request, self.codec)
    }

    pub fn image_error(
        &self,
        request: &ImageRequest<'_>,
        localizer: &dyn Localizer,
    ) -> Option<String> {
        self.images
            .borrow_mut()
            .image_error(request, self.codec)
            .map(|error| error.message(localizer))
    }
}
