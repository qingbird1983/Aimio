//! 设置「显示」分区与显示格式筛选（Q-156 / Phase-28）：格式弹窗勾选、资料库树/宫格过滤、空态引导。

mod common;

use cpui::accesskit::Toggled;
use cpui_test::Role;

const RED_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// 点设置「显示」卡片上的摘要按钮打开格式弹窗（按钮文本 = 已选类别短名摘要）。
fn open_picker(harness: &mut cpui_test::Harness<aimio_app::Offscreen>, summary: &str) {
    harness.click(Role::Button, summary);
    harness.settle();
}

fn close_picker(harness: &mut cpui_test::Harness<aimio_app::Offscreen>) {
    harness.click(Role::Button, common::label("settings-display-done"));
    harness.settle();
}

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

    // 卡片按钮摘要默认只含 Markdown；点开弹窗才出现各格式勾选项。
    open_picker(&mut harness, "Markdown");
    let checkbox_label = common::label("settings-display-format-md");
    let checkbox = harness.get(Role::CheckBox, checkbox_label);
    assert_eq!(
        checkbox.node.toggled(),
        Some(Toggled::True),
        "default: .md is checked"
    );
    for key in [
        "settings-display-format-txt",
        "settings-display-format-code",
        "settings-display-format-image",
    ] {
        assert_eq!(
            harness
                .get(Role::CheckBox, common::label(key))
                .node
                .toggled(),
            Some(Toggled::False),
            "new formats default unchecked: {key}"
        );
    }
    close_picker(&mut harness);

    // 回到资料库：侧栏先列工作区名；点工作区名进详情页后左栏显示过滤后的文件树
    // （只留含 .md 的目录与 .md 文件）。
    harness.click(Role::Link, common::label("settings-back"));
    harness.settle();
    harness.get(Role::TreeItem, &root_name);
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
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

    // 从侧栏底部回到设置，打开弹窗取消勾选 .md：卡片提示 + 资料库树空态引导。
    harness.click(Role::Link, common::label("workspace-settings"));
    harness.settle();
    open_picker(&mut harness, "Markdown");
    harness.click(Role::CheckBox, checkbox_label);
    harness.settle();
    assert_eq!(
        harness.get(Role::CheckBox, checkbox_label).node.toggled(),
        Some(Toggled::False)
    );
    harness.get(Role::Label, common::label("settings-display-formats-empty"));
    close_picker(&mut harness);

    harness.click(Role::Link, common::label("settings-back"));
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
    open_picker(&mut harness, common::label("settings-display-none"));
    harness.click(Role::CheckBox, checkbox_label);
    harness.settle();
    close_picker(&mut harness);
    harness.click(Role::Link, common::label("settings-back"));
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
    open_picker(&mut empty, common::label("settings-display-none"));
    empty.get(Role::CheckBox, common::label("settings-display-format-md"));
}

#[test]
fn display_picker_toggles_multi_formats_and_browses_text_and_images() {
    let fixture = common::Fixture::new("display-multi-format");
    fixture.write("a.md", "# A\n");
    fixture.write("notes.txt", "plain text\n");
    fixture.write("main.rs", "fn main() {}\n");
    std::fs::write(fixture.root.join("cover.png"), RED_PNG).unwrap();
    fixture.write("clip.mp3", "x");
    fixture.write("image.bmp", "x");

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
        (1280, 800),
    );

    open_picker(&mut harness, "Markdown");
    for key in [
        "settings-display-format-txt",
        "settings-display-format-code",
        "settings-display-format-image",
    ] {
        harness.click(Role::CheckBox, common::label(key));
        harness.settle();
    }
    close_picker(&mut harness);

    harness.click(Role::Link, common::label("settings-back"));
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 点资料库列表的工作区名进入详情页：左栏切该工作区过滤后的文件树 + 右栏宫格。
    harness.click(Role::TreeItem, &root_name);
    harness.settle();
    common::wait_idle(&mut harness, common::WAIT_MS);
    // 已开放格式按勾选显示（md 去后缀、其它保留扩展名）；未开放格式不出现。
    for name in ["a.md", "notes.txt", "main.rs", "cover.png"] {
        harness.get(Role::TreeItem, name);
    }
    assert!(
        harness.find(Role::TreeItem, "clip.mp3").is_none(),
        "audio stays hidden"
    );
    assert!(
        harness.find(Role::TreeItem, "image.bmp").is_none(),
        "unsupported image format stays hidden"
    );
    // 右栏工作区宫格：文本/代码卡显示完整文件名，Markdown 卡仍去后缀。
    harness.get(Role::Button, "a");
    harness.get(Role::Button, "notes.txt");
    harness.get(Role::Button, "main.rs");
    // 图片卡存在（缩略图后台解码；1x1 PNG 解码成功或至少不阻塞）。
    harness.get(Role::Button, "cover.png");
}
