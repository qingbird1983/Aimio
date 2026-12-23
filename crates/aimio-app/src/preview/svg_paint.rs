//! SVG 图片绘制适配（Phase-18）：核心 `media::image::svg::{SvgDoc, SvgItem}` → cpui `Painter`。
//! 解析与几何在核心；本文件只做平台绘制与颜色映射。

use aimio_markdown::media::image::svg::{Anchor, SvgDoc, SvgItem};

use crate::preview::document_theme::to_cpui;

/// 绘制 SVG 文档到 `Painter`（`origin` 为画布左上，`scale` 为文档→画布缩放）。
pub(crate) fn paint(
    painter: &mut cpui::Painter<'_>,
    doc: &SvgDoc,
    origin: (f32, f32),
    scale: f32,
    system: &cpui::FontSystem,
) {
    use cpui::{FillRule, Font, Path, StrokeStyle};
    let point = |p: &(f32, f32)| (origin.0 + p.0 * scale, origin.1 + p.1 * scale);
    for item in &doc.items {
        match item {
            SvgItem::Fill { subpaths, color } => {
                let mut path = Path::new();
                for sub in subpaths {
                    if let Some(first) = sub.first() {
                        let (x, y) = point(first);
                        path.move_to(x, y);
                        for p in &sub[1..] {
                            let (x, y) = point(p);
                            path.line_to(x, y);
                        }
                        path.close();
                    }
                }
                painter.fill_path(&path, FillRule::NonZero, to_cpui(*color));
            }
            SvgItem::Stroke {
                subpaths,
                width,
                color,
            } => {
                let mut path = Path::new();
                let mut any = false;
                for (sub, closed) in subpaths {
                    if let Some(first) = sub.first() {
                        let (x, y) = point(first);
                        path.move_to(x, y);
                        for p in &sub[1..] {
                            let (x, y) = point(p);
                            path.line_to(x, y);
                        }
                        if *closed {
                            path.close();
                        }
                        any = true;
                    }
                }
                if any {
                    painter.stroke_path(
                        &path,
                        StrokeStyle::new((width * scale).max(0.2)),
                        to_cpui(*color),
                    );
                }
            }
            SvgItem::Text {
                x,
                y,
                size,
                text,
                color,
                anchor,
            } => {
                let font = Font::ui((size * scale).max(1.0));
                let metrics = system.metrics(font);
                let width = system.measure(font, text);
                let left = match anchor {
                    Anchor::Start => origin.0 + x * scale,
                    Anchor::Middle => origin.0 + x * scale - width / 2.0,
                    Anchor::End => origin.0 + x * scale - width,
                };
                let top = origin.1 + y * scale - metrics.ascent;
                painter.text(font, (left, top), text.as_str(), to_cpui(*color));
            }
        }
    }
}
