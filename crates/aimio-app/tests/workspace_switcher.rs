//! Q-233/Q-234：工作区彩色标识、切换下拉（过滤当前项 + 胶囊锚定）与详情首行工具区。

mod common;

use std::path::{Path, PathBuf};

use cpui::{Key, Rect, Shortcut};
use cpui_test::{Harness, Role};

const WIDTH: f32 = 1100.;

fn root_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// 行内图标槽中心 x：侧栏高亮左缘 14 + 内边距 8 + 18 槽中心 9。
const ROW_SLOT_CX: f32 = 14. + 8. + 9.;

/// 菜单行图标槽中心：ROW_PAD_X 8 + 18 槽中心 9（相对菜单项矩形左缘）。
const MENU_SLOT_DX: f32 = 8. + 9.;
/// 菜单面板内边距（PANEL_PAD）：面板左缘 = 菜单项矩形左缘 − 4。
const PANEL_PAD: f32 = 4.;

fn is_chromatic(rgb: (u8, u8, u8)) -> bool {
    let max = rgb.0.max(rgb.1).max(rgb.2);
    let min = rgb.0.min(rgb.1).min(rgb.2);
    max - min >= 20
}

/// 悬停时详情首行胶囊底色的右端（逻辑 x）：取行顶下 4px 一行避开文字/徽标/图标墨迹，
/// 从左缘 14 扫到行右，记录最后一个非背景色像素；按钮图标不落在这条线上。
fn pill_right_edge(harness: &Harness<impl cpui::App>, row: Rect) -> f32 {
    let y = row.y + 4.;
    let bg = common::rgb_at(harness, WIDTH, row.x + row.w - 6., y);
    let mut last = None;
    let mut x = 14.;
    while x <= row.w - 2. {
        if common::rgb_at(harness, WIDTH, row.x + x, y) != bg {
            last = Some(x);
        }
        x += 1.;
    }
    last.expect("detail pill highlight is visible")
}

/// 详情首行工具区里的按钮（侧栏内、顶栏以下；与顶栏「更多」等同名按钮区分）。
fn detail_tool_button(harness: &Harness<impl cpui::App>, label: &str) -> Rect {
    harness
        .all(Role::Button)
        .into_iter()
        .filter(|item| item.name() == Some(label) && item.rect().x < 280. && item.rect().y > 48.)
        .min_by(|a, b| a.rect().y.total_cmp(&b.rect().y))
        .unwrap_or_else(|| panic!("detail toolbar button `{label}` not found"))
        .rect()
}

fn click_detail_button<A: cpui::App>(harness: &mut Harness<A>, label: &str) {
    let rect = detail_tool_button(harness, label);
    harness.click_at((rect.x + rect.w / 2., rect.y + rect.h / 2.));
}

fn button_pixels(harness: &Harness<impl cpui::App>, rect: Rect) -> Vec<(u8, u8, u8)> {
    let mut out = Vec::new();
    let mut y = rect.y;
    while y <= rect.y + rect.h {
        let mut x = rect.x;
        while x <= rect.x + rect.w {
            out.push(common::rgb_at(harness, WIDTH, x, y));
            x += 1.;
        }
        y += 1.;
    }
    out
}

