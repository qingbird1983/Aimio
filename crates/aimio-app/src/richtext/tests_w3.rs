//! Phase-10 W3 Harness 行为测试：任务框点击、段尾/空段回车、跨块退格合并、
//! 多行粘贴、格式快捷键与右键菜单、链接面板、拖选自动滚动。

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::display::Marker;
use super::geometry;
use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::App;

fn click_block(harness: &mut Harness<App>, needle: &str) -> (f32, f32) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    let at = (rect.x + x, rect.y + y);
    harness.click_at(at);
    harness.settle();
    at
}

fn all_selected(harness: &mut Harness<App>) {
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
}

#[test]
fn task_checkbox_click_toggles_and_undoes_in_one_step() {
    let markdown = "# Tasks\n\n- [ ] todo\n- [x] done\n\nTail\n";
    let (mut harness, root) = open_document("w3-task", markdown);
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let state = &harness.app.rich_editor;
    let index = state
        .blocks
        .iter()
        .position(|block| matches!(block.marker, Some(Marker::Task { checked: false, .. })))
        .expect("unchecked task block");
    let block = &state.blocks[index];
    let layout = &state.cache.get(&block.key).expect("layout").layout;
    let (bx, by, size) = geometry::task_box(
        state.col_x + layout.text_x,
        state.ys[index] + layout.top_pad,
        layout.line_h,
        harness.app.typography().list.indent,
        harness.app.typography().body.size,
    );
    harness.click_at((rect.x + bx + size / 2.0, rect.y + by + size / 2.0));
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "# Tasks\n\n- [x] todo\n- [x] done\n\nTail\n"
    );
    assert!(harness.app.dirty);
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .history
            .undo_steps(),
        1
    );

    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);
    harness.shortcut(Shortcut::command('z').shift());
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "# Tasks\n\n- [x] todo\n- [x] done\n\nTail\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn enter_at_paragraph_end_and_blank_paragraph_builds_new_paragraph() {
    let source = "# Title\n\nAlpha\n\nTail\n";
    let (mut harness, root) = open_document("w3-enter", source);
    unlock(&mut harness);
    click_block(&mut harness, "Alpha");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.editor, source,
        "blank paragraph is not projected"
    );
    let blank_count = harness.app.rich_editor.blocks.len();
    assert_eq!(blank_count, 4);
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret
        .clone();
    assert_eq!(caret.offset, 0);
    // 空段再回车：再开一个空段。
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.rich_editor.blocks.len(), 5);
    assert_eq!(harness.app.editor, source);
    harness.type_text("Beta");
    harness.settle();
    assert_eq!(harness.app.editor, "# Title\n\nAlpha\n\nBeta\n\nTail\n");
    assert!(harness.app.editor.ends_with("\n\nTail\n"));

    // 标题段尾回车：新段落，标题保留。
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(!harness.app.editor.contains("Beta"));
    let rect = editor_rect(&harness);
    let title = paragraph_point(&harness, "Title");
    harness.click_at((rect.x + title.0, rect.y + title.1));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.type_text("Next");
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .starts_with("# Title\n\nNext\n\nAlpha\n\n")
    );
    let _ = std::fs::remove_dir_all(&root);

    // 空文档：回车不报错，随后输入仍建首段。
    let (mut harness, root) = open_document("w3-empty", "");
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    harness.click_at((rect.x + 80.0, rect.y + 30.0));
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.rich_editor.blocks.len(), 2);
    assert_eq!(harness.app.editor, "");
    harness.type_text("Hello");
    harness.settle();
    assert_eq!(harness.app.editor, "Hello");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn backspace_at_block_start_merges_previous_paragraph() {
    let source = "First\n\nSecond\n\nTail\n";
    let (mut harness, root) = open_document("w3-backspace", source);
    unlock(&mut harness);
    click_block(&mut harness, "Second");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Backspace);
    harness.settle();
    assert_eq!(harness.app.editor, "FirstSecond\n\nTail\n");
    assert!(harness.app.dirty);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, source);
    harness.shortcut(Shortcut::command('z').shift());
    harness.settle();
    assert_eq!(harness.app.editor, "FirstSecond\n\nTail\n");

    // 新建空段后段首退格：删掉空段，投影不变。
    let (mut harness, root2) = open_document("w3-backspace-blank", "Alpha\n\nTail\n");
    unlock(&mut harness);
    click_block(&mut harness, "Alpha");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.rich_editor.blocks.len(), 3);
    harness.key(Key::Backspace);
    harness.settle();
    assert_eq!(harness.app.editor, "Alpha\n\nTail\n");
    assert_eq!(harness.app.rich_editor.blocks.len(), 2);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&root2);
}

#[test]
fn paste_via_shortcut_handles_breaks_paragraphs_and_code() {
    let source = "Head\n\nTail\n";
    let (mut harness, root) = open_document("w3-paste", source);
    unlock(&mut harness);
    click_block(&mut harness, "Head");
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.text.push_str("one\n\nTWO\nthree");
    harness.shortcut(Shortcut::command('v'));
    harness.settle();
    assert_eq!(harness.app.editor, "Headone\n\nTWO  \nthree\n\nTail\n");
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, source);
    let _ = std::fs::remove_dir_all(&root);

    // 代码块内粘贴保留原始换行（不转硬换行对象）。
    let (mut harness, root) = open_document("w3-paste-code", "```rust\nlet a;\n```\n");
    unlock(&mut harness);
    click_block(&mut harness, "let a;");
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.text.push_str("\nlet b;");
    harness.shortcut(Shortcut::command('v'));
    harness.settle();
    assert_eq!(harness.app.editor, "```rust\nlet a;\nlet b;\n```\n");
    let _ = std::fs::remove_dir_all(&root);
}

