//! Phase-11 W1 Harness 行为测试（续）：链接面板升级、右键菜单转换/插入/链接项、
//! 录制块转换快捷键的门控。

use std::collections::BTreeMap;

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::link_panel::LinkMode;
use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::{App, Layout};

fn click_block(harness: &mut Harness<App>, needle: &str) -> (f32, f32) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    (x, y)
}

#[test]
fn link_panel_new_edit_remove_ref_and_validation() {
    // 非空选区：预填文字，三字段 + 标题；URL 默认自动聚焦。
    let (mut harness, root) = open_document("w1-link-sel", "Hello world\n");
    unlock(&mut harness);
    click_block(&mut harness, "Hello");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    {
        let link = harness.app.rich_editor.link_edit.as_ref().expect("panel");
        assert_eq!(link.mode, LinkMode::NewSelected);
        assert_eq!(link.text, "Hello world");
        assert!(link.url.is_empty());
    }
    let inputs = harness.all(Role::TextInput);
    assert_eq!(inputs.len(), 3);
    for input in &inputs {
        let rect = input.rect();
        assert!(
            rect.w > 80.0 && rect.x >= 0.0 && rect.x + rect.w <= 1300.5,
            "link panel input stays inside window: {rect:?}"
        );
    }
    harness.click(Role::TextInput, tr("richtext-link-title-label"));
    harness.settle();
    harness.type_text("Title");
    harness.settle();
    harness.click(Role::TextInput, tr("richtext-link-url-label"));
    harness.settle();
    harness.type_text("https://e.test");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "[Hello world](https://e.test \"Title\")\n"
    );
    assert!(harness.app.rich_editor.link_edit.is_none());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "Hello world\n");
    let _ = std::fs::remove_dir_all(&root);

    // 光标在已有链接内：回显、改 URL/文字、移除链接。
    let (mut harness, root) = open_document("w1-link-edit", "[link](https://old.test \"Old\")\n");
    unlock(&mut harness);
    click_block(&mut harness, "link");
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    {
        let link = harness.app.rich_editor.link_edit.as_ref().expect("panel");
        assert_eq!(link.mode, LinkMode::EditExisting);
        assert_eq!(link.text, "link");
        assert_eq!(link.url, "https://old.test");
        assert_eq!(link.title, "Old");
    }
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("https://new.test");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "[link](https://new.test \"Old\")\n");
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    harness.click(Role::TextInput, tr("richtext-link-text-label"));
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("renamed");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "[renamed](https://new.test \"Old\")\n");
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    harness.click(Role::Button, tr("richtext-link-remove-action"));
    harness.settle();
    assert_eq!(harness.app.editor, "renamed\n");
    let _ = std::fs::remove_dir_all(&root);

    // 空选区新建链接：新建校验失败保持面板并 toast；补齐后写入。
    let (mut harness, root) = open_document("w1-link-new", "ab\n");
    unlock(&mut harness);
    click_block(&mut harness, "ab");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Right);
    harness.settle();
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert_eq!(
        harness.app.rich_editor.link_edit.as_ref().unwrap().mode,
        LinkMode::NewAtCaret
    );
    // URL 自动聚焦：先只填 URL 再 Enter，文字为空 → 校验提示且面板保持。
    harness.type_text("https://n.test");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.get(Role::Status, tr("richtext-link-text-required"));
    assert_eq!(harness.all(Role::TextInput).len(), 3, "panel stays open");
    assert_eq!(harness.app.editor, "ab\n");
    harness.click(Role::TextInput, tr("richtext-link-text-label"));
    harness.settle();
    harness.type_text("NEW");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "a[NEW](https://n.test)b\n");
    let _ = std::fs::remove_dir_all(&root);

    // 引用链接回显 ref_target，填写 URL 后转 Inline。
    let (mut harness, root) = open_document("w1-link-ref", "[ref][id]\n\n[id]: https://e.test\n");
    unlock(&mut harness);
    click_block(&mut harness, "ref");
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    {
        let link = harness.app.rich_editor.link_edit.as_ref().expect("panel");
        assert_eq!(link.mode, LinkMode::EditExisting);
        assert_eq!(link.text, "ref");
        assert_eq!(link.ref_target.as_deref(), Some("id"));
        assert!(link.url.is_empty());
    }
    harness.type_text("https://new.test");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(harness.app.editor.starts_with("[ref](https://new.test)"));
    let _ = std::fs::remove_dir_all(&root);

    // 跨块选区拒绝并 toast，不打开面板。
    let (mut harness, root) = open_document("w1-link-cross", "a\n\nb\n");
    unlock(&mut harness);
    click_block(&mut harness, "a");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_none());
    harness.get(Role::Status, tr("richtext-edit-unsupported"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn context_menu_convert_insert_and_link_edit_items() {
    let (mut harness, root) = open_document("w1-menu", "Hello\n\nTail\n");
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "Hello");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    for key in [
        "richtext-menu-convert",
        "richtext-menu-insert",
        "richtext-menu-paste-plain",
        "menu-undo",
        "settings-editor-selection-bold",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-menu-convert"));
    harness.settle();
    for key in [
        "richtext-target-paragraph",
        "richtext-target-heading-1",
        "richtext-target-heading-6",
        "richtext-target-bullet-list",
        "richtext-target-ordered-list",
        "richtext-target-task-list",
        "richtext-target-blockquote",
        "richtext-target-code-block",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-target-heading-2"));
    harness.settle();
    assert_eq!(harness.app.editor, "## Hello\n\nTail\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "Hello\n\nTail\n");

    // 插入分组展开并插入表格；一步撤销。
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-menu-insert"));
    harness.settle();
    for key in [
        "richtext-insert-table",
        "richtext-insert-code-block",
        "richtext-insert-math-block",
        "richtext-insert-callout",
        "richtext-insert-thematic-break",
        "richtext-insert-image",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-insert-table"));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("|  |  |  |\n| --- | --- | --- |\n|  |  |  |"),
        "editor={:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.contains("Tail"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "Hello\n\nTail\n");
    let _ = std::fs::remove_dir_all(&root);

    // 光标在链接内：右键菜单出现编辑链接/移除链接，移除后恢复纯文本。
    let (mut harness, root) = open_document("w1-menu-link", "[link](https://e.test)\n");
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "link");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-link-edit-action"));
    harness.get(Role::MenuItem, tr("richtext-link-remove-action"));
    harness.click(Role::MenuItem, tr("richtext-link-remove-action"));
    harness.settle();
    assert_eq!(harness.app.editor, "link\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-link-edit-action"));
    harness.settle();
    assert!(
        harness
            .app
            .rich_editor
            .link_edit
            .as_ref()
            .is_some_and(|link| {
                link.mode == LinkMode::EditExisting && link.url == "https://e.test"
            }),
        "menu edit link opens prefilled panel"
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn recorded_block_shortcut_converts_only_on_editing_page() {
    let (mut harness, root) = open_document("w1-shortcut", "Hello\n");
    unlock(&mut harness);
    click_block(&mut harness, "Hello");
    let mut shortcuts = BTreeMap::new();
    shortcuts.insert("block_heading_1".to_owned(), "f5".to_owned());
    harness.app.config.shortcuts = shortcuts;
    harness.ctx.set_keymap(crate::shell::shortcuts::keymap(
        &harness.app.config.shortcuts,
    ));
    harness.shortcut(Shortcut::new(Key::F5));
    harness.settle();
    assert_eq!(harness.app.editor, "# Hello\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "Hello\n");

    // 切到源码布局：快捷键门控不作用于隐藏的编辑页模型。
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Source);
    harness.shortcut(Shortcut::new(Key::F5));
    harness.settle();
    assert_eq!(harness.app.editor, "Hello\n");
    assert_eq!(harness.app.message, None);
    let _ = std::fs::remove_dir_all(&root);
}
