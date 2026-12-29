//! Phase-16：宫格 / 列表视图切换、列表点击动作、排序与「仅此文件夹」行为测试。

mod common;

use cpui::Key;
use cpui_test::{Harness, Role};

/// 点顶栏面包屑段（侧栏树行同名 Label 在 y>44，面包屑在 y<44（顶栏 44，Q-236））。
fn click_breadcrumb<A: cpui::App>(harness: &mut Harness<A>, name: &str) {
    let rect = harness
        .all(Role::Label)
        .into_iter()
        .filter(|element| element.name() == Some(name) && element.rect().y < 44.)
        .min_by(|a, b| a.rect().x.total_cmp(&b.rect().x))
        .unwrap_or_else(|| panic!("no breadcrumb label {name}"))
        .rect();
    harness.click_at((rect.x + rect.w / 2., rect.y + rect.h / 2.));
}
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
    click_breadcrumb(&mut harness, "sub");
    harness.settle();
    harness.get(Role::ListItem, "one");
    click_breadcrumb(&mut harness, &root_name);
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
    common::wait_until(
        &mut harness,
        common::WAIT_MS,
        "document opened from list row",
        |h| h.find(Role::ListItem, "a").is_none(),
    );
}

#[test]
fn list_row_hover_highlight_glides_between_rows() {
    use std::time::Duration;
    let fixture = gallery_fixture("list-hover-glide");
    let mut harness = Harness::with(
        cpui_test::Setup::new()
            .motion(true)
            .size(1200, 800)
            .theme(aimio_app::theme(false)),
        aimio_app::offscreen(
            "gallery",
            Some(fixture.root.clone()),
            Some(fixture.root.clone()),
            false,
        ),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    harness.click(Role::Button, common::label("workspace-gallery-display"));
    harness.settle();
    harness.click(Role::MenuItem, common::label("workspace-gallery-view-list"));
    harness.settle();
    let sub = harness.get(Role::ListItem, "sub").rect();
    let a = harness.get(Role::ListItem, "a").rect();
    let pixel = |snapshot: &cpui::Snapshot, at: (f32, f32)| -> u32 {
        let x = at.0.floor() as usize;
        let y = at.1.floor() as usize;
        snapshot.pixels[y * snapshot.width as usize + x] & 0x00ff_ffff
    };
    let inside = |row: cpui::Rect| (row.x + 26., row.y + 7.);
    let bg_spot = (sub.x + 10., sub.y + 7.);

    harness.move_to((sub.x + sub.w / 2., sub.y + sub.h / 2.));
    harness.settle();
    let settled = harness.snapshot();
    let bg = pixel(settled, bg_spot);
    assert_ne!(
        pixel(settled, inside(sub)),
        bg,
        "hovered row shows the shared highlight block"
    );

    harness.move_to((a.x + a.w / 2., a.y + a.h / 2.));
    harness.advance(Duration::from_millis(16));
    let mid = harness.snapshot();
    assert_ne!(
        pixel(mid, inside(sub)),
        bg,
        "old row still carries the highlight while the block starts moving"
    );
    assert_eq!(
        pixel(mid, inside(a)),
        bg,
        "the highlight block has not landed on the new row yet"
    );
    harness.advance(Duration::from_millis(900));
    let end = harness.snapshot();
    assert_eq!(
        pixel(end, inside(sub)),
        bg,
        "old row is clear once the glide has settled"
    );
    assert_ne!(
        pixel(end, inside(a)),
        bg,
        "the highlight block rests on the newly hovered row"
    );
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
        .filter(|button| button.rect().y > 44. && button.rect().y < 700.)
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
    click_breadcrumb(&mut harness, &root_name);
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

#[test]
fn list_rows_stay_cached_and_recent_sort_refreshes_after_opening_a_document() {
    let fixture = gallery_fixture("list-recent");
    let root_name = fixture
        .root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut harness = open_list(&fixture);

    // 排序 = 最近访问降序 + 关「文件夹优先」：初始全无访问记录 → 标题升序 a, b, c, sub。
    for choice in [
        "workspace-gallery-sort-accessed",
        "workspace-gallery-sort-desc",
        "workspace-gallery-folders-first",
    ] {
        harness.click(Role::Button, common::label("workspace-gallery-display"));
        harness.settle();
        harness.click(Role::MenuItem, common::label(choice));
        harness.settle();
    }
    harness.key(Key::Escape);
    harness.settle();
    assert_eq!(row_names(&harness), vec!["a", "b", "c", "sub"]);

    // 修复 28·1：行缓存帧间保持（此前列表无 store_rows 写回，每帧全量重建排序）。
    assert!(
        harness.app.gallery_rows_cached(),
        "list rows must stay cached between frames (audit 28.1)"
    );

    // 打开 c.md（recent 更新）→ 侧栏返回根：c 必须按「最近访问」升到最前
    // （修复 28·2：缓存键不含 recent，不清则顺序纹丝不动）。
    harness.click(Role::ListItem, "c");
    harness.settle();
    common::wait_until(
        &mut harness,
        common::WAIT_MS,
        "document opened from list row",
        |h| h.find(Role::ListItem, "c").is_none(),
    );
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    assert_eq!(
        row_names(&harness),
        vec!["c", "a", "b", "sub"],
        "the just-opened document must rank first under accessed-desc"
    );
}

#[test]
fn scrolling_down_and_returning_via_breadcrumb_reopens_parent_from_top() {
    let fixture = common::Fixture::new("list-scroll-return");
    for index in 0..24 {
        fixture.write(&format!("doc-{index:02}.md"), "# doc\n");
    }
    fixture.write("sub/inner.md", "# inner\n");
    for index in 0..24 {
        fixture.write(&format!("sub/item-{index:02}.md"), "# item\n");
    }
    let root_name = fixture
        .root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut harness = open_list(&fixture);

    // 进 sub 滚到底（滚动 + 窗口化链路；进入空目录的归零断言在 crate 内 list_tests）。
    harness.click(Role::ListItem, "sub");
    harness.settle();
    for _ in 0..12 {
        harness.scroll_at((600., 400.), 0., 60.);
    }
    harness.settle();
    // 等滚轮惯性动画完全停止，避免后续点击时滑行还在推偏移。
    harness.advance(std::time::Duration::from_millis(900));
    harness.settle();
    let scrolled = harness.app.gallery_scroll();
    assert!(scrolled > 100., "fixture must scroll, got {scrolled}");

    // 面包屑点根段返回（栈深 >1 时根段才可点）：从顶部打开，不带上一个目录的滚动位置。
    click_breadcrumb(&mut harness, &root_name);
    harness.settle();
    assert_eq!(
        harness.app.gallery_scroll(),
        0.,
        "returning must open the parent from the top"
    );
    let names = row_names(&harness);
    // 默认文件夹优先：sub 在首行；首个文档 doc-00 必须紧随可见（窗口化没被旧偏移带偏）。
    assert_eq!(
        names.first().map(String::as_str),
        Some("sub"),
        "folder row stays first under the default sort"
    );
    assert_eq!(
        names.get(1).map(String::as_str),
        Some("doc-00"),
        "first document must be visible right after return"
    );
}
