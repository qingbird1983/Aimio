//! Q-233：工作区彩色标识（资料库圆点 / 详情首行首字母圆角标）与工作区切换下拉面板。

mod common;

use std::path::PathBuf;

use cpui::Key;
use cpui_test::Role;

const WIDTH: f32 = 1100.;

fn root_name(path: &std::path::Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// 行内图标槽中心 x：侧栏高亮左缘 14 + 内边距 8 + 18 槽中心 9。
const ROW_SLOT_CX: f32 = 14. + 8. + 9.;

/// 菜单行图标槽中心：ROW_PAD_X 8 + 18 槽中心 9（相对菜单项矩形左缘）。
const MENU_SLOT_DX: f32 = 8. + 9.;

fn is_chromatic(rgb: (u8, u8, u8)) -> bool {
    let max = rgb.0.max(rgb.1).max(rgb.2);
    let min = rgb.0.min(rgb.1).min(rgb.2);
    max - min >= 20
}

/// 资料库列表工作区圆点与详情首行首字母徽标同色；点击详情首行展开全部工作区面板，
/// 面板项圆点同色；选择另一项切换详情页；同项/外部点击/Esc 只关闭不切换。
#[test]
fn workspace_badges_share_color_and_switcher_switches_detail() {
    let (fa, doc) = common::workspace("ws-switch-a");
    let (fb, _) = common::workspace("ws-switch-b");
    let (root_a, root_b) = (fa.root.clone(), fb.root.clone());
    let (name_a, name_b) = (root_name(&root_a), root_name(&root_b));
    let joined = PathBuf::from(format!("{};{}", root_a.display(), root_b.display()));
    let mut harness = common::open("document", Some(doc), Some(joined), false, (1100, 760));

    // 资料库列表：两个工作区行前都是低饱和彩色圆点，且颜色不同。
    let row_a = harness.get(Role::TreeItem, &name_a).rect();
    let row_b = harness.get(Role::TreeItem, &name_b).rect();
    let dot_a = common::rgb_at(&harness, WIDTH, ROW_SLOT_CX, row_a.y + row_a.h / 2.);
    let dot_b = common::rgb_at(&harness, WIDTH, ROW_SLOT_CX, row_b.y + row_b.h / 2.);
    assert!(is_chromatic(dot_a), "workspace A dot is colored: {dot_a:?}");
    assert!(is_chromatic(dot_b), "workspace B dot is colored: {dot_b:?}");
    assert_ne!(dot_a, dot_b, "distinct workspaces get distinct colors");

    // 点击工作区 A 进入详情页：首行是取首字母的圆角彩色标，底色与列表圆点同色。
    harness.click(Role::TreeItem, &name_a);
    common::wait_idle(&mut harness, common::WAIT_MS);
    let detail_a = harness.get(Role::TreeItem, &name_a).rect();
    let cy = detail_a.y + detail_a.h / 2.;
    let badge_a = common::rgb_at(&harness, WIDTH, ROW_SLOT_CX - 6., cy - 6.);
    let badge_a_bottom = common::rgb_at(&harness, WIDTH, ROW_SLOT_CX - 6., cy + 6.);
    assert_eq!(badge_a, dot_a, "detail badge shares the library dot color");
    assert_eq!(badge_a_bottom, dot_a, "badge bottom corner is filled too");
    // 徽标 18×18 圆角方块：中心附近有白色首字母墨迹（与底色不同）。
    assert!(
        (-4..=4).any(|dx| {
            let px = common::rgb_at(&harness, WIDTH, ROW_SLOT_CX + dx as f32, cy);
            px.0 > 200 && px.1 > 200 && px.2 > 200
        }),
        "initial glyph inside the badge should be light ink"
    );

    // 点详情首行打开工作区切换面板：两项都列出，每项图标槽圆点与各自列表圆点同色。
    harness.click(Role::TreeItem, &name_a);
    harness.settle();
    let item_a = harness.get(Role::MenuItem, &name_a).rect();
    let item_b = harness.get(Role::MenuItem, &name_b).rect();
    let menu_dot_a = common::rgb_at(
        &harness,
        WIDTH,
        item_a.x + MENU_SLOT_DX,
        item_a.y + item_a.h / 2.,
    );
    let menu_dot_b = common::rgb_at(
        &harness,
        WIDTH,
        item_b.x + MENU_SLOT_DX,
        item_b.y + item_b.h / 2.,
    );
    assert_eq!(menu_dot_a, dot_a, "menu dot A matches its workspace color");
    assert_eq!(menu_dot_b, dot_b, "menu dot B matches its workspace color");

    // 选择当前工作区 A：仅关闭面板，不切换。
    harness.click(Role::MenuItem, &name_a);
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, &name_a).is_none(),
        "same-workspace pick closes the menu"
    );
    assert!(
        harness.find(Role::TreeItem, &name_a).is_some(),
        "still on workspace A detail"
    );

    // 再次打开，选择 B：切到 B 的详情页，首行徽标为 B 的颜色。
    harness.click(Role::TreeItem, &name_a);
    harness.settle();
    harness.click(Role::MenuItem, &name_b);
    common::wait_idle(&mut harness, common::WAIT_MS);
    assert!(
        harness.find(Role::TreeItem, &name_b).is_some(),
        "switched to workspace B detail"
    );
    assert!(
        harness.find(Role::TreeItem, &name_a).is_none(),
        "workspace A tree is gone"
    );
    let detail_b = harness.get(Role::TreeItem, &name_b).rect();
    let badge_b = common::rgb_at(
        &harness,
        WIDTH,
        ROW_SLOT_CX - 6.,
        detail_b.y + detail_b.h / 2. - 6.,
    );
    assert_eq!(
        badge_b, dot_b,
        "switched detail badge uses workspace B color"
    );

    // Esc 关闭下拉。
    harness.click(Role::TreeItem, &name_b);
    harness.settle();
    harness.get(Role::MenuItem, &name_a);
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, &name_a).is_none(),
        "Esc closes the switcher"
    );

    // 外部点击关闭下拉，不触发切页。
    harness.click(Role::TreeItem, &name_b);
    harness.settle();
    harness.get(Role::MenuItem, &name_b);
    harness.click_at((900., 500.));
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, &name_b).is_none(),
        "outside click closes the switcher"
    );
    assert!(
        harness.find(Role::TreeItem, &name_b).is_some(),
        "outside click keeps workspace B detail"
    );
}
