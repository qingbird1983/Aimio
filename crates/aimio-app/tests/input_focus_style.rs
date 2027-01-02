//! 输入框焦点视觉标准（Q-202）：经设计的输入框聚焦时只有 1px accent 发丝线边框，
//! 不允许出现 cpui 原生 3px 蓝色渐变焦点环。

mod common;

use common::Fixture;
use cpui::Key;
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

fn tab_to(
    harness: &mut cpui_test::Harness<aimio_app::Offscreen>,
    mut pick: impl FnMut(&cpui_test::Element) -> bool,
) -> cpui_test::Element {
    for _ in 0..80 {
        harness.key(Key::Tab);
        harness.settle();
        if let Some(element) = harness.focused()
            && pick(&element)
        {
            return element;
        }
    }
    panic!("could not reach the target control with Tab");
}

fn assert_hairline_ring(
    harness: &cpui_test::Harness<aimio_app::Offscreen>,
    width: f32,
    rect: cpui::Rect,
) {
    let cy = rect.y + rect.h / 2.0;
    for dx in -5..=-2 {
        let rgb = common::rgb_at(harness, width, rect.x + dx as f32, cy);
        assert!(
            !is_blue(rgb),
            "ring must be a 1px hairline, found blue {dx}px outside the left edge: rgb={rgb:?}"
        );
    }
    let ring = common::rgb_at(harness, width, rect.x - 1.0, cy);
    assert!(
        is_blue(ring),
        "keyboard focus shows the accent hairline outside the left edge: rgb={ring:?}"
    );
}

#[test]
fn native_button_keyboard_focus_uses_blue_hairline() {
    let fixture = Fixture::new("focus-ring-native");
    let width = 1200.0;
    let mut harness = common::open(
        "settings/shortcuts",
        None,
        Some(fixture.root.clone()),
        false,
        (width as u32, 800),
    );
    let button = tab_to(&mut harness, |el| {
        el.node.role() == Role::Button && el.name() == Some("Ctrl+N")
    });
    assert_hairline_ring(&harness, width, button.rect());
}

#[test]
fn custom_nav_keyboard_focus_uses_blue_hairline() {
    let fixture = Fixture::new("focus-ring-custom");
    let width = 1200.0;
    let mut harness = common::open(
        "settings",
        None,
        Some(fixture.root.clone()),
        false,
        (width as u32, 800),
    );
    let row = tab_to(&mut harness, |el| {
        el.node.role() == Role::Link && el.name() == Some("通用")
    });
    assert_hairline_ring(&harness, width, row.rect());
}

/// 自研图标/品牌下拉（启动时打开等）与原生 `ui.select` 同款键盘焦点发丝环，
/// 展开时触发框 1px 边框变 accent（原生 select 的展开态）。
#[test]
fn self_built_dropdown_focus_and_open_border_match_native_select() {
    let fixture = Fixture::new("focus-ring-select");
    let width = 1200.0;
    let mut harness = common::open(
        "settings",
        None,
        Some(fixture.root.clone()),
        false,
        (width as u32, 800),
    );

    // 原生下拉：键盘焦点 1px accent 环，展开后边框变为 accent 发丝线。
    let native = tab_to(&mut harness, |el| el.node.role() == Role::ComboBox);
    assert_hairline_ring(&harness, width, native.rect());
    harness.key(Key::Enter);
    harness.settle();
    let native_rect = native.rect();
    let native_edge = common::rgb_at(
        &harness,
        width,
        native_rect.x + 0.5,
        native_rect.y + native_rect.h / 2.0,
    );
    assert!(
        is_blue(native_edge),
        "open native select border is accent: rgb={native_edge:?}"
    );
    harness.key(Key::Escape);
    harness.settle();

    // 自研下拉：同样的发丝焦点环与展开边框。
    let trigger = tab_to(&mut harness, |el| {
        el.node.role() == Role::Button && el.name() == Some("主页")
    });
    assert_hairline_ring(&harness, width, trigger.rect());
    harness.key(Key::Enter);
    harness.settle();
    let trigger_rect = trigger.rect();
    let trigger_edge = common::rgb_at(
        &harness,
        width,
        trigger_rect.x + 0.5,
        trigger_rect.y + trigger_rect.h / 2.0,
    );
    assert!(
        is_blue(trigger_edge),
        "open self-built select border is accent like native: rgb={trigger_edge:?}"
    );
    drop(harness);
    let _ = std::fs::remove_dir_all(&fixture.root);
}

/// G-02：原生开关走同一份主题 ring/focus_ring_width，键盘焦点是 1px accent 发丝线。
#[test]
fn native_switch_keyboard_focus_uses_blue_hairline() {
    let fixture = Fixture::new("focus-ring-switch");
    let width = 1200.0;
    let mut harness = common::open(
        "settings/appearance",
        None,
        Some(fixture.root.clone()),
        false,
        (width as u32, 800),
    );
    let switch = tab_to(&mut harness, |el| {
        el.node.role() == Role::Switch && el.name() == Some("显示 Markdown 标记")
    });
    // cpui 0.5 起无标签开关的命中矩形是 track 向外扩 8 的居中目标（焦点环仍围 track 画，
    // 落在扩展矩形内部）；按 track 左右边缘处的发丝线验证 1px accent 环。
    let rect = switch.rect();
    let cy = rect.y + rect.h / 2.0;
    let ring_x = (0..rect.w as i32)
        .map(|dx| rect.x + dx as f32)
        .find(|&x| is_blue(common::rgb_at(&harness, width, x, cy)))
        .expect("switch focus ring inside its target");
    let ring = common::rgb_at(&harness, width, ring_x, cy);
    assert!(
        is_blue(ring),
        "keyboard focus shows the accent hairline: rgb={ring:?} at x={ring_x}"
    );
    for dx in [-2.0, -1.0] {
        let rgb = common::rgb_at(&harness, width, ring_x + dx, cy);
        assert!(
            !is_blue(rgb),
            "switch focus ring is a 1px hairline, blue found at dx={dx}: rgb={rgb:?}"
        );
    }
    drop(harness);
    let _ = std::fs::remove_dir_all(&fixture.root);
}
