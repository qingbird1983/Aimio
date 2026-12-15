//! 本地 SVG 图片基础子集（Phase-3 W3）：`roxmltree` 解析 → cpui canvas 基础绘制项。
//!
//! 支持元素：`svg` / `g` / `a`（仅分组）/ `rect` / `circle` / `ellipse` / `line` /
//! `polyline` / `polygon` / `path`（M/L/H/V/C/S/Q/T/Z，不支持 A 圆弧）/ `text`（含 tspan 拼接）。
//! 样式：`fill` / `stroke` / `stroke-width` / `fill-opacity` / `stroke-opacity` / `opacity` /
//! `font-size` / `text-anchor` 与内联 `style`；变换：translate/scale/rotate/matrix。
//! 外链/脚本/CSS 忽略（不执行）；子集外元素/渐变引用/圆弧/坏 XML → 占位回退提示。

mod geom;
mod parse;

use cpui::Color;

pub(crate) use geom::Anchor;
pub(crate) use parse::parse;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SvgError {
    /// 坏 XML / 非 SVG / 尺寸非法 / 编码失败。
    Invalid(String),
    /// 子集外元素或特性（回退占位提示的 feature 名）。
    Unsupported(String),
}

#[derive(Clone, PartialEq)]
pub(crate) enum SvgItem {
    /// 填充路径（可含多个子路径，NonZero 规则）。
    Fill {
        subpaths: Vec<Vec<(f32, f32)>>,
        color: Color,
    },
    /// 描边折线（每段带是否闭合）。
    Stroke {
        subpaths: Vec<(Vec<(f32, f32)>, bool)>,
        width: f32,
        color: Color,
    },
    /// 文字（y 为基线；anchor 对齐按测量宽度在绘制时处理）。
    Text {
        x: f32,
        y: f32,
        size: f32,
        text: String,
        color: Color,
        anchor: Anchor,
    },
}