/// 资料库列表工作区圆点与详情首行首字母徽标同色；切换面板不列当前工作区、
/// 左缘与胶囊底色左对齐（14）；选择另一项切到其详情页；Esc/外部点击只关闭。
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
    assert!(
        (-4..=4).any(|dx| {
            let px = common::rgb_at(&harness, WIDTH, ROW_SLOT_CX + dx as f32, cy);
            px.0 > 200 && px.1 > 200 && px.2 > 200
        }),
        "initial glyph inside the badge should be light ink"
    );

    // 点详情首行打开切换面板：当前 A 不列出，只列 B；面板左缘与胶囊底色左对齐（14）。
    harness.click(Role::TreeItem, &name_a);
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, &name_a).is_none(),
        "current workspace is not listed in the switcher"
    );
    let item_b = harness.get(Role::MenuItem, &name_b).rect();
    assert!(
        (item_b.x - PANEL_PAD - 14.).abs() < 0.6,
        "switcher panel aligns with the pill left edge: panel left={}",
        item_b.x - PANEL_PAD
    );
    let menu_dot_b = common::rgb_at(
        &harness,
        WIDTH,
        item_b.x + MENU_SLOT_DX,
        item_b.y + item_b.h / 2.,
    );
    assert_eq!(menu_dot_b, dot_b, "menu dot B matches its workspace color");

    // 选择 B：切到 B 的详情页，首行徽标为 B 的颜色；面板此时只列 A。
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

    harness.click(Role::TreeItem, &name_b);
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, &name_b).is_none(),
        "current B is hidden from its own switcher"
    );
    let item_a = harness.get(Role::MenuItem, &name_a).rect();
    let menu_dot_a = common::rgb_at(
        &harness,
        WIDTH,
        item_a.x + MENU_SLOT_DX,
        item_a.y + item_a.h / 2.,
    );
    assert_eq!(menu_dot_a, dot_a, "menu dot A matches its workspace color");

    // Esc 关闭下拉。
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, &name_a).is_none(),
        "Esc closes the switcher"
    );

    // 外部点击关闭下拉，不触发切页。
    harness.click(Role::TreeItem, &name_b);
    harness.settle();
    harness.get(Role::MenuItem, &name_a);
    harness.click_at((900., 500.));
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, &name_a).is_none(),
        "outside click closes the switcher"
    );
    assert!(
        harness.find(Role::TreeItem, &name_b).is_some(),
        "outside click keeps workspace B detail"
    );
}

/// 胶囊底色宽度随工作区名长短变化，且不铺到右侧工具区。
#[test]
fn workspace_detail_pill_width_follows_name_length() {
    let fixture = common::Fixture::new("ws-pill");
    let short = fixture.root.join("a");
    let long = fixture.root.join("a-very-long-workspace-name-for-pill");
    std::fs::create_dir_all(&short).expect("mkdir short");
    std::fs::create_dir_all(&long).expect("mkdir long");
    let doc = short.join("doc.md");
    std::fs::write(&doc, "# Doc\n").expect("write doc");
    let joined = PathBuf::from(format!("{};{}", short.display(), long.display()));
    let mut harness = common::open("document", Some(doc), Some(joined), false, (1100, 760));

    harness.click(Role::TreeItem, "a");
    common::wait_idle(&mut harness, common::WAIT_MS);
    let row = harness.get(Role::TreeItem, "a").rect();
    harness.move_to((100., row.y + row.h / 2.));
    harness.settle();
    let short_right = pill_right_edge(&harness, row);
    assert!(
        short_right < row.w - 100.,
        "short workspace pill stays compact: right={short_right}"
    );

    // 通过切换面板进入长名工作区（面板过滤当前短名项）。
    harness.click(Role::TreeItem, "a");
    harness.settle();
    let long_name = root_name(&long);
    harness.click(Role::MenuItem, &long_name);
    common::wait_idle(&mut harness, common::WAIT_MS);
    let row = harness.get(Role::TreeItem, &long_name).rect();
    harness.move_to((100., row.y + row.h / 2.));
    harness.settle();
    let long_right = pill_right_edge(&harness, row);
    assert!(
        long_right > short_right + 20.,
        "longer workspace name gets a wider pill: short={short_right} long={long_right}"
    );
    assert!(
        long_right < row.w - 80.,
        "pill clamps before the header toolbar instead of filling the row: right={long_right}"
    );
}

