//! Phase-16：宫格 / 列表视图切换、列表点击动作、排序与「仅此文件夹」行为测试。

mod common;

use cpui::Key;
use cpui_test::{Harness, Role};

fn gallery_fixture(tag: &str) -> common::Fixture {
    let fixture = common::Fixture::new(tag);
    fixture.write("a.md", "# A\n\nbody\n");
    fixture.write("b.md", "# B\n\nbody\n");
    fixture.write("c.md", "# C\n\nbody\n");
    fixture.write("sub/one.md", "# One\n\nbody\n");
    fixture.write("sub/two.md", "# Two\n\nbody\n");
    fixture.write("sub/nested/inner.md", "# Inner\n\nbody\n");
    fixture
}

fn open_list(fixture: &common::Fixture) -> Harness<aimio_app::Offscreen> {
    let mut harness = common::open(
        "gallery",
        Some(fixture.root.clone()),
        Some(fixture.root.clone()),
        false,
        (1200, 800),
    );
    harness.click(Role::Button, common::label("workspace-gallery-display"));
    harness.settle();
    harness.click(Role::MenuItem, common::label("workspace-gallery-view-list"));
    harness.settle();
    harness
}

fn row_names(harness: &Harness<impl cpui::App>) -> Vec<String> {
    harness
        .all(Role::ListItem)
        .into_iter()
        .filter_map(|item| item.name().map(str::to_owned))
        .collect()
}

#[test]
fn list_view_clicks_enter_folders_return_via_breadcrumb_and_open_documents() {
    let fixture = gallery_fixture("list-nav");
    let root_name = fixture
        .root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut harness = open_list(&fixture);
    // 顶栏「显示」按钮切到列表：行按文件夹优先 + 标题升序排列。
    harness.get(Role::ListItem, "sub");
    assert_eq!(row_names(&harness), vec!["sub", "a", "b", "c"]);

    // 列表点击文件夹：逐级进入下一级（面包屑与行内容同步）。
    harness.click(Role::ListItem, "sub");
    harness.settle();
    harness.get(Role::ListItem, "nested");
    harness.get(Role::ListItem, "one");
    // 再进一级。
    harness.click(Role::ListItem, "nested");
    harness.settle();
    harness.get(Role::ListItem, "inner");
    // 面包屑逐级返回：nested → sub → 根。
    harness.click(Role::Label, "sub");
    harness.settle();
    harness.get(Role::ListItem, "one");
    harness.click(Role::Label, &root_name);
    harness.settle();
    harness.get(Role::ListItem, "a");

    // 右键菜单与宫格共用同一份菜单实现（同一批菜单项）。
    harness.secondary_click(Role::ListItem, "a");
    harness.settle();
    harness.get(Role::MenuItem, common::label("workspace-rename"));
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness
            .find(Role::MenuItem, common::label("workspace-rename"))
            .is_none()
    );

    // 列表点击文档：打开文档（离开列表页）。
    harness.click(Role::ListItem, "a");
    harness.settle();
    common::wait_until(&mut harness, 2000, "document opened from list row", |h| {
        h.find(Role::ListItem, "a").is_none()
    });
}