pub(crate) struct SvgDoc {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) items: Vec<SvgItem>,
}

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
                painter.fill_path(&path, FillRule::NonZero, *color);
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
                    painter.stroke_path(&path, StrokeStyle::new((width * scale).max(0.2)), *color);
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
                painter.text(font, (left, top), text.as_str(), *color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(source: &str) -> SvgDoc {
        parse(source.as_bytes()).expect("svg parses")
    }

    #[test]
    fn parses_basic_shapes_and_text() {
        let doc = parse_ok(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60" viewBox="0 0 120 60">
                <rect x="1" y="2" width="10" height="20" fill="#336699"/>
                <circle cx="30" cy="30" r="5" fill="red"/>
                <ellipse cx="50" cy="30" rx="6" ry="3" fill="rgb(0,255,0)"/>
                <line x1="0" y1="0" x2="10" y2="10" stroke="blue" stroke-width="2"/>
                <polyline points="0,0 5,5 10,0" fill="none" stroke="#000"/>
                <polygon points="0,0 10,0 5,10" fill="yellow"/>
                <path d="M0 0 L10 0 C10 5 5 10 0 10 Q0 5 0 0 Z" fill="#fff" stroke="#000"/>
                <text x="10" y="20" font-size="12" fill="#111">Hello</text>
                <script>alert(1)</script><style>rect{fill:red}</style>
            </svg>"##,
        );
        assert_eq!((doc.width, doc.height), (120.0, 60.0));
        let fills = doc
            .items
            .iter()
            .filter(|item| matches!(item, SvgItem::Fill { .. }))
            .count();
        let strokes = doc
            .items
            .iter()
            .filter(|item| matches!(item, SvgItem::Stroke { .. }))
            .count();
        let texts = doc
            .items
            .iter()
            .filter(|item| matches!(item, SvgItem::Text { .. }))
            .count();
        assert_eq!((fills, strokes, texts), (5, 3, 1));
    }

    #[test]
    fn transform_scale_translate_and_style_inherit() {
        let doc = parse_ok(
            r##"<svg viewBox="0 0 100 100">
                <g transform="translate(10 20) scale(2)" fill="red">
                    <rect x="1" y="2" width="3" height="4"/>
                    <rect x="5" y="5" width="2" height="2" style="fill:#0000ff;opacity:0.5"/>
                </g>
            </svg>"##,
        );
        // 第一个 rect：(10 + 1*2, 20 + 2*2) → (12, 24), 宽 6 高 8。
        let Some(SvgItem::Fill { subpaths, color }) = doc.items.first() else {
            panic!("expected fill");
        };
        assert_eq!(subpaths[0][0], (12.0, 24.0));
        assert_eq!(subpaths[0][2], (18.0, 32.0));
        assert_eq!(*color, Color::hex(0xff0000));
        let Some(SvgItem::Fill { color, .. }) = doc.items.get(1) else {
            panic!("expected second fill");
        };
        assert_eq!(*color, Color::hex(0x0000ff).alpha(0.5));
    }

    #[test]
    fn relative_path_commands_and_matrix_transform_flatten() {
        let doc = parse_ok(
            r##"<svg viewBox="0 0 10 10">
                <g transform="matrix(1 0 0 1 5 5)">
                    <path d="M0 0 h2 v2 H0 z" fill="none" stroke="black"/>
                </g>
            </svg>"##,
        );
        let Some(SvgItem::Stroke { subpaths, .. }) = doc.items.first() else {
            panic!("expected stroke");
        };
        let points = &subpaths[0].0;
        assert_eq!(points.first(), Some(&(5.0, 5.0)));
        assert!(
            points.contains(&(7.0, 7.0)),
            "relative h/v commands: {points:?}"
        );
    }

    #[test]
    fn unsupported_features_and_invalid_input_fail_cleanly() {
        for source in [
            r##"<svg viewBox="0 0 10 10"><use href="#a"/></svg>"##,
            r##"<svg viewBox="0 0 10 10"><foreignObject width="5" height="5"/></svg>"##,
            r##"<svg viewBox="0 0 10 10"><path d="M0 0 A5 5 0 0 1 10 10"/></svg>"##,
            r##"<svg viewBox="0 0 10 10"><rect width="5" height="5"/></svg"##,
            r##"<html/>"##,
        ] {
            assert!(parse(source.as_bytes()).is_err(), "should fail: {source}");
        }
        assert!(matches!(
            parse(b"<svg viewBox='0 0 10 10'><use/></svg>"),
            Err(SvgError::Unsupported(_))
        ));
    }

    #[test]
    fn embedded_image_elements_are_skipped_without_failing_the_doc() {
        let doc = parse_ok(
            r##"<svg viewBox="0 0 10 10">
                <image href="logo.png" x="0" y="0" width="5" height="5"/>
                <rect width="10" height="10" fill="#123456"/>
            </svg>"##,
        );
        assert_eq!(doc.items.len(), 1);
    }

    #[test]
    fn gradient_references_approximate_with_first_stop_color() {
        let doc = parse_ok(
            r##"<svg viewBox="0 0 10 10">
                <linearGradient id="g" x2="0" y2="100%">
                    <stop offset="0" stop-color="#ff0000" stop-opacity=".5"/>
                    <stop offset="1" stop-color="#00ff00"/>
                </linearGradient>
                <rect width="10" height="10" fill="url(#g)"/>
                <rect width="10" height="10" fill="url(#missing)"/>
            </svg>"##,
        );
        let Some(SvgItem::Fill { color, .. }) = doc.items.first() else {
            panic!("expected gradient rect");
        };
        assert_eq!(*color, Color::hex(0xff0000).alpha(0.5));
        // 未定义引用的 `url(#…)` 当透明，不整图失败。
        assert_eq!(doc.items.len(), 1);
    }

    #[test]
    fn rejects_pathological_size() {
        let huge = format!(
            r##"<svg viewBox="0 0 100 100">{}</svg>"##,
            r##"<rect width="1" height="1"/>"##.repeat(parse::MAX_ELEMENTS + 1)
        );
        assert!(matches!(
            parse(huge.as_bytes()),
            Err(SvgError::Unsupported(_))
        ));
    }
}
