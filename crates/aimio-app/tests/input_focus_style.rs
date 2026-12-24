//! 输入框焦点视觉标准（Q-202）：经设计的输入框聚焦时只有 1px accent 发丝线边框，
//! 不允许出现 cpui 原生 3px 蓝色渐变焦点环。

mod common;

use common::Fixture;
use cpui::accesskit::Role;

fn is_blue(rgb: (u8, u8, u8)) -> bool {
    rgb.2 as i32 - rgb.0 as i32 > 20
}

#[test]
fn focused_text_field_has_hairline_not_native_focus_ring() {
    let fixture = Fixture::new("input-focus-style");
    let width = 1200.0;
    let mut harness = common::open(
        "settings/shortcuts",
        None,
        Some(fixture.root.clone()),
        false,
        (width as u32, 800),
    );
    let input = harness.only(Role::TextInput);
    let rect = input.rect();
    harness.click_at((rect.x + rect.w / 2.0, rect.y + rect.h / 2.0));
    harness.settle();
    assert_eq!(
        harness.focused().map(|element| element.node.role()),
        Some(Role::TextInput),
        "clicking the field focuses it"
    );

    // TextField 外壳：32 高、左右内边距 8，包住 unframed 的内层输入框。
    let inner = harness.only(Role::TextInput).rect();
    let center_y = inner.y + inner.h / 2.0;
    let outer_x = inner.x - 8.0;
    let outer_y = center_y - 16.0;

    // 外壳外 2px 处（原生 3px ring 必现的位置）不得出现蓝色：发丝线只画在外壳内 1px。
    for (x, y, label) in [
        (outer_x - 2.0, center_y, "left"),
        (outer_x + inner.w + 18.0, center_y, "right"),
        (inner.x + inner.w / 2.0, outer_y - 2.0, "top"),
        (inner.x + inner.w / 2.0, outer_y + 34.0, "bottom"),
    ] {
        let rgb = common::rgb_at(&harness, width, x, y);
        assert!(
            !is_blue(rgb),
            "no native focus ring outside the {label} edge: rgb={rgb:?} at ({x}, {y})"
        );
    }

    // 聚焦边框本身是 accent 蓝色发丝线（在外壳内 1px 处采样）。
    let edge = common::rgb_at(&harness, width, outer_x + 0.5, center_y);
    assert!(
        is_blue(edge),
        "focused frame shows the blue accent hairline: rgb={edge:?}"
    );

    drop(harness);
    let _ = std::fs::remove_dir_all(&fixture.root);
}
