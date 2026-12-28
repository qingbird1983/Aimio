//! `ReadingStyle` 适配测试（规格表数值测试已随真源迁入 `aimio-markdown::render`）。

use super::*;

#[test]
fn reading_style_adapter_builds_from_core_spec_and_palette() {
    let style = ReadingStyle::with_defaults(false);
    assert!(!style.is_dark);
    assert_eq!(style.typo.body.size, 15.);
    assert_eq!(style.typo.body.line_height, 21.);
    assert_eq!(style.typo.block_gap, 8.);
    assert!(style.text.a > 0.);
    assert!(!style.still && style.content_width == 0.0);
    let dark = ReadingStyle::with_spacing(true, 24, 2.0, 12.0);
    assert!(dark.is_dark);
    assert_eq!(dark.typo.body.size, 24.);
    assert_eq!(dark.typo.body.line_height, 48.);
    // 段落间距 12 × z(24/15 = 1.6) = 19.2。
    assert!((dark.typo.block_gap - 19.2).abs() < 0.001);
}
