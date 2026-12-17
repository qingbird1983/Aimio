//! `typography` 单元测试（自主文件拆出，源文件 600 行上限，standards/08 §4）。

use super::*;

#[test]
fn reading_preferences_scale_content_and_keep_page_frame_fixed() {
    let default = Typography::from_reading(16, 1.625);
    assert_eq!(default.body.size, TYPOGRAPHY.body.size);
    assert_eq!(default.body.line_height, TYPOGRAPHY.body.line_height);
    assert_eq!(default.block_gap, TYPOGRAPHY.block_gap);
    assert_eq!(default.heading(1).size, TYPOGRAPHY.heading(1).size);
    assert_eq!(default.heading_at(1, true).size, TYPOGRAPHY.title_h1.size);
    assert_eq!(default.code.size, TYPOGRAPHY.code.size);
    assert_eq!(default.table.row_height(), TYPOGRAPHY.table.row_height());
    assert_eq!(default.math.display_size, TYPOGRAPHY.math.display_size);
    assert_eq!(default.diagram.font_size, TYPOGRAPHY.diagram.font_size);
    assert_eq!(
        default.diagram.edge_corner_radius,
        TYPOGRAPHY.diagram.edge_corner_radius
    );
    assert_eq!(
        default.diagram.flow_rank_gap_v,
        TYPOGRAPHY.diagram.flow_rank_gap_v
    );
    assert_eq!(default.quote.gap, TYPOGRAPHY.quote.gap);
    assert_eq!(default.list.indent, TYPOGRAPHY.list.indent);
    assert_eq!(default.caption_size, TYPOGRAPHY.caption_size);
    assert_eq!(default.page.top, TYPOGRAPHY.page.top);

    // z = 24/16 = 1.5；行高比 2.0 → 正文行高 48；页面框固定。
    let large = Typography::from_reading(24, 2.0);
    assert_eq!(large.body.size, 24.);
    assert_eq!(large.body.line_height, 48.);
    assert_eq!(large.block_gap, 12.);
    assert_eq!(large.heading(2).size, 33.);
    assert_eq!(large.code.size, 21.);
    assert_eq!(large.table.row_height(), (42. + 4.) * 1.5);
    assert!((large.math.inline_size - 26.4).abs() < 0.001);
    assert_eq!(large.list.indent, 36.);
    assert_eq!(large.list.marker_size, 24.);
    assert_eq!(large.list.dot_size, 8.25);
    assert_eq!(large.page.top, 48.);
    assert_eq!(large.page.bottom, 140.);
    assert_eq!(large.page.margin_x, 24.);
    assert_eq!(large.table.border, 1.);
    assert_eq!(large.code.border, 1.);

    // 越界输入按配置范围收敛。
    let low = Typography::from_reading(1, 0.1);
    assert_eq!(low.body.size, 12.);
    assert_eq!(low.body.line_height, 12. * 1.2);
    let high = Typography::from_reading(99, 9.0);
    assert_eq!(high.body.size, 28.);
    assert_eq!(high.body.line_height, 28. * 2.2);
    let nan = Typography::from_reading(16, f32::NAN);
    assert_eq!(nan.body.line_height, 26.);

    let style = ReadingStyle::with_defaults(false);
    assert!(!style.is_dark);
    assert_eq!(style.typo.body.size, 16.);
    assert!(style.highlight_bg.a > 0.);
}

#[test]
fn scaled_scales_content_and_page_frame_uniformly() {
    let base = Typography::from_reading(20, 1.8);
    let s = 0.25;
    let small = base.scaled(s);
    assert!((small.body.size - 5.).abs() < 0.001);
    assert!((small.body.line_height - 20. * 1.8 * s).abs() < 0.001);
    assert!((small.page.top - base.page.top * s).abs() < 0.001);
    assert!((small.page.margin_x - base.page.margin_x * s).abs() < 0.001);
    assert!((small.heading(2).size - base.heading(2).size * s).abs() < 0.001);
    assert!((small.code.header_height - base.code.header_height * s).abs() < 0.001);
    assert!((small.table.row_height() - base.table.row_height() * s).abs() < 0.001);
    assert!((small.math.display_size - base.math.display_size * s).abs() < 0.001);
    assert!((small.diagram.font_size - base.diagram.font_size * s).abs() < 0.001);
    assert!((small.diagram.edge_corner_radius - base.diagram.edge_corner_radius * s).abs() < 0.001);
    assert!((small.diagram.flow_rank_gap_h - base.diagram.flow_rank_gap_h * s).abs() < 0.001);
    assert!((small.list.indent - base.list.indent * s).abs() < 0.001);
    assert!((small.list.marker_size - base.list.marker_size * s).abs() < 0.001);
    assert!((small.list.dot_size - base.list.dot_size * s).abs() < 0.001);
    assert_eq!(small.table.border, base.table.border);
}