#[test]
fn header_click_sorts_and_folders_first_applies_to_both_views() {
    let fixture = gallery_fixture("list-sort");
    let mut harness = open_list(&fixture);
    assert_eq!(row_names(&harness), vec!["sub", "a", "b", "c"]);

    // 表头点「标题」：同字段翻转方向 → 降序（文件夹仍在前）。
    harness.click(Role::Button, common::label("workspace-gallery-sort-title"));
    harness.settle();
    assert_eq!(row_names(&harness), vec!["sub", "c", "b", "a"]);
    // 再点一次回到升序。
    harness.click(Role::Button, common::label("workspace-gallery-sort-title"));
    harness.settle();
    assert_eq!(row_names(&harness), vec!["sub", "a", "b", "c"]);

    // 菜单关掉「文件夹优先」：混合排序（升序标题）→ a, b, c, sub。
    harness.click(Role::Button, common::label("workspace-gallery-display"));
    harness.settle();
    harness.click(
        Role::MenuItem,
        common::label("workspace-gallery-folders-first"),
    );
    harness.settle();
    assert_eq!(row_names(&harness), vec!["a", "b", "c", "sub"]);

    // 切回宫格：排序对宫格同样生效（卡片顺序与列表一致）。
    harness.click(Role::Button, common::label("workspace-gallery-display"));
    harness.settle();
    harness.click(Role::MenuItem, common::label("workspace-gallery-view-grid"));
    harness.settle();
    let mut cards: Vec<(f32, String)> = harness
        .all(Role::Button)
        .into_iter()
        .filter(|button| button.rect().y > 48. && button.rect().y < 700.)
        .filter_map(|button| {
            button
                .name()
                .filter(|name| ["a", "b", "c", "sub"].contains(name))
                .map(|name| (button.rect().x, name.to_owned()))
        })
        .collect();
    cards.sort_by(|a, b| a.0.total_cmp(&b.0));
    let cards: Vec<String> = cards.into_iter().map(|(_, name)| name).collect();
    assert_eq!(cards, vec!["a", "b", "c", "sub"]);
}

#[test]
fn this_folder_only_override_is_scoped_and_follow_global_clears_it() {
    let fixture = gallery_fixture("list-scope");
    let mut harness = open_list(&fixture);
    // 进入 sub（含 nested 目录 + one.md）：默认文件夹优先 → nested 在前。
    harness.click(Role::ListItem, "sub");
    harness.settle();
    let names = row_names(&harness);
    assert_eq!(names.first().map(String::as_str), Some("nested"));

    // 菜单「仅此文件夹」→ 子菜单选「标题」：建立当前目录覆盖。
    harness.click(Role::Button, common::label("workspace-gallery-display"));
    harness.settle();
    harness.click(
        Role::MenuItem,
        common::label("workspace-gallery-this-folder"),
    );
    harness.settle();
    // 子菜单项在主菜单之后声明：同名「标题」取最后一个。
    let title_items: Vec<_> = harness
        .all(Role::MenuItem)
        .into_iter()
        .filter(|item| item.name() == Some(common::label("workspace-gallery-sort-title")))
        .collect();
    assert!(
        title_items.len() >= 2,
        "submenu must expose its field shortcuts"
    );
    let rect = title_items.last().unwrap().rect();
    harness.click_at((rect.x + rect.w / 2., rect.y + rect.h / 2.));
    harness.settle();

    // 覆盖生效后改方向「降序」+ 关「文件夹优先」：只改当前目录 → two, one, nested。
    harness.click(Role::Button, common::label("workspace-gallery-display"));
    harness.settle();
    harness.click(Role::MenuItem, common::label("workspace-gallery-sort-desc"));
    harness.settle();
    harness.click(Role::Button, common::label("workspace-gallery-display"));
    harness.settle();
    harness.click(
        Role::MenuItem,
        common::label("workspace-gallery-folders-first"),
    );
    harness.settle();
    assert_eq!(
        row_names(&harness),
        vec!["two", "one", "nested"],
        "folder override must affect only this folder"
    );

    // 回到根：全局仍文件夹优先 → sub 在文档前。
    let root_name = fixture
        .root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    harness.click(Role::Label, &root_name);
    harness.settle();
    assert_eq!(
        row_names(&harness),
        vec!["sub", "a", "b", "c"],
        "root stays on the global sort"
    );

    // 再进 sub：覆盖保持；子菜单「跟随全局」清除覆盖 → 恢复全局排序。
    harness.click(Role::ListItem, "sub");
    harness.settle();
    assert_eq!(row_names(&harness), vec!["two", "one", "nested"]);
    harness.click(Role::Button, common::label("workspace-gallery-display"));
    harness.settle();
    harness.click(
        Role::MenuItem,
        common::label("workspace-gallery-this-folder"),
    );
    harness.settle();
    harness.click(
        Role::MenuItem,
        common::label("workspace-gallery-follow-global"),
    );
    harness.settle();
    assert_eq!(
        row_names(&harness),
        vec!["nested", "one", "two"],
        "follow global clears the folder override"
    );
}
