//! 场景矢量资产与类型化媒体资产（Phase-18）：取代 `MediaHandle(Any)`/downcast。

use std::rc::Rc;

use crate::media::image::RasterImage;
use crate::media::image::gif::GifAnimation;
use crate::media::image::svg::SvgDoc;

use super::{Color, FontSpec, Point, Rect};
/// 矢量资产图元（核心自有；坐标相对资产左上，`baseline` 为资产顶到基线距离）。
#[derive(Clone, Debug, PartialEq)]
pub enum VectorItem {
    Fill {
        rect: Rect,
        radius: f32,
        color: Color,
    },
    Outline {
        rect: Rect,
        radius: f32,
        width: f32,
        color: Color,
    },
    Polygon {
        points: Vec<Point>,
        color: Color,
    },
    Lines {
        lines: Vec<(Point, Point)>,
        width: f32,
        color: Color,
    },
    Polyline {
        points: Vec<Point>,
        radius: f32,
        width: f32,
        color: Color,
        dash: Option<(f32, f32)>,
    },
    Text {
        x: f32,
        baseline: f32,
        text: String,
        font: FontSpec,
        color: Color,
    },
}

/// 公式/Mermaid（及 SVG 可选光栅化）统一输出的通用矢量资产（Phase-18）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VectorAsset {
    pub width: f32,
    pub height: f32,
    /// 资产顶到文本基线的距离（公式自基线坐标系换算；Mermaid 为 0）。
    pub baseline: f32,
    pub ops: Vec<VectorItem>,
}

/// 场景引用的类型化媒体资产（Phase-18；取代 `MediaHandle(Any)`/downcast）。
#[derive(Clone)]
pub enum SceneAsset {
    Vector(Rc<VectorAsset>),
    Raster(RasterImage),
    Gif(Rc<GifAnimation>),
    Svg(Rc<SvgDoc>),
}

impl std::fmt::Debug for SceneAsset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Vector(_) => f.write_str("SceneAsset::Vector"),
            Self::Raster(_) => f.write_str("SceneAsset::Raster"),
            Self::Gif(_) => f.write_str("SceneAsset::Gif"),
            Self::Svg(_) => f.write_str("SceneAsset::Svg"),
        }
    }
}
