//! 阅读区几何 app 薄适配：几何真源在 `aimio_markdown::render::reading`；本模块只做
//! `aimio_config::BodyWidth → ColumnWidth` 映射并保留既有调用路径。

use aimio_config::BodyWidth;

pub(crate) use aimio_markdown::render::reading::ReadingGeometry;

pub(crate) fn geometry(
    pane: f32,
    width: BodyWidth,
    capped: bool,
    typo: &aimio_markdown::render::typography::Typography,
) -> ReadingGeometry {
    aimio_markdown::render::reading::geometry(pane, width.into(), capped, typo)
}
