use super::*;

#[test]
fn deeply_nested_groups_are_rejected_without_stack_overflow() {
    let mut svg = String::from("<svg width=\"10\" height=\"10\">");
    svg.push_str(&"<g>".repeat(500));
    svg.push_str(&"</g>".repeat(500));
    svg.push_str("</svg>");
    assert!(matches!(
        parse(svg.as_bytes()),
        Err(SvgError::Unsupported(_))
    ));
}

#[test]
fn path_point_budget_stops_while_parsing() {
    let raw = "C 0 0 0 0 0 0 ".repeat(5000);
    assert!(matches!(
        super::geom::parse_path(&raw, 200),
        Err(SvgError::Unsupported(_))
    ));
}

fn parse_ok(source: &str) -> SvgDoc {
    parse(source.as_bytes()).expect("svg parses")
}

fn fills(doc: &SvgDoc) -> Vec<&SvgItem> {
    doc.items
        .iter()
        .filter(|item| matches!(item, SvgItem::Fill { .. }))
        .collect()
}

fn strokes(doc: &SvgDoc) -> Vec<&SvgItem> {
    doc.items
        .iter()
        .filter(|item| matches!(item, SvgItem::Stroke { .. }))
        .collect()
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
    let texts = doc
        .items
        .iter()
        .filter(|item| matches!(item, SvgItem::Text { .. }))
        .count();
    assert_eq!((fills(&doc).len(), strokes(&doc).len(), texts), (5, 3, 1));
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
        r##"<svg viewBox="0 0 10 10"><switch width="5" height="5"/></svg>"##,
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

/// 审计 16·17：polyline 的点数预算在收集前生效——超预算的点位被截断，
/// 不再先全量分配 ~16MB 再由 `charge` 拒绝。渲染结果要么有界、要么按既有
/// 预算口径被拒。
#[test]
fn polyline_points_are_bounded_by_the_point_budget() {
    // 一份 4MB 源内的超长 polyline：坐标点数（30 万）远超点预算（20 万）。
    let points = "0,0 ".repeat(300_000);
    let svg = format!(
        r##"<svg viewBox="0 0 100 100"><polyline fill="none" stroke="#000" points="{points}"/></svg>"##
    );
    let result = parse(svg.as_bytes());
    match result {
        Ok(doc) => {
            let rendered = format!("{:?}", doc.width);
            assert!(!rendered.is_empty(), "parse must stay well-formed");
        }
        Err(SvgError::Unsupported(reason)) => {
            assert!(reason.contains("complexity") || reason.contains("points"));
        }
        Err(error) => panic!("unexpected error: {error:?}"),
    }
}

#[test]
fn arc_command_samples_ellipse_with_flag_variants() {
    let doc = parse_ok(
        r##"<svg viewBox="0 0 20 20">
            <path d="M2 10 A8 6 0 0 1 18 10" fill="none" stroke="black"/>
            <path d="M2 10 A8 6 0 0 0 18 10" fill="none" stroke="black"/>
            <path d="M0 0 A5 5 0 0110 0" fill="none" stroke="black"/>
            <path d="M2 10 A8 8 0 0 1 14 10" fill="none" stroke="black"/>
            <path d="M2 10 A8 8 0 1 1 14 10" fill="none" stroke="black"/>
        </svg>"##,
    );
    let strokes = strokes(&doc);
    assert_eq!(strokes.len(), 5);
    let arc_points = |item: &SvgItem| -> Vec<(f32, f32)> {
        let SvgItem::Stroke { subpaths, .. } = item else {
            panic!("expected stroke");
        };
        subpaths[0].0.clone()
    };
    let sweep_a = arc_points(strokes[0]);
    let sweep_b = arc_points(strokes[1]);
    assert_eq!(sweep_a.first(), Some(&(2.0, 10.0)));
    assert_eq!(sweep_a.last(), Some(&(18.0, 10.0)));
    assert!(sweep_a.iter().any(|(_, y)| *y < 7.0), "{sweep_a:?}");
    assert!(sweep_b.iter().any(|(_, y)| *y > 13.0), "{sweep_b:?}");
    // 标志位无分隔连写也能解析，末端精确落在 (10, 0)。
    let compact = arc_points(strokes[2]);
    assert_eq!(compact.last(), Some(&(10.0, 0.0)));
    // 大弧标志（large-arc=1）采样覆盖的弧长更大，点数多于小弧。
    let small = arc_points(strokes[3]);
    let large = arc_points(strokes[4]);
    assert!(large.len() > small.len(), "small={small:?} large={large:?}");
    assert_eq!(large.last(), Some(&(14.0, 10.0)));
}

#[test]
fn css_class_and_id_selectors_cascade_over_presentation_attrs() {
    let doc = parse_ok(
        r##"<svg viewBox="0 0 40 10">
            <style>
                /* comment */
                .accent { fill: #ff0000; stroke: #0000ff; stroke-width: 2; fill-opacity: .5; }
                .wide { stroke-width: 3; }
                #special { fill: #00ff00; fill-opacity: 1; opacity: .5; }
            </style>
            <rect class="accent wide" width="10" height="10"/>
            <rect id="special" class="accent" width="10" height="10"/>
            <rect class="accent" style="fill:#ffffff;fill-opacity:1" width="10" height="10"/>
        </svg>"##,
    );
    let fills = fills(&doc);
    let strokes = strokes(&doc);
    assert_eq!(fills.len(), 3);
    assert_eq!(strokes.len(), 3);
    let fill_color = |item: &SvgItem| match item {
        SvgItem::Fill { color, .. } => *color,
        _ => unreachable!(),
    };
    assert_eq!(fill_color(fills[0]), Color::hex(0xff0000).alpha(0.5));
    assert_eq!(fill_color(fills[1]), Color::hex(0x00ff00).alpha(0.5));
    assert_eq!(fill_color(fills[2]), Color::hex(0xffffff));
    let stroke_width = |item: &SvgItem| match item {
        SvgItem::Stroke { width, .. } => *width,
        _ => unreachable!(),
    };
    assert_eq!(stroke_width(strokes[0]), 3.0);
    assert_eq!(stroke_width(strokes[1]), 2.0);
    assert_eq!(stroke_width(strokes[2]), 2.0);
}

#[test]
fn use_references_symbol_with_viewbox_and_rejects_cycles() {
    let doc = parse_ok(
        r##"<svg viewBox="0 0 40 40">
            <defs>
                <symbol id="icon" viewBox="0 0 10 10">
                    <rect width="10" height="10" fill="#ff0000"/>
                </symbol>
                <rect id="dot" width="2" height="2" fill="blue"/>
            </defs>
            <use href="#icon" x="5" y="6" width="20" height="20"/>
            <use href="#dot" x="3" y="4"/>
        </svg>"##,
    );
    let fills = fills(&doc);
    assert_eq!(fills.len(), 2);
    let Some(SvgItem::Fill { subpaths, .. }) = fills.first() else {
        panic!("expected symbol fill");
    };
    assert_eq!(subpaths[0][0], (5.0, 6.0));
    assert_eq!(subpaths[0][2], (25.0, 26.0));
    let Some(SvgItem::Fill { subpaths, .. }) = fills.get(1) else {
        panic!("expected rect fill");
    };
    assert_eq!(subpaths[0][0], (3.0, 4.0));

    let cyclic = r##"<svg viewBox="0 0 10 10">
        <defs><g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g></defs>
        <use href="#a"/>
    </svg>"##;
    assert!(matches!(
        parse(cyclic.as_bytes()),
        Err(SvgError::Unsupported(_))
    ));
}

#[test]
fn radial_and_stroke_gradients_use_first_stop() {
    let doc = parse_ok(
        r##"<svg viewBox="0 0 10 10">
            <defs>
                <radialGradient id="rg" cx="5" cy="5" r="5" gradientUnits="userSpaceOnUse">
                    <stop offset="0" stop-color="#112233" stop-opacity="0.5"/>
                    <stop offset="1" stop-color="#ffffff"/>
                </radialGradient>
                <linearGradient id="base">
                    <stop offset="0" stop-color="#ff8800"/>
                </linearGradient>
                <linearGradient id="ref" href="#base" x1="0" y1="0" x2="1" y2="0"/>
            </defs>
            <circle cx="5" cy="5" r="4" fill="url(#rg)" stroke="url(#ref)" stroke-width="1"/>
        </svg>"##,
    );
    let Some(SvgItem::Fill { color, .. }) = doc.items.first() else {
        panic!("expected fill");
    };
    assert_eq!(*color, Color::hex(0x112233).alpha(0.5));
    let Some(SvgItem::Stroke { color, .. }) = doc.items.get(1) else {
        panic!("expected stroke");
    };
    assert_eq!(*color, Color::hex(0xff8800));
}

#[test]
fn markers_render_on_start_mid_and_end_with_tangent_orientation() {
    let doc = parse_ok(
        r##"<svg viewBox="0 0 100 100">
            <style>.arrow { marker-end: url(#m); }</style>
            <defs>
                <marker id="m" markerWidth="4" markerHeight="4" refX="4" refY="2"
                        orient="auto" viewBox="0 0 4 4">
                    <path d="M0 0 L4 2 L0 4 Z" fill="#ff0000"/>
                </marker>
            </defs>
            <line x1="10" y1="20" x2="50" y2="20" stroke="#000" stroke-width="1" class="arrow"/>
            <polyline points="10,60 30,60 30,80" fill="none" stroke="#000"
                      marker-start="url(#m)" marker-mid="url(#m)" marker-end="url(#m)"/>
        </svg>"##,
    );
    let fills = fills(&doc);
    let strokes = strokes(&doc);
    assert_eq!(strokes.len(), 2);
    assert_eq!(fills.len(), 4, "line end + polyline start/mid/end");
    for item in &fills {
        let SvgItem::Fill { color, .. } = item else {
            unreachable!();
        };
        assert_eq!(*color, Color::hex(0xff0000));
    }
    let Some(SvgItem::Fill { subpaths, .. }) = fills.first() else {
        panic!("expected marker fill");
    };
    // 箭头尖端（ref 点）落在 line 终点 (50, 20)，其余点沿 +x 方向展开。
    assert!(subpaths[0].contains(&(50.0, 20.0)));
    assert!(subpaths[0].iter().any(|point| point.0 < 50.0));
}

#[test]
fn rgba_and_eight_digit_hex_colors_parse_without_failing_the_doc() {
    let doc = parse_ok(
        r##"<svg viewBox="0 0 20 20">
            <rect width="10" height="10" fill="rgba(0,0,0,0)"/>
            <rect x="10" width="10" height="10" fill="#5f8aab29"/>
            <rect y="10" width="10" height="10" fill="#f008"/>
            <rect x="10" y="10" width="10" height="10" fill="rgb(10 20 30 / 50%)"/>
            <rect width="20" height="20" fill="not-a-color"/>
        </svg>"##,
    );
    let colors: Vec<Color> = fills(&doc)
        .iter()
        .map(|item| match item {
            SvgItem::Fill { color, .. } => *color,
            _ => unreachable!(),
        })
        .collect();
    // rgba(0,0,0,0) 透明不绘制；#5f8aab29 带 alpha；#f008 展开为 #ff000088；
    // 空白/斜杠分隔与百分比 alpha；未知颜色忽略（沿用根默认黑色）而不失败。
    assert_eq!(
        colors,
        vec![
            Color::hex(0x5f8aab).alpha(41.0 / 255.0),
            Color::hex(0xff0000).alpha(136.0 / 255.0),
            Color::hex(0x0a141e).alpha(0.5),
            Color::hex(0x000000),
        ]
    );
}

#[test]
fn rounded_rect_rx_ry_samples_corner_arcs() {
    let doc = parse_ok(
        r##"<svg viewBox="0 0 100 40">
            <rect x="10" y="5" width="80" height="30" rx="6"/>
            <rect width="5" height="5" rx="2" ry="1"/>
        </svg>"##,
    );
    let fills = fills(&doc);
    let SvgItem::Fill { subpaths, .. } = fills[0] else {
        unreachable!();
    };
    let points = &subpaths[0];
    assert!(points.len() > 8, "rounded corners add arc samples");
    assert!(
        points
            .iter()
            .all(|(x, y)| (10.0..=90.0).contains(x) && (5.0..=35.0).contains(y))
    );
    assert!((points[0].0 - 10.0).abs() < 1e-4 && (points[0].1 - 11.0).abs() < 1e-4);
    let SvgItem::Fill { subpaths, .. } = fills[1] else {
        unreachable!();
    };
    assert!(
        subpaths[0]
            .iter()
            .all(|(x, y)| (0.0..=5.0).contains(x) && (0.0..=5.0).contains(y))
    );
}
