//! 侧栏滚动容器化行为（Q-237）：固定区（「资料库」分组头 / 详情页工作区根行）不随
//! 列表滚动；树区首行与顶栏（主页图标）之间留白 8px，根视图与详情视图口径一致。

use std::path::{Path, PathBuf};

use cpui_test::{Harness, Role, Setup};

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-scroll-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

/// 足够滚动的详情文件树：40 个子目录各含一个文档。
fn deep_tree(root: &Path) {
    for n in 0..40 {
        let sub = root.join(format!("sub-{n:02}"));
        std::fs::create_dir_all(&sub).expect("mkdir");
        std::fs::write(sub.join("doc.md"), format!("# Doc {n}\n")).expect("write");
    }
}

/// 详情页长文件树滚动后：工作区根行（固定区）rect 不变，滚动区行随滚动上移。
#[test]
fn detail_root_row_stays_fixed_while_tree_scrolls() {
    let root = temp_root("fixed");
    deep_tree(&root);
    let mut harness = Harness::with(
        Setup::new()
            .size(1200, 800)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    // 与 Q-204-J 游走测试同口径：显式进详情页并展开根，文件树条目才可见。
    harness.app.workspace_detail = Some(root.clone());
    harness.app.expanded.insert(root.clone());
    harness.settle();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let root_before = harness.get(Role::TreeItem, &root_name).rect();
    let deep_before = harness.get(Role::TreeItem, "sub-20").rect();

    // 在侧栏区域向下滚动一屏以内的一段：根行不动，树行整体上移。
    let sidebar_x = harness.app.sidebar_width / 2.;
    harness.scroll_at((sidebar_x, 400.), 0., 200.);
    let root_after = harness.get(Role::TreeItem, &root_name).rect();
    let deep_after = harness.get(Role::TreeItem, "sub-20").rect();
    assert_eq!(
        (root_after.x, root_after.y),
        (root_before.x, root_before.y),
        "the detail root row stays put while the tree scrolls"
    );
    assert!(
        (deep_after.y - deep_before.y + 200.).abs() < 1.,
        "tree rows scroll inside the list: {} -> {}",
        deep_before.y,
        deep_after.y
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 树区首行顶 = 顶栏 44 + 留白 8：详情页根行与根视图「资料库」行一致下移。
#[test]
fn first_tree_row_leaves_8px_gap_below_top_bar() {
    let root = temp_root("gap");
    std::fs::write(root.join("doc.md"), "# Doc\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1200, 800)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    // 与 Q-204-J 游走测试同口径：显式进详情页。
    harness.app.workspace_detail = Some(root.clone());
    harness.settle();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let detail = harness.get(Role::TreeItem, &root_name).rect();
    assert_eq!(
        detail.y,
        crate::shell::title_bar::BAR_HEIGHT + crate::workspace::sidebar::SIDEBAR_TOP_GAP,
        "detail root row sits 8px below the top bar"
    );

    // 回根视图：资料库分组头同口径。
    harness.app.workspace_detail = None;
    harness.settle();
    let library = harness
        .get(
            Role::TreeItem,
            crate::workspace::section::title(crate::workspace::section::SectionId::Library),
        )
        .rect();
    assert_eq!(
        library.y,
        crate::shell::title_bar::BAR_HEIGHT + crate::workspace::sidebar::SIDEBAR_TOP_GAP,
        "library section header sits 8px below the top bar"
    );
    std::fs::remove_dir_all(&root).ok();
}
