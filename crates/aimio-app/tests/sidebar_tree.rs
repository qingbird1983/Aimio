//! 侧栏目录树细化（standards/07 §6）：展开/折叠高度与箭头动效、二级及更深目录的
//! 发丝竖线、一级/二级不缩进与三级 +16 缩进、官方箭头槽与图标对齐。

mod common;

use std::time::Duration;

use cpui::Rect;
use cpui_test::{Harness, Role};

fn pixel(snapshot: &cpui_render::Snapshot, width: f32, x: f32, y: f32) -> u32 {
    let scale = snapshot.width as f32 / width;
    let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
    snapshot.pixels[at] & 0x00ff_ffff
}

fn lum(rgb: u32) -> i32 {
    let (r, g, b) = ((rgb >> 16) & 0xff, (rgb >> 8) & 0xff, rgb & 0xff);
    ((r * 3 + g * 6 + b) / 10) as i32
}

/// 侧栏行内文本左缘（行内文本由官方 `ui.text` 组合，Label 节点落在行内）。
fn label_x<A: cpui::App>(harness: &Harness<A>, name: &str, row: Rect) -> f32 {
    harness
        .all(Role::Label)
        .into_iter()
        .filter(|element| {
            element.name() == Some(name)
                && element.rect().x < 280.
                && (element.rect().y - row.y).abs() < 30.
        })
        .map(|element| element.rect().x)
        .next()
        .unwrap_or_else(|| panic!("no sidebar label {name}"))
}

#[test]
fn tree_expands_with_animation_guides_and_level_indentation() {
    let width = 1100.;
    let (fixture, doc) = common::workspace("tree-refine");
    fixture.write("sub/nested/c.md", "# C\n");
    let root_name = fixture
        .root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    // 动画用例需开启 transitions（common::open 默认关动效）。
    let setup = cpui_test::Setup::new()
        .size(1100, 760)
        .theme(aimio_app::theme(false))
        .motion(true);
    let mut harness = Harness::with(
        setup,
        aimio_app::offscreen("document", Some(doc), Some(fixture.root.clone()), false),
    );
    harness.ctx.set_keymap(aimio_app::default_keymap());
    harness.settle();

    // 一级（顶部资料库分组）与二级（资料库条目）同左对齐不缩进，三级起才缩进。
    let library = harness
        .get(Role::TreeItem, common::label("sidebar-section-library"))
        .rect();
    let workspace = harness.get(Role::TreeItem, &root_name).rect();
    let a = harness.get(Role::TreeItem, "a.md").rect();
    let sub_depth2 = harness.get(Role::TreeItem, "sub").rect();
    let library_x = label_x(&harness, common::label("sidebar-section-library"), library);
    let ws_x = label_x(&harness, &root_name, workspace);
    let a_x = label_x(&harness, "a.md", a);
    let sub_x = label_x(&harness, "sub", sub_depth2);
    assert!(
        (library_x - ws_x).abs() <= 1.,
        "level 1/2 align without indent: library={library_x} workspace={ws_x}"
    );
    assert!(
        a_x - ws_x >= 14. && (a_x - sub_x).abs() <= 1.,
        "level 3 indents from level 2: workspace={ws_x} a={a_x} sub={sub_x}"
    );

    // 展开二级目录：高度动画进行中，子行高度介于 0 与完整 30 之间。
    harness.click(Role::TreeItem, "sub");
    harness.frame();
    harness.advance(Duration::from_millis(60));
    let mid = harness.get(Role::TreeItem, "b.md").rect();
    assert!(
        mid.h > 0.5 && mid.h < 28.,
        "expand should animate row height: {}",
        mid.h
    );
    harness.settle();
    let b = harness.get(Role::TreeItem, "b.md").rect();
    assert!(
        (b.h - 30.).abs() < 0.6,
        "settled row should be full height: {}",
        b.h
    );

    // 四级条目再缩进 +16（与三级文本左缘差约 16）。
    let b_x = label_x(&harness, "b.md", b);
    assert!(
        b_x - sub_x >= 14.,
        "level 4 indent: sub={sub_x} b={b_x}"
    );

    // 二级目录（资料库条目）展开后，其发丝竖线（x=44 = 14 + 8 + 14 + 18/2 - 1）在三级子行连续；
    // 三级目录 sub 展开的竖线在 x=60（44 + 16），在四级子行连续。
    let snapshot = harness.snapshot();
    let bg = lum(pixel(snapshot, width, 200., b.y + 15.));
    let ws_guide = lum(pixel(snapshot, width, 44., b.y + 15.));
    let sub_guide = lum(pixel(snapshot, width, 60., b.y + 15.));
    assert!(
        (ws_guide - bg).abs() >= 5,
        "guide hairline under expanded level-2 row: guide={ws_guide} bg={bg}"
    );
    assert!(
        (sub_guide - bg).abs() >= 5,
        "guide hairline under expanded level-3 dir: guide={sub_guide} bg={bg}"
    );

    // 折叠也带动画：中途子行仍在但高度缩小，收尾后才从树里移除。
    harness.click(Role::TreeItem, "sub");
    harness.frame();
    harness.advance(Duration::from_millis(60));
    let closing = harness.get(Role::TreeItem, "b.md").rect();
    assert!(
        closing.h > 0.5 && closing.h < 29.,
        "collapse should animate row height: {}",
        closing.h
    );
    harness.settle();
    assert!(
        harness.find(Role::TreeItem, "b.md").is_none(),
        "collapsed children disappear after the animation"
    );
}
