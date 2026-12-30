//! 菜单「定位到侧栏」(Q-188 / ADR-0018)的 Harness 行为测试:宫格卡片菜单触发
//! 定位 → 侧栏面板自动打开、资料库分组展开、祖先链展开并选中;侧栏行自己的
//! 菜单不显示定位项;右栏不跳转。

use std::path::PathBuf;

use aimio_i18n::t;
use cpui_test::{Harness, Role, Setup};

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-reveal-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

fn open_gallery(tag: &str) -> (PathBuf, Harness<crate::app::App>) {
    let root = temp_root(tag);
    std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
    std::fs::create_dir_all(root.join("sub")).expect("mkdir");
    std::fs::write(root.join("sub/one.md"), "# One\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1200, 800)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    (root, harness)
}

#[test]
fn revealing_a_card_from_the_gallery_opens_and_selects_it_in_the_sidebar() {
    let (root, mut harness) = open_gallery("reveal");
    let sub = root.join("sub");
    // 模拟「用户没展开侧栏」:面板关着、分组收起、树无展开项。
    harness.app.sidebar_open = false;
    harness.app.library_expanded = false;
    harness.app.expanded.clear();
    harness.app.sidebar_selected = None;
    harness.settle();

    // 宫格卡片右键 → 「在侧栏中显示」。
    harness.secondary_click(Role::Button, "sub");
    harness.settle();
    harness.click(Role::MenuItem, t!("workspace-reveal-sidebar"));
    harness.settle();

    assert!(
        harness.app.sidebar_open,
        "reveal must open the sidebar panel"
    );
    assert_eq!(
        harness.app.workspace_detail.as_deref(),
        Some(root.as_path()),
        "reveal enters the workspace detail sidebar (file tree lives there)"
    );
    assert!(
        harness.app.expanded.contains(&sub) && harness.app.expanded.contains(&root),
        "reveal must expand the ancestor chain"
    );
    assert_eq!(
        harness.app.sidebar_selected.as_deref(),
        Some(sub.as_path()),
        "reveal must select the target"
    );
    // 右栏不跳转:栈保持启动时的 [root],仍在资料库内容层。
    assert_eq!(
        harness.app.gallery_stack.last().cloned(),
        Some(root.clone()),
        "reveal must not navigate the right pane"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn reveal_focuses_with_an_accordion_fold() {
    let (root, mut harness) = open_gallery("accordion");
    let sub = root.join("sub");
    // 用户已展开 sub 与分组;定位工作区根 = 手风琴聚焦:收起本工作区其他展开项
    // (所有者 2026-12-22 修订——否则反复定位会让侧栏越摊越开)。
    harness.app.library_expanded = true;
    harness.app.expanded.insert(sub.clone());
    harness.settle();
    harness.app.sidebar_reveal = Some(root.clone());
    harness.settle();
    assert!(
        !harness.app.expanded.contains(&sub),
        "reveal folds other expanded entries of the same workspace"
    );
    assert!(
        harness.app.expanded.contains(&root),
        "the target chain stays expanded"
    );
    assert_eq!(
        harness.app.sidebar_selected.as_deref(),
        Some(root.as_path()),
        "reveal selects the requested target"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn revealed_row_paints_its_selection_while_in_the_roots_view() {
    // 从资料库根视图定位(所有者实测路径):右栏停在根视图,目标树行必须有
    // 可见的选中底色(高亮不依赖 LibraryContent——回归 2026-12-23 修复)。
    const WIDTH: f32 = 1200.;
    fn pixel_at(harness: &Harness<crate::app::App>, at: (f32, f32)) -> (u8, u8, u8) {
        let snapshot = harness.snapshot();
        let scale = snapshot.width as f32 / WIDTH;
        let index = (at.1 * scale) as usize * snapshot.width as usize + (at.0 * scale) as usize;
        let pixel = snapshot.pixels[index] & 0x00ff_ffff;
        ((pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8)
    }
    let (root, mut harness) = open_gallery("highlight");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    harness.app.library_roots = true;
    harness.app.library_expanded = true;
    // 清掉启动时 gallery::open 联动写入的选中,保证「定位前无高亮」基线成立。
    harness.app.sidebar_selected = None;
    harness.settle();

    // 定位前:目标行无选中底色(采样行尾空白区——避开文字/图标,只测底色)。
    let row = harness.get(Role::TreeItem, &root_name).rect();
    // Q-234：详情首行选中底色缩成胶囊（只包徽标 + 名字 + 小三角），在胶囊左内采样。
    let background = pixel_at(&harness, (row.x + 20., row.y + row.h / 2.));
    harness.app.sidebar_reveal = Some(root.clone());
    harness.settle();
    assert_eq!(
        harness.app.workspace_detail.as_deref(),
        Some(root.as_path()),
        "reveal enters the workspace detail sidebar"
    );

    // 定位后:工作区名行（详情侧栏首行）出现选中底色(前景混合,与侧栏纯底可区分)。
    let row = harness.get(Role::TreeItem, &root_name).rect();
    let highlighted = pixel_at(&harness, (row.x + 20., row.y + row.h / 2.));
    assert_ne!(
        background, highlighted,
        "the revealed row must paint its selection in the roots view"
    );
    assert_eq!(
        harness.app.sidebar_selected.as_deref(),
        Some(root.as_path()),
        "reveal selects the requested target"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn sidebar_row_menu_has_no_reveal_in_sidebar_item() {
    let (root, mut harness) = open_gallery("sidebar-menu");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    // 分组展开让树行可见,右键目录行。
    harness.app.library_expanded = true;
    harness.settle();
    harness.secondary_click(Role::TreeItem, &root_name);
    harness.settle();
    assert!(
        harness
            .find(Role::MenuItem, t!("workspace-reveal-sidebar"))
            .is_none(),
        "the sidebar row's own menu must not offer reveal-in-sidebar"
    );
    // 收起菜单,避免影响其他用例(菜单同一时刻只开一个,本用例结束即弃)。
    harness.press_at((5., 5.));
    harness.settle();
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn sidebar_tree_selection_highlight_glides_between_rows() {
    const WIDTH: f32 = 1200.;
    fn pixel_at(harness: &Harness<crate::app::App>, at: (f32, f32)) -> (u8, u8, u8) {
        let snapshot = harness.snapshot();
        let scale = snapshot.width as f32 / WIDTH;
        let index = (at.1 * scale) as usize * snapshot.width as usize + (at.0 * scale) as usize;
        let pixel = snapshot.pixels[index] & 0x00ff_ffff;
        ((pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8)
    }
    let root = temp_root("glide");
    std::fs::write(root.join("a.md"), "# A\n").expect("write");
    std::fs::create_dir_all(root.join("sub")).expect("mkdir");
    std::fs::write(root.join("sub/one.md"), "# One\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .motion(true)
            .size(1200, 800)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.library_roots = true;
    harness.app.workspace_detail = Some(root.clone());
    harness.app.expanded.insert(root.clone());
    harness.app.sidebar_selected = Some(root.clone());
    harness.settle();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let root_row = harness.get(Role::TreeItem, &root_name).rect();
    let sub_row = harness.get(Role::TreeItem, "sub").rect();
    // Q-234：详情首行选中块缩成名字胶囊，在胶囊内采样（子目录行仍为整行块）；
    // x=45 落在彩标（19..43：左缘=高亮+5，中心对齐下方图标槽）与文本之间的空隙，不撞常驻彩标色。
    let x = root_row.x + 45.;
    let root_top = (x, root_row.y + 5.);
    let root_bottom = (x, root_row.y + root_row.h - 5.);
    let sub_bottom = (x, sub_row.y + sub_row.h - 5.);
    let bg = pixel_at(&harness, (5., root_row.y + 5.));
    assert_ne!(
        pixel_at(&harness, root_top),
        bg,
        "start: the highlight sits on the selected root row"
    );

    harness.app.sidebar_selected = Some(root.join("sub"));
    harness.frame();
    harness.advance(std::time::Duration::from_millis(60));
    let mid_root_bottom = pixel_at(&harness, root_bottom);
    let mid_sub_bottom = pixel_at(&harness, sub_bottom);
    assert_ne!(
        mid_root_bottom, bg,
        "mid: the block still overlaps the old row while gliding"
    );
    assert_eq!(
        mid_sub_bottom, bg,
        "mid: the block has not reached the bottom of the new row yet"
    );

    harness.settle();
    assert_eq!(
        pixel_at(&harness, root_top),
        bg,
        "end: the old row is clear once the glide settles"
    );
    assert_ne!(
        pixel_at(&harness, sub_bottom),
        bg,
        "end: the block rests on the newly selected row"
    );
    std::fs::remove_dir_all(&root).ok();
}
