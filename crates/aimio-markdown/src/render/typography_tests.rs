//! `typography` 单元测试（Phase-12 M2a 随规格表迁入核心；Phase-27 基准 15）。

use super::*;

#[test]
fn reading_preferences_scale_content_and_keep_page_frame_fixed() {
    // Phase-27：标准档 15 / 1.4 / 8 与 TYPOGRAPHY 完全一致（z = 15/15 = 1）。
    let default = Typography::from_reading(15, 1.4);
    assert_eq!(default.body.size, TYPOGRAPHY.body.size);
    assert_eq!(default.body.line_height, TYPOGRAPHY.body.line_height);
    assert_eq!(
        (TYPOGRAPHY.body.size, TYPOGRAPHY.body.line_height),
        (15., 21.)
    );
    assert_eq!(default.block_gap, TYPOGRAPHY.block_gap);
    assert_eq!(default.heading(1).size, TYPOGRAPHY.heading(1).size);
    assert_eq!(default.heading_at(1, true).size, TYPOGRAPHY.title_h1.size);
    assert_eq!(default.code.size, TYPOGRAPHY.code.size);
    assert_eq!(
        (TYPOGRAPHY.code.size, TYPOGRAPHY.code.line_height),
        (13., 20.)
    );
    assert_eq!(TYPOGRAPHY.code_weight, 350);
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

    // z = 24/15 = 1.6；行高比 2.0 → 正文行高 48；段落间距 8 → 12.8；页面框固定。
    let large = Typography::from_reading(24, 2.0);
    assert_eq!(large.body.size, 24.);
    assert_eq!(large.body.line_height, 48.);
    assert!((large.block_gap - 12.8).abs() < 0.001);
    assert_eq!(large.heading(2).size, 22. * 1.6);
    assert_eq!(large.code.size, 13. * 1.6);
    assert!((large.table.row_height() - (42. + 4.) * 1.6).abs() < 0.001);
    assert!((large.math.inline_size - 17.6 * 1.6).abs() < 0.001);
    assert_eq!(large.list.indent, 24. * 1.6);
    assert_eq!(large.list.marker_size, 16. * 1.6);
    assert_eq!(large.list.dot_size, 5.5 * 1.6);
    assert_eq!(large.page.top, 48.);
    assert_eq!(large.page.bottom, 140.);
    assert_eq!(large.page.margin_x, 24.);
    assert_eq!(large.table.border, 1.);
    assert_eq!(large.code.border, 1.);

    // 段落间距自定义独立于字号/行距：12 × z(1) = 12。
    let spaced = Typography::from_reading_with_spacing(15, 1.4, 12.);
    assert_eq!(spaced.block_gap, 12.);
    assert_eq!(spaced.body.size, default.body.size);
    assert_eq!(spaced.body.line_height, default.body.line_height);
    assert_eq!(spaced.heading(1).size, default.heading(1).size);

    // 越界输入按阅读偏好范围收敛。
    let low = Typography::from_reading(1, 0.1);
    assert_eq!(low.body.size, 12.);
    assert_eq!(low.body.line_height, 12. * 1.2);
    let high = Typography::from_reading(99, 9.0);
    assert_eq!(high.body.size, 28.);
    assert_eq!(high.body.line_height, 28. * 2.2);
    let nan = Typography::from_reading(15, f32::NAN);
    assert_eq!(nan.body.line_height, 21.);
    let nan_gap = Typography::from_reading_with_spacing(15, 1.4, f32::NAN);
    assert_eq!(nan_gap.block_gap, 8.);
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
    assert_eq!(small.code_weight, base.code_weight);
}

#[test]
fn z_base_matches_reading_default_and_scales_with_body_size() {
    // 审计 40·2：规格表 z 与 typeset 局部装饰 z 必须同一基准（标准字号 15）。
    // 标准档与 TYPOGRAPHY 常量 z=1.0（装饰常量保持现状大小的口径锚点）。
    assert!((TYPOGRAPHY.z() - 1.0).abs() < 0.0001);
    let default = Typography::from_reading_with_spacing(15, 1.4, 8.0);
    assert!((default.z() - 1.0).abs() < 0.0001);
    // 档位等比：z 与正文字号线性同源，供装饰常量随字号整套缩放。
    let big = Typography::from_reading_with_spacing(28, 1.4, 8.0);
    assert!((big.z() - 28.0 / 15.0).abs() < 0.0001);
    let small = Typography::from_reading_with_spacing(12, 1.4, 8.0);
    assert!((small.z() - 12.0 / 15.0).abs() < 0.0001);
}
