//! 侧栏目录树细化（standards/07 §6）：展开/折叠高度与三角旋转动效、二级及更深目录的
//! 发丝竖线、一级/二级不缩进与三级 +16 缩进、悬停图标换三角。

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

/// 行内图标墨迹中心的横坐标：自首个相邻两列深色的位置起连续扫（3px 空隙为止），
/// 取区间中点（Q-233：工作区圆点/首字母徽标在 18px 图标槽内居中，以中心对齐）。
fn icon_center(snapshot: &cpui_render::Snapshot, width: f32, row: Rect) -> i32 {
    let dark = |x: i32| {
        ((row.y + 4.) as i32..(row.y + row.h - 4.) as i32)
            .filter(|&y| lum(pixel(snapshot, width, x as f32, y as f32)) < 190)
            .count()
    };
    let limit = (row.x + 120.) as i32;
    // 从高亮左缘 14 起扫（彩标左缘 = 高亮 + 2，Q-236 二轮），普通行图标墨迹在 24 之后不受影响。
    let start = (14..limit)
        .find(|&x| dark(x) >= 2 && dark(x + 1) >= 2)
        .unwrap_or_else(|| panic!("no icon ink found in {row:?}"));
    let mut end = start;
    let mut gap = 0;
    for x in start..limit {
        if dark(x) >= 1 {
            end = x;
            gap = 0;
        } else {
            gap += 1;
            if gap >= 3 {
                break;
            }
        }
    }
    (start + end) / 2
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

    // 资料库列表展开只列工作区名：与顶部资料库分组同左对齐不缩进，无文件树子项。
    let library = harness
        .get(Role::TreeItem, common::label("sidebar-section-library"))
        .rect();
    let workspace_name = harness.get(Role::TreeItem, &root_name).rect();
    let snapshot = harness.snapshot();
    let library_icon_left = icon_center(snapshot, width, library);
    let workspace_icon_left = icon_center(snapshot, width, workspace_name);
    assert!(
        (library_icon_left - workspace_icon_left).abs() <= 2,
        "level 1/2 align without indent: library={library_icon_left} workspace={workspace_icon_left}"
    );
    assert!(
        harness.find(Role::TreeItem, "a.md").is_none(),
        "library list has no file tree rows"
    );

    // 点工作区名进入详情页：左栏切该工作区文件树（首行工作区名 + 根目录条目）。
    harness.click(Role::TreeItem, &root_name);
    // 移开指针，避免停留在某个目录行上把它悬停成旋转三角（不是图标）。
    harness.move_to((800., 400.));
    harness.settle();
    let workspace = harness.get(Role::TreeItem, &root_name).rect();
    let a = harness.get(Role::TreeItem, "a.md").rect();
    let sub_depth2 = harness.get(Role::TreeItem, "sub").rect();
    let snapshot = harness.snapshot();
    let ws_icon_left = icon_center(snapshot, width, workspace);
    let a_icon_left = icon_center(snapshot, width, a);
    let sub_icon_left = icon_center(snapshot, width, sub_depth2);
    // 首行彩标 24、左缘 = 高亮 + 2（Q-236 二轮）：墨迹中心比普通文件图标左移约 3px；
    // 文件行图标仍与资料库分组行同中心。
    assert!(
        library_icon_left - ws_icon_left >= 2 && library_icon_left - ws_icon_left <= 4,
        "initial badge sits closer to the highlight left edge: library={library_icon_left} workspace={ws_icon_left}"
    );
    assert!(
        (a_icon_left - library_icon_left).abs() <= 2 && (a_icon_left - sub_icon_left).abs() <= 2,
        "detail root entries align with the section rows: library={library_icon_left} a={a_icon_left} sub={sub_icon_left}"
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

    // 子目录条目再缩进 +16（与根目录层图标左缘差约 16）。
    let snapshot = harness.snapshot();
    let b_icon_left = icon_center(snapshot, width, b);
    assert!(
        b_icon_left - sub_icon_left >= 14,
        "subdirectory children indent from the root layer: sub={sub_icon_left} b={b_icon_left}"
    );

    // 根目录层不缩进、无引导竖线；展开的 sub（根层目录）其子行在 sub 图标列（x=30）
    // 出现一条发丝竖线（更深一层竖线由模型单测 guides 断言：仅 [(1, 1.)]）。
    let bg = lum(pixel(snapshot, width, 200., b.y + 15.));
    let sub_guide = lum(pixel(snapshot, width, 30., b.y + 15.));
    assert!(
        (sub_guide - bg).abs() >= 5,
        "guide hairline under expanded root-layer dir: guide={sub_guide} bg={bg}"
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

fn color_diff(a: u32, b: u32) -> i32 {
    let channel = |c: u32, shift: u32| ((c >> shift) & 0xff) as i32;
    (channel(a, 16) - channel(b, 16)).abs()
        + (channel(a, 8) - channel(b, 8)).abs()
        + (channel(a, 0) - channel(b, 0)).abs()
}

/// 像素自检：树行图标槽与文字在同一行内垂直居中对齐（亮/暗主题；选中/未选中行）。
#[test]
fn tree_row_icons_and_labels_align_vertically() {
    let width = 1100.;
    let (fixture, doc) = common::workspace("tree-align");
    for dark in [false, true] {
        let setup = cpui_test::Setup::new()
            .size(1100, 760)
            .theme(aimio_app::theme(dark));
        let mut harness = Harness::with(
            setup,
            aimio_app::offscreen(
                "document",
                Some(doc.clone()),
                Some(fixture.root.clone()),
                dark,
            ),
        );
        harness.ctx.set_keymap(aimio_app::default_keymap());
        common::wait_idle(&mut harness, common::WAIT_MS);
        let check = |harness: &Harness<aimio_app::Offscreen>, name: &str, slot_left: f32| {
            let snapshot = harness.snapshot();
            let row = harness.get(Role::TreeItem, name).rect();
            let bg = pixel(snapshot, width, row.x + 200., row.y + row.h / 2.);
            let ink_mid = |x0: f32, x1: f32| -> f32 {
                let ys: Vec<f32> = ((row.y as i32)..(row.y + row.h) as i32)
                    .map(|y| y as f32)
                    .filter(|&y| {
                        (x0 as i32..x1 as i32)
                            .filter(|&x| color_diff(pixel(snapshot, width, x as f32, y), bg) > 60)
                            .count()
                            >= 2
                    })
                    .collect();
                assert!(!ys.is_empty(), "dark={dark} {name}: no ink in {x0}..{x1}");
                (ys[0] + ys[ys.len() - 1]) / 2.
            };
            let icon = ink_mid(row.x + slot_left, row.x + slot_left + 18.);
            let text = ink_mid(row.x + slot_left + 22., row.x + slot_left + 120.);
            assert!(
                (icon - text).abs() <= 1.5,
                "dark={dark} {name}: icon mid={icon} label mid={text}"
            );
        };
        // 资料库列表：分区头与工作区名同列（主页入口已移到左上按钮组）。
        check(&harness, common::label("sidebar-section-library"), 22.);
        let root_name = fixture
            .root
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        check(&harness, &root_name, 22.);
        // 工作区详情侧栏：根目录条目与工作区名同列（不缩进）。
        harness.click(Role::TreeItem, &root_name);
        harness.settle();
        check(&harness, "sub", 22.);
        check(&harness, "a.md", 22.);
    }
}
