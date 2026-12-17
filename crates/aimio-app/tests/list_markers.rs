//! 列表标记渲染（ArcMD 口径）：嵌套圆点/方块与数字/字母/罗马序号、24z 缩进、首行对齐。

mod common;

use cpui_test::{Harness, Role};

fn rect_of(harness: &Harness<impl cpui::App>, name: &str) -> cpui_render::Rect {
    harness.get(Role::Label, name).rect()
}

#[test]
fn nested_lists_use_arcmd_markers_and_keep_indent() {
    let markdown = "\
- 第一项
- 第二项
- 第三项
  - 嵌套 3.1
  - 嵌套 3.2
    - 无序深层 3.2.1
    - 无序深层 3.2.2
- 第四项

1. 第一步
2. 第二步
3. 第三步
   1. 嵌套有序 3.1
   2. 嵌套有序 3.2
      1. 更深层 3.2.1
      2. 更深层 3.2.2
4. 第四步
";
    let (fixture, doc) = common::with_doc("list-markers", markdown);
    let harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1000, 800),
    );

    // 无序与有序每级缩进 24px（ArcMD 24z），文本左对齐同一列。
    for (outer, nested, deeper) in [
        ("第一项", "嵌套 3.1", "无序深层 3.2.1"),
        ("第一步", "嵌套有序 3.1", "更深层 3.2.1"),
    ] {
        let x0 = rect_of(&harness, outer).x;
        let x1 = rect_of(&harness, nested).x;
        let x2 = rect_of(&harness, deeper).x;
        assert!((x1 - x0 - 24.0).abs() < 0.5, "{outer}: {x0} -> {x1}");
        assert!((x2 - x1 - 24.0).abs() < 0.5, "{nested}: {x1} -> {x2}");
    }

    // 有序列表按层级显示 1. / a. / i.；标记首行顶对齐（含嵌套子列表的项不垂直居中）。
    for (label, text) in [
        ("1.", "第一步"),
        ("2.", "第二步"),
        ("3.", "第三步"),
        ("4.", "第四步"),
        ("a.", "嵌套有序 3.1"),
        ("b.", "嵌套有序 3.2"),
        ("i.", "更深层 3.2.1"),
        ("ii.", "更深层 3.2.2"),
    ] {
        let marker = rect_of(&harness, label);
        let line = rect_of(&harness, text);
        assert!(
            (marker.y - line.y).abs() < 0.5,
            "marker {label:?} y={} should align with {text:?} y={}",
            marker.y,
            line.y
        );
    }

    // 无序标记自绘：顶层实心圆中心为 marker 色，二级空心圆中心为底色，三级实心方块中心为 marker 色。
    let marker_blue = (0x14u8, 0x56u8, 0xf0u8);
    let center = |text: &str| {
        let line = rect_of(&harness, text);
        let x = (line.x - 17.25).round();
        let y = (line.y + line.h / 2.0).round();
        common::rgb_at(&harness, 1000.0, x, y)
    };
    let close = |actual: (u8, u8, u8), expected: (u8, u8, u8)| {
        (actual.0 as i16 - expected.0 as i16).abs() <= 8
            && (actual.1 as i16 - expected.1 as i16).abs() <= 8
            && (actual.2 as i16 - expected.2 as i16).abs() <= 8
    };
    assert!(
        close(center("第一项"), marker_blue),
        "top-level bullet should be filled marker color: {:?}",
        center("第一项")
    );
    let nested = center("嵌套 3.1");
    assert!(
        !close(nested, marker_blue),
        "second-level circle should be hollow: {nested:?}"
    );
    assert!(
        close(center("无序深层 3.2.1"), marker_blue),
        "third-level square should be filled marker color: {:?}",
        center("无序深层 3.2.1")
    );
    let _ = fixture;
}

#[test]
fn ordered_markers_right_align_and_text_column_stays_fixed() {
    let markdown = (1..=12)
        .map(|n| format!("{n}. 条目{n}\n"))
        .collect::<String>();
    let (fixture, doc) = common::with_doc("list-markers-wide", &markdown);
    let harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1000, 900),
    );
    let mut text_x: Option<f32> = None;
    let mut marker_right: Option<f32> = None;
    for n in 1..=12 {
        let text = rect_of(&harness, &format!("条目{n}"));
        let marker = rect_of(&harness, &format!("{n}."));
        let x = *text_x.get_or_insert(text.x);
        assert!(
            (text.x - x).abs() < 0.5,
            "text column moved at {n}: {x} -> {}",
            text.x
        );
        let right = marker.x + marker.w;
        let expected = *marker_right.get_or_insert(right);
        assert!(
            (right - expected).abs() < 0.5,
            "ordered marker {n}. right edge {} != {expected}",
            right
        );
    }
    let _ = fixture;
}