fn assert_mark(harness: &Harness<App>, check: impl Fn(&aimio_richtext::Marks) -> bool) {
    let block = &harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0];
    assert!(
        check(&block.text.marks_at(0)),
        "marks={:?}",
        block.text.marks_at(0)
    );
}

#[test]
fn format_shortcuts_toggle_marks_and_undo() {
    let source = "Hello world\n";
    let (mut harness, root) = open_document("w3-format", source);
    unlock(&mut harness);
    click_block(&mut harness, "Hello");
    all_selected(&mut harness);
    let cases = [
        (Shortcut::command('b'), "**Hello world**", "bold"),
        (Shortcut::command('i'), "*Hello world*", "italic"),
        (Shortcut::command('d').shift(), "~~Hello world~~", "delete"),
        (
            Shortcut::command('h').shift(),
            "==Hello world==",
            "highlight",
        ),
        (Shortcut::command('`'), "`Hello world`", "code"),
    ];
    for (shortcut, expected, name) in cases {
        harness.shortcut(shortcut);
        harness.settle();
        assert_eq!(harness.app.editor, format!("{expected}\n"), "{name}");
        match name {
            "bold" => assert_mark(&harness, |marks| marks.bold),
            "italic" => assert_mark(&harness, |marks| marks.italic),
            "delete" => assert_mark(&harness, |marks| marks.delete),
            "highlight" => assert_mark(&harness, |marks| marks.highlight),
            _ => assert_mark(&harness, |marks| marks.code),
        }
        harness.shortcut(Shortcut::command('z'));
        harness.settle();
        assert_eq!(harness.app.editor, source, "{name} undo");
        // 撤销后选区仍覆盖全文，可继续下一个格式命令。
        assert!(
            !harness
                .app
                .rich_editor
                .editor
                .as_ref()
                .unwrap()
                .selection
                .is_empty()
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn context_menu_lists_rich_commands_and_applies_format() {
    let source = "Hello world\n";
    let (mut harness, root) = open_document("w3-menu", source);
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = click_block(&mut harness, "Hello");
    all_selected(&mut harness);
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    for key in [
        "menu-undo",
        "menu-redo",
        "menu-cut",
        "menu-copy",
        "menu-paste",
        "settings-select-all",
        "settings-editor-selection-bold",
        "settings-editor-selection-italic",
        "settings-editor-selection-strike",
        "settings-editor-selection-highlight",
        "settings-editor-selection-code",
        "settings-editor-selection-link",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("settings-editor-selection-bold"));
    harness.settle();
    assert_eq!(harness.app.editor, "**Hello world**\n");
    // 菜单命令不丢选区：再次右键点斜体叠加。
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("settings-editor-selection-italic"));
    harness.settle();
    assert!(harness.app.editor.contains("Hello world"));
    let block = &harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0];
    let marks = block.text.marks_at(0);
    assert!(marks.bold && marks.italic, "marks={marks:?}");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "**Hello world**\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn link_shortcut_panel_applies_url_and_escape_cancels() {
    let source = "Hello world\n";
    let (mut harness, root) = open_document("w3-link", source);
    unlock(&mut harness);
    click_block(&mut harness, "Hello");
    all_selected(&mut harness);
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(!harness.all(Role::TextInput).is_empty(), "link panel opens");
    harness.type_text("https://example.com");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "[Hello world](https://example.com)\n");
    assert!(
        harness.all(Role::TextInput).is_empty(),
        "panel closes on apply"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, source);

    // Esc 取消：不改文档，面板关闭。
    all_selected(&mut harness);
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(!harness.all(Role::TextInput).is_empty());
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.all(Role::TextInput).is_empty());
    assert_eq!(harness.app.editor, source);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn drag_selection_auto_scrolls_near_viewport_edge() {
    let mut markdown = String::new();
    for index in 0..60 {
        markdown.push_str(&format!(
            "Paragraph {index:02} with enough text to wrap a little.\n\n"
        ));
    }
    let (mut harness, root) = open_document("w3-drag", &markdown);
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "Paragraph 00");
    harness.press_at((rect.x + x, rect.y + y));
    let view_h = harness.app.rich_editor.view_h;
    let bottom = (rect.x + x, rect.y + view_h - 4.0);
    for _ in 0..12 {
        harness.move_to(bottom);
    }
    assert!(
        harness.app.rich_editor.view_offset > 100.0,
        "auto scroll advances view offset: {}",
        harness.app.rich_editor.view_offset
    );
    harness.release_at(bottom);
    harness.settle();
    let editor = harness.app.rich_editor.editor.as_ref().unwrap();
    let (start, end) = editor.doc.ordered_selection(&editor.selection);
    assert_ne!(start.block, end.block, "drag selection spans blocks");
    assert!(
        harness.app.rich_editor.view_offset > 100.0,
        "view offset retained after release"
    );
    let _ = std::fs::remove_dir_all(&root);
}
