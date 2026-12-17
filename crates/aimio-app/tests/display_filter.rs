//! 设置「显示」分区与显示格式筛选（Q-156）：设置页勾选、资料库树/宫格过滤、空态引导。

mod common;

use cpui::accesskit::Toggled;
use cpui_test::Role;

#[test]
fn settings_display_toggle_filters_tree_and_empty_state_returns_to_settings() {
    let fixture = common::Fixture::new("display-filter-tree");
    fixture.write("a.md", "# A\n");
    fixture.write("sub/b.md", "# B\n");
    std::fs::create_dir_all(fixture.root.join("empty-dir")).unwrap();
    std::fs::create_dir_all(fixture.root.join("notes-dir")).unwrap();
    fixture.write("notes-dir/notes.txt", "plain");
    let root_name = fixture
        .root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();

    let mut harness = common::open(
        "settings/display",
        None,
        Some(fixture.root.clone()),
        false,
        (1100, 760),
    );
    harness.get(Role::Label, common::label("settings-display"));

    let checkbox_label = common::label("settings-display-format-md");
    let checkbox = harness.get(Role::CheckBox, checkbox_label);
    assert_eq!(
        checkbox.node.toggled(),
        Some(Toggled::True),
        "default: .md is checked"
    );

    // 回到资料库：只留含 .md 的目录与 .md 文件。
    harness.click(Role::Label, common::label("settings-back"));
    harness.settle();
    harness.get(Role::TreeItem, &root_name);
    harness.get(Role::TreeItem, "a.md");
    harness.get(Role::TreeItem, "sub");
    assert!(
        harness.find(Role::TreeItem, "empty-dir").is_none(),
        "empty directory hidden"
    );
    assert!(
        harness.find(Role::TreeItem, "notes-dir").is_none(),
        "directory without matching documents hidden"
    );

    // 从侧栏底部回到设置，取消勾选 .md：卡片提示 + 资料库树空态引导。
    harness.click(Role::Label, common::label("workspace-settings"));
    harness.settle();
    harness.click(Role::CheckBox, checkbox_label);
    harness.settle();
    assert_eq!(
        harness.get(Role::CheckBox, checkbox_label).node.toggled(),
        Some(Toggled::False)
    );
    harness.get(Role::Label, common::label("settings-display-formats-empty"));

    harness.click(Role::Label, common::label("settings-back"));
    harness.settle();
    assert!(
        harness.find(Role::TreeItem, "a.md").is_none(),
        "no files while nothing is selected"
    );
    let hint = common::label("sidebar-library-formats-empty");
    harness.get(Role::TreeItem, hint);

    // 点侧栏引导回到设置「显示」分区，重新勾选后恢复。
    harness.click(Role::TreeItem, hint);
    harness.settle();
    harness.get(Role::CheckBox, checkbox_label);
    harness.click(Role::CheckBox, checkbox_label);
    harness.settle();
    harness.click(Role::Label, common::label("settings-back"));
    harness.settle();
    harness.get(Role::TreeItem, "a.md");
    harness.click(Role::TreeItem, "sub");
    harness.settle();
    harness.get(Role::TreeItem, "b.md");
}

#[test]
fn gallery_filters_empty_dirs_and_shows_guide_when_no_format_selected() {
    let fixture = common::Fixture::new("display-filter-gallery");
    fixture.write("a.md", "# A\n");
    fixture.write("sub/b.md", "# B\n");
    std::fs::create_dir_all(fixture.root.join("empty-dir")).unwrap();
    std::fs::create_dir_all(fixture.root.join("notes-dir")).unwrap();
    fixture.write("notes-dir/notes.txt", "plain");

    let harness = common::open(
        "gallery",
        Some(fixture.root.clone()),
        Some(fixture.root.clone()),
        false,
        (1100, 760),
    );
    harness.get(Role::Button, "a");
    harness.get(Role::Button, "sub");
    assert!(
        harness.find(Role::Button, "empty-dir").is_none(),
        "empty folder card hidden"
    );
    assert!(
        harness.find(Role::Button, "notes-dir").is_none(),
        "folder without matching documents hidden"
    );

    // 格式全不选：宫格空态提示 + 去设置按钮，点击进入设置「显示」分区。
    let mut empty = common::open(
        "gallery+formats-empty",
        Some(fixture.root.clone()),
        Some(fixture.root.clone()),
        false,
        (1100, 760),
    );
    empty.get(
        Role::Label,
        common::label("workspace-gallery-formats-empty"),
    );
    assert!(empty.find(Role::Button, "a").is_none());
    empty.click(
        Role::Button,
        common::label("workspace-gallery-formats-empty-action"),
    );
    empty.settle();
    empty.get(Role::CheckBox, common::label("settings-display-format-md"));
}
