//! 资料库根视图(Q-187)的 Harness 行为测试:右栏只显示工作区卡片(无单文档卡),
//! 点卡片进工作区宫格,面包屑「资料库」段回根视图;侧栏分组状态不受影响。

use std::path::PathBuf;

use aimio_config::GalleryView;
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
    harness.settle();
    (root, harness)
}

fn enter_roots(harness: &mut Harness<crate::app::App>) {
    harness.app.library_roots = true;
    harness.settle();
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