/// 首行右侧工具区：折叠所有目录、三点菜单四项（新建文件/新建文件夹/复制路径/打开资源管理器）、
/// 刷新按钮重扫当前工作区。
#[test]
fn detail_header_toolbar_collapses_creates_and_refreshes() {
    let (fa, doc) = common::workspace("ws-tools-a");
    let (fb, _) = common::workspace("ws-tools-b");
    let root = fa.root.clone();
    let root_b = fb.root.clone();
    let name_a = root_name(&root);
    let name_b = root_name(&root_b);
    let joined = PathBuf::from(format!("{};{}", root.display(), root_b.display()));
    let mut harness = common::open("document", Some(doc), Some(joined), false, (1100, 760));
    harness.click(Role::TreeItem, &name_a);
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 三个工具按钮：刷新 / 折叠所有目录 / 更多。
    for label in [
        common::label("workspace-refresh"),
        common::label("workspace-collapse-all"),
        common::label("menu-more"),
    ] {
        detail_tool_button(&harness, label);
    }

    // 折叠所有目录：先展开 sub，再点折叠按钮 → 子文件消失、根文件仍在；不打开切换面板。
    harness.click(Role::TreeItem, "sub");
    harness.settle();
    harness.get(Role::TreeItem, "b.md");
    click_detail_button(&mut harness, common::label("workspace-collapse-all"));
    harness.settle();
    assert!(
        harness.find(Role::TreeItem, "b.md").is_none(),
        "all expanded directories collapse to the flat root"
    );
    harness.get(Role::TreeItem, "sub");
    harness.get(Role::TreeItem, "a.md");
    assert!(
        harness.find(Role::MenuItem, &name_b).is_none(),
        "collapse button does not open the workspace switcher"
    );

    // 三点菜单：四项常见动作都在。
    click_detail_button(&mut harness, common::label("menu-more"));
    harness.settle();
    for key in [
        "workspace-new-file",
        "workspace-new-folder",
        "workspace-copy-dir-path",
        "workspace-open-in-explorer",
    ] {
        harness.get(Role::MenuItem, common::label(key));
    }

    // 新建文件夹：落在当前工作区根目录并出现在侧栏树。
    harness.click(Role::MenuItem, common::label("workspace-new-folder"));
    common::wait_until(
        &mut harness,
        common::WAIT_MS,
        "new folder appears in detail tree",
        |h| h.find(Role::TreeItem, "新建文件夹").is_some(),
    );
    assert!(
        root.join("新建文件夹").is_dir(),
        "folder created in workspace root"
    );

    // 新建文件：内存草稿落在当前工作区根；Ctrl+S 后写盘。
    click_detail_button(&mut harness, common::label("menu-more"));
    harness.settle();
    harness.click(Role::MenuItem, common::label("workspace-new-file"));
    harness.settle();
    let draft = root.join("未命名.md");
    assert!(
        !draft.exists(),
        "new file is an in-memory draft until saved"
    );
    let _ = harness.shortcut(Shortcut::command('s'));
    harness.settle();
    assert!(
        draft.is_file(),
        "saving the draft writes the new file into the workspace root"
    );

    // 刷新：磁盘新增文件后点刷新按钮，重扫后新文件出现在详情树。
    std::fs::write(root.join("refreshed.md"), "# Refreshed\n").expect("write refreshed");
    click_detail_button(&mut harness, common::label("workspace-refresh"));
    common::wait_until(
        &mut harness,
        common::WAIT_MS,
        "refresh rescans the workspace",
        |h| h.find(Role::TreeItem, "refreshed.md").is_some(),
    );
}

/// 刷新按钮点击后图标旋转一圈（开启动效），转动中像素不同于静止，结束后回到静止形状。
#[test]
fn refresh_button_spins_when_clicked() {
    let (fixture, doc) = common::workspace("ws-spin");
    let name = root_name(&fixture.root);
    let setup = cpui_test::Setup::new()
        .size(1100, 760)
        .theme(aimio_app::theme(false))
        .motion(true);
    let mut harness = Harness::with(
        setup,
        aimio_app::offscreen("document", Some(doc), Some(fixture.root.clone()), false),
    );
    harness.ctx.set_keymap(aimio_app::default_keymap());
    common::wait_idle(&mut harness, common::WAIT_MS);
    harness.click(Role::TreeItem, &name);
    common::wait_idle(&mut harness, common::WAIT_MS);

    let btn = detail_tool_button(&harness, common::label("workspace-refresh"));
    let center = (btn.x + btn.w / 2., btn.y + btn.h / 2.);
    harness.move_to(center);
    harness.settle();
    let base = button_pixels(&harness, btn);

    harness.click_at(center);
    harness.frame();
    harness.advance(std::time::Duration::from_millis(120));
    let mid = button_pixels(&harness, btn);
    assert_ne!(mid, base, "refresh icon rotates while spinning");

    harness.settle();
    let settled = button_pixels(&harness, btn);
    assert_eq!(settled, base, "spin finishes at the resting refresh icon");
}
