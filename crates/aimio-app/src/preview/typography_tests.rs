//! `ReadingStyle` 适配测试（规格表数值测试已随真源迁入 `aimio-markdown::render`）。

use super::*;

#[test]
fn reading_style_adapter_builds_from_core_spec_and_palette() {
    let style = ReadingStyle::with_defaults(false);
    assert!(!style.is_dark);
    assert_eq!(style.typo.body.size, 16.);
    assert!(style.highlight_bg.a > 0.);
    assert!(!style.still && style.content_width == 0.0);
    let dark = ReadingStyle::new(true, 24, 2.0);
    assert!(dark.is_dark);
    assert_eq!(dark.typo.body.size, 24.);
    assert_eq!(dark.typo.body.line_height, 48.);
}
