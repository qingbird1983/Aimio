//! 资料库根视图(Q-187)的 Harness 行为测试:右栏只显示工作区卡片(无单文档卡),
//! 点卡片进工作区宫格,面包屑「资料库」段回根视图;侧栏分组状态不受影响。

use std::path::PathBuf;

use aimio_config::GalleryView;
use cpui::Key;
use cpui_test::{Harness, Role, Setup};

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-roots-{tag}-{}-{}",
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

fn enter_roots(harness: &mut Harness<crate::app::App>) {
    harness.app.library_roots = true;
    crate::boot_offscreen::wait_idle(harness, 30_000);
}

#[test]
fn roots_view_shows_workspace_cards_without_document_cards() {
    let (root, mut harness) = open_gallery("cards");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    enter_roots(&mut harness);
    // 只有工作区文件夹卡;单文档卡不出现(所有者口径:根视图无文档卡)。
    harness.get(Role::Button, &root_name);
    assert!(
        harness.find(Role::Button, "a").is_none(),
        "the roots view must not show document cards"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn roots_view_leaves_the_sidebar_group_state_alone() {
    let (root, mut harness) = open_gallery("group-state");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    // 分组收起状态下进根视图:侧栏分组保持收起(所有者口径:右栏操作不展开侧栏)。
    harness.app.library_expanded = false;
    enter_roots(&mut harness);
    harness.get(Role::Button, &root_name);
    assert!(
        !harness.app.library_expanded,
        "roots view must not expand the group"
    );
    assert!(
        harness.app.expanded.is_empty() || harness.app.expanded.contains(&root),
        "tree state untouched by entering the roots view"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn clicking_a_workspace_card_opens_its_gallery() {
    let (root, mut harness) = open_gallery("card-open");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    enter_roots(&mut harness);
    harness.click(Role::Button, &root_name);
    harness.settle();
    assert_eq!(
        harness.app.gallery_stack.last().cloned(),
        Some(root.clone()),
        "clicking the workspace card enters its root gallery"
    );
    assert!(
        !harness.app.library_roots,
        "entering a workspace leaves the roots view"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn roots_display_menu_hides_folder_scope_items() {
    let (root, mut harness) = open_gallery("display-menu-scope");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let display = aimio_i18n::tr("workspace-gallery-display");
    let folders_first = aimio_i18n::tr("workspace-gallery-folders-first");
    let this_folder = aimio_i18n::tr("workspace-gallery-this-folder");
    enter_roots(&mut harness);
    harness.click(Role::Button, display);
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, folders_first).is_none(),
        "the roots view has no folder-first sorting"
    );
    assert!(
        harness.find(Role::MenuItem, this_folder).is_none(),
        "the roots view has no per-folder sorting"
    );
    harness.key(cpui::Key::Escape);
    harness.settle();

    // 进入工作区后两项恢复。
    harness.click(Role::Button, &root_name);
    harness.settle();
    harness.click(Role::Button, display);
    harness.settle();
    assert!(
        harness.find(Role::MenuItem, folders_first).is_some(),
        "workspace gallery keeps folder-first sorting"
    );
    assert!(
        harness.find(Role::MenuItem, this_folder).is_some(),
        "workspace gallery keeps per-folder sorting"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn list_roots_view_navigates_and_breadcrumb_returns_to_roots() {
    let (root, mut harness) = open_gallery("list-back");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    harness.app.config.gallery.view = GalleryView::List;
    enter_roots(&mut harness);
    // 列表形态:工作区行可点进宫格。
    harness.get(Role::ListItem, &root_name);
    harness.click(Role::ListItem, &root_name);
    harness.settle();
    assert_eq!(
        harness.app.gallery_stack.last().cloned(),
        Some(root.clone())
    );
    // 面包屑「资料库」段回根视图（侧栏树行同名 Label 在 y>48，顶栏面包屑取 y<48）。
    let crumb = harness
        .all(Role::Label)
        .into_iter()
        .filter(|element| element.name() == Some("资料库") && element.rect().y < 48.)
        .min_by(|a, b| a.rect().x.total_cmp(&b.rect().x))
        .expect("breadcrumb library segment")
        .rect();
    harness.click_at((crumb.x + crumb.w / 2., crumb.y + crumb.h / 2.));
    harness.settle();
    assert!(
        harness.app.library_roots,
        "the breadcrumb Library segment returns to the roots view"
    );
    harness.get(Role::ListItem, &root_name);
    std::fs::remove_dir_all(&root).ok();
}

/// 资料库顶栏进入目录后的面包屑文字必须与根视图标题「资料库」同字号（原 12px 缩小）。
#[test]
fn gallery_breadcrumb_keeps_the_library_title_font_size() {
    let (root, mut harness) = open_gallery("crumb-size");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let heading = |harness: &Harness<_>| {
        harness
            .all(Role::Label)
            .into_iter()
            .filter(|element| element.name() == Some("资料库") && element.rect().y < 48.)
            .min_by(|a, b| a.rect().x.total_cmp(&b.rect().x))
            .expect("library top bar label")
            .rect()
    };
    enter_roots(&mut harness);
    let roots_title = heading(&harness);
    harness.click(Role::Button, &root_name);
    harness.settle();
    let crumb = heading(&harness);
    assert_eq!(
        crumb.h, roots_title.h,
        "gallery breadcrumb label keeps the same font size as the roots title"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 点击资料库根视图的工作区卡片进入工作区详情页：左栏隐藏主页/资料库分区头，
/// 只显示当前工作区名（不可折叠）+ 根目录树；子目录可展开/收叠；面包屑回根视图退出。
#[test]
fn clicking_workspace_card_switches_sidebar_to_workspace_tree() {
    let (root, mut harness) = open_gallery("detail-tree");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    enter_roots(&mut harness);
    harness.click(Role::Button, &root_name);
    harness.settle();
    assert_eq!(
        harness.app.workspace_detail.as_deref(),
        Some(root.as_path())
    );
    // 主页/资料库按钮全部隐藏；首行工作区名 + 根目录条目直接铺开。
    harness.get(Role::Button, "回到主页");
    assert!(harness.find(Role::TreeItem, "资料库").is_none());
    harness.get(Role::TreeItem, &root_name);
    harness.get(Role::TreeItem, "a.md");
    harness.get(Role::TreeItem, "sub");
    assert!(
        harness.find(Role::TreeItem, "one.md").is_none(),
        "nested entries stay collapsed until their directory is expanded"
    );

    // 工作区名行没有展开折叠功能：点击不动右栏/不收起根目录。
    // Q-233 起点击详情首行还会展开工作区切换面板：先 Esc 关闭再继续操作文件树。
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    harness.key(Key::Escape);
    harness.settle();
    assert_eq!(
        harness.app.workspace_detail.as_deref(),
        Some(root.as_path())
    );
    harness.get(Role::TreeItem, "a.md");

    // 点击子目录行：展开并进入该目录宫格。
    harness.click(Role::TreeItem, "sub");
    harness.settle();
    assert_eq!(
        harness.app.gallery_stack.last().cloned(),
        Some(root.join("sub"))
    );
    assert!(harness.app.expanded.contains(&root.join("sub")));
    harness.get(Role::TreeItem, "one.md");

    // 再点同一目录行（右栏已是该目录）：只收叠子层。
    harness.click(Role::TreeItem, "sub");
    harness.settle();
    assert!(!harness.app.expanded.contains(&root.join("sub")));
    assert!(harness.find(Role::TreeItem, "one.md").is_none());

    // 从子目录面包屑点回「资料库」：退出详情侧栏模式，恢复主页/资料库分区。
    let crumb = harness
        .all(Role::Label)
        .into_iter()
        .filter(|element| element.name() == Some("资料库") && element.rect().y < 48.)
        .min_by(|a, b| a.rect().x.total_cmp(&b.rect().x))
        .expect("breadcrumb library segment")
        .rect();
    harness.click_at((crumb.x + crumb.w / 2., crumb.y + crumb.h / 2.));
    harness.settle();
    assert!(harness.app.workspace_detail.is_none());
    assert!(harness.app.library_roots);
    harness.get(Role::TreeItem, "资料库");
    harness.get(Role::Button, "回到主页");
    std::fs::remove_dir_all(&root).ok();
}

/// 审计 36 Nice：慢盘目录读盘超时后渲染骨架（加载态），不能误画成空目录提示。
#[test]
fn slow_directory_load_renders_skeleton_instead_of_empty_state() {
    let (root, mut harness) = open_gallery("dir-skeleton");
    harness.app.dir_cache.clear();
    harness.app.dir_cache_used.clear();
    harness.app.sidebar_loaded.clear();
    harness.app.gallery_cards = None;
    harness.app.gallery_rows = None;
    let dir = harness
        .app
        .gallery_stack
        .last()
        .cloned()
        .expect("gallery dir");
    let (block_tx, block_rx) = std::sync::mpsc::channel::<()>();
    let handle = crate::bg_pool::submit(move || {
        let _ = block_rx.recv();
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let mut pending = std::collections::HashMap::new();
    pending.insert(dir, handle);
    harness.app.dir_load = Some(crate::workspace::sidebar::DirLoadInflight { tx, rx, pending });

    harness.frame();
    assert!(
        crate::gallery::data::dir_loading(&harness.app),
        "directory is still loading"
    );
    assert!(
        harness
            .find(Role::Label, aimio_i18n::tr("workspace-gallery-empty"))
            .is_none(),
        "slow directory load must show skeleton, not the empty-directory guide"
    );
    drop(block_tx);
    let _ = std::fs::remove_dir_all(&root);
}

/// 审计 36 Nice：慢盘根摘要超时后渲染骨架（加载态），不能误画成空库引导。
#[test]
fn slow_roots_load_renders_skeleton_instead_of_empty_library() {
    let (root, mut harness) = open_gallery("roots-skeleton");
    enter_roots(&mut harness);
    harness.app.gallery_roots = None;
    let (tx, rx) = std::sync::mpsc::channel();
    harness.app.roots_load = Some(rx);

    harness.frame();
    assert!(
        crate::gallery::data::roots_loading(&harness.app),
        "roots summary is still loading"
    );
    assert!(
        harness
            .find(Role::Label, aimio_i18n::tr("gallery-roots-empty"))
            .is_none(),
        "slow roots load must show skeleton, not the empty-library guide"
    );
    drop(tx);
    let _ = std::fs::remove_dir_all(&root);
}

/// 审计 36 Nice：调试日志门控关闭时不打开/创建日志文件。
#[test]
fn disabled_debug_log_does_not_touch_log_file() {
    if std::env::var_os("AIMIO_DEBUG_GALLERY").is_some() {
        return;
    }
    let path = std::env::temp_dir().join("aimio-debug.log");
    let existed = path.exists();
    crate::gallery::debug_log(|| "noop".to_owned());
    if !existed {
        assert!(
            !path.exists(),
            "disabled debug_log must not create the log file"
        );
    }
}
