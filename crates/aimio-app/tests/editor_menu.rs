//! Q-161 P5：源码编辑器共享编辑命令 + 右键菜单（撤销/重做/剪切/复制/粘贴/全选/选区命令）
//! 的 Harness 行为测试，以及键盘快捷键同路径回归。

mod common;

use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

fn editor_text(harness: &Harness<impl cpui::App>) -> String {
    harness
        .only(Role::MultilineTextInput)
        .node
        .value()
        .unwrap_or_default()
        .to_owned()
}

fn editor_rect(harness: &Harness<impl cpui::App>) -> cpui::Rect {
    harness.only(Role::MultilineTextInput).rect()
}

fn focus_editor(harness: &mut Harness<impl cpui::App>) {
    let rect = editor_rect(harness);
    harness.click_at((rect.x + 60.0, rect.y + 12.0));
    harness.settle();
    assert_eq!(
        harness.focused().map(|e| e.node.role()),
        Some(Role::MultilineTextInput)
    );
}

fn open_editor_menu(harness: &mut Harness<impl cpui::App>) {
    let rect = editor_rect(harness);
    // 点在行首 gutter（命中选区起点 0，落在全选 0..len 内，不折叠选区）。
    harness.secondary_click_at((rect.x + 6.0, rect.y + 12.0));
    harness.settle();
}

fn pick(harness: &mut Harness<impl cpui::App>, id: &'static str) -> cpui::FrameOutput {
    // 官方菜单按真实指针路径关闭外部按压：先把指针移到菜单项再点击。
    harness.hover(Role::MenuItem, common::label(id));
    let frame = harness.click(Role::MenuItem, common::label(id));
    harness.settle();
    frame
}

#[test]
fn context_menu_lists_edit_commands_and_disables_unavailable_ones() {
    let (fixture, doc) = common::with_doc("menu-edits", "hello");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    open_editor_menu(&mut harness);
    for id in [
        "menu-undo",
        "menu-redo",
        "menu-cut",
        "menu-copy",
        "menu-paste",
        "settings-select-all",
        "settings-editor-selection-bold",
        "settings-editor-selection-code",
        "settings-editor-selection-link",
        "settings-translate-selection",
    ] {
        harness.get(Role::MenuItem, common::label(id));
    }

    // No selection / no history: copy and cut are disabled and leave the menu open.
    let frame = pick(&mut harness, "menu-copy");
    assert!(
        frame.clipboard.is_none(),
        "copy without selection must do nothing"
    );
    harness.get(Role::MenuItem, common::label("menu-copy"));
    let frame = pick(&mut harness, "menu-cut");
    assert!(frame.clipboard.is_none());
    harness.get(Role::MenuItem, common::label("menu-cut"));
    assert_eq!(editor_text(&harness), "hello");
    harness.key(Key::Escape);
    harness.settle();

    // Select all, then copy through the menu; the menu closes and focus returns to the editor.
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    open_editor_menu(&mut harness);
    let frame = pick(&mut harness, "menu-copy");
    assert_eq!(frame.clipboard.as_deref(), Some("hello"));
    assert!(
        harness
            .find(Role::MenuItem, common::label("menu-copy"))
            .is_none(),
        "choosing an item closes the menu"
    );
    assert_eq!(
        harness.focused().map(|e| e.node.role()),
        Some(Role::MultilineTextInput),
        "focus returns to the editor after the menu closes"
    );

    // Cut empties the editor; undo/redo through the menu restore and re-apply it.
    open_editor_menu(&mut harness);
    let frame = pick(&mut harness, "menu-cut");
    assert_eq!(frame.clipboard.as_deref(), Some("hello"));
    assert_eq!(editor_text(&harness), "");
    open_editor_menu(&mut harness);
    pick(&mut harness, "menu-undo");
    assert_eq!(editor_text(&harness), "hello");
    open_editor_menu(&mut harness);
    pick(&mut harness, "menu-redo");
    assert_eq!(editor_text(&harness), "");
    open_editor_menu(&mut harness);
    pick(&mut harness, "menu-undo");
    assert_eq!(editor_text(&harness), "hello");

    // Select-all menu item selects the whole document (verified through keyboard copy).
    open_editor_menu(&mut harness);
    pick(&mut harness, "settings-select-all");
    let frame = harness.shortcut(Shortcut::command('c'));
    assert_eq!(frame.clipboard.as_deref(), Some("hello"));
}

#[test]
fn context_menu_wrap_commands_apply_to_selection() {
    let (fixture, doc) = common::with_doc("menu-wrap", "hello");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.shortcut(Shortcut::command('a'));
    harness.settle();

    open_editor_menu(&mut harness);
    pick(&mut harness, "settings-editor-selection-bold");
    assert_eq!(editor_text(&harness), "**hello**");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(editor_text(&harness), "hello");

    // Selection is restored after wrapping; all is still selected for the next command.
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    open_editor_menu(&mut harness);
    pick(&mut harness, "settings-editor-selection-code");
    assert_eq!(editor_text(&harness), "`hello`");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();

    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    open_editor_menu(&mut harness);
    pick(&mut harness, "settings-editor-selection-link");
    assert_eq!(editor_text(&harness), "[hello]()");
}

#[test]
fn keyboard_shortcuts_use_the_shared_command_layer() {
    let (fixture, doc) = common::with_doc("menu-keys", "hello world");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);

    // Copy / cut / undo / redo through the same shortcuts as before.
    harness.shortcut(Shortcut::command('a'));
    let frame = harness.shortcut(Shortcut::command('c'));
    assert_eq!(frame.clipboard.as_deref(), Some("hello world"));
    let frame = harness.shortcut(Shortcut::command('x'));
    assert_eq!(frame.clipboard.as_deref(), Some("hello world"));
    assert_eq!(editor_text(&harness), "");
    harness.shortcut(Shortcut::command('z'));
    assert_eq!(editor_text(&harness), "hello world");
    harness.shortcut(Shortcut::command('y'));
    assert_eq!(editor_text(&harness), "");
    harness.shortcut(Shortcut::command('z'));
    assert_eq!(editor_text(&harness), "hello world");

    // Typing still uses the editor input path and stays undoable.
    harness.type_text("!");
    assert_eq!(editor_text(&harness), "!");
    harness.shortcut(Shortcut::command('z'));
    assert_eq!(editor_text(&harness), "hello world");
}
