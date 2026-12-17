//! 侧栏目录树细化（standards/07 §6）：展开/折叠高度与三角旋转动效、二级及更深目录的
//! 发丝竖线、一级/二级不缩进与三级 +16 缩进、悬停图标换三角。

mod common;

use std::time::Duration;

use cpui::Rect;
use cpui_test::Role;

fn pixel(snapshot: &cpui_render::Snapshot, width: f32, x: f32, y: f32) -> u32 {
    let scale = snapshot.width as f32 / width;
    let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
    snapshot.pixels[at] & 0x00ff_ffff
}

fn lum(rgb: u32) -> i32 {
    let (r, g, b) = ((rgb >> 16) & 0xff, (rgb >> 8) & 0xff, rgb & 0xff);
    ((r * 3 + g * 6 + b) / 10) as i32
}

/// 行内图标最左墨迹列：按列统计深色像素（至少 2 个，排除 1px 发丝竖线）。
fn icon_left(snapshot: &cpui_render::Snapshot, width: f32, row: Rect) -> i32 {
    for x in 20..(row.x + 120.) as i32 {
        let mut count = 0;
        for y in ((row.y + 4.) as i32)..((row.y + row.h - 4.) as i32) {
            if lum(pixel(snapshot, width, x as f32, y as f32)) < 190 {
                count += 1;
            }
        }
        if count >= 2 {
            return x;
        }
    }
    panic!("no icon ink found in {row:?}");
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
    let mut harness = cpui_test::Harness::with(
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
    let snapshot = harness.snapshot();
    let library_icon_left = icon_left(snapshot, width, library);
    let ws_icon_left = icon_left(snapshot, width, workspace);
    let a_icon_left = icon_left(snapshot, width, a);
    let sub_icon_left = icon_left(snapshot, width, sub_depth2);
    assert!(
        (library_icon_left - ws_icon_left).abs() <= 1,
        "level 1/2 align without indent: library={library_icon_left} workspace={ws_icon_left}"
    );
    assert!(
        a_icon_left - ws_icon_left >= 14 && (a_icon_left - sub_icon_left).abs() <= 1,
        "level 3 indents from level 2: workspace={ws_icon_left} a={a_icon_left} sub={sub_icon_left}"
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

    // 四级条目再缩进 +16（与三级图标左缘差约 16）。
    let snapshot = harness.snapshot();
    let b_icon_left = icon_left(snapshot, width, b);
    assert!(
        b_icon_left - sub_icon_left >= 14,
        "level 4 indent: sub={sub_icon_left} b={b_icon_left}"
    );

    // 二级目录（资料库条目）展开后，其箭头下方发丝竖线（x=31 = 22 + 18/2）在三级子行连续；
    // 三级目录 sub 展开的竖线在 x=47（38 + 18/2），在四级子行连续。
    let bg = lum(pixel(snapshot, width, 200., b.y + 15.));
    let ws_guide = lum(pixel(snapshot, width, 31., b.y + 15.));
    let sub_guide = lum(pixel(snapshot, width, 47., b.y + 15.));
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
