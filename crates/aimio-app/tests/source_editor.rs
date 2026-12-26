//! Phase-9 自研源码编辑器行为测试（Harness 黑盒）：
//! 输入/保存/撤销重做、Tab 多行缩进、选区命令、查找全部替换一步撤销、鼠标点击定位。

mod common;

use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

fn editor_value(harness: &Harness<impl cpui::App>) -> String {
    harness
        .only(Role::MultilineTextInput)
        .node
        .value()
        .unwrap_or_default()
        .to_owned()
}

fn focus_editor(harness: &mut Harness<impl cpui::App>) {
    let rect = harness.only(Role::MultilineTextInput).rect();
    harness.click_at((rect.x + 80.0, rect.y + 12.0));
    harness.settle();
    let focused = harness.focused().expect("editor receives focus");
    assert_eq!(focused.node.role(), Role::MultilineTextInput);
}

#[test]
fn typing_select_all_undo_redo_and_save() {
    let (fixture, doc) = common::with_doc("source-type", "# Title\n\nbody\n");
    let mut harness = common::open(
        "document",
        Some(doc.clone()),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    let original = editor_value(&harness);
    assert_eq!(original, "# Title\n\nbody\n");

    focus_editor(&mut harness);
    harness.shortcut(Shortcut::command('a'));
    harness.type_text("hello");
    assert_eq!(
        editor_value(&harness),
        "hello",
        "typing replaces the selection"
    );

    // Ctrl+Z 撤销整次替换回原文；Ctrl+Y 重做。
    harness.shortcut(Shortcut::command('z'));
    assert_eq!(
        editor_value(&harness),
        original,
        "undo restores the document"
    );
    harness.shortcut(Shortcut::command('y'));
    assert_eq!(editor_value(&harness), "hello", "redo brings the edit back");

    // Ctrl+S 写回磁盘。
    harness.shortcut(Shortcut::command('s'));
    harness.settle();
    assert_eq!(std::fs::read_to_string(&doc).unwrap(), "hello");

    // 连续打字合并成一步撤销。
    harness.type_text(" world");
    assert_eq!(editor_value(&harness), "hello world");
    harness.shortcut(Shortcut::command('z'));
    assert_eq!(
        editor_value(&harness),
        "hello",
        "continuing typing merges into one undo step"
    );
}

#[test]
fn tab_indents_and_outdents_multi_line_selection_keeping_focus() {
    let (fixture, doc) = common::with_doc("source-tab", "a\nb\nc\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.shortcut(Shortcut::command('a'));
    harness.key(Key::Tab);
    assert_eq!(editor_value(&harness), "    a\n    b\n    c\n");
    assert_eq!(
        harness.focused().map(|e| e.node.role()),
        Some(Role::MultilineTextInput),
        "Tab indents instead of moving focus away"
    );

    harness.shortcut(Shortcut::new(Key::Tab).shift());
    assert_eq!(
        editor_value(&harness),
        "a\nb\nc\n",
        "Shift+Tab removes the indent"
    );
    assert_eq!(
        harness.focused().map(|e| e.node.role()),
        Some(Role::MultilineTextInput),
        "Shift+Tab keeps focus in the editor"
    );

    // 撤销键 Esc? 保持文本。
    harness.shortcut(Shortcut::command('z'));
    assert_eq!(
        editor_value(&harness),
        "    a\n    b\n    c\n",
        "outdent is one undo step"
    );
}

#[test]
fn selection_commands_wrap_and_unwrap() {
    let (fixture, doc) = common::with_doc("source-bold", "hello world");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.shortcut(Shortcut::command('a'));
    harness.shortcut(Shortcut::command('b'));
    assert_eq!(editor_value(&harness), "**hello world**");
    harness.shortcut(Shortcut::command('b'));
    assert_eq!(
        editor_value(&harness),
        "hello world",
        "second Ctrl+B unwraps"
    );
}

#[test]
fn shortcuts_do_not_edit_the_hidden_editor_outside_the_source_view() {
    let (fixture, doc) = common::with_doc("source-hidden", "hello");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.shortcut(Shortcut::command('a'));
    // 切到纯预览（编辑器不再渲染）再按加粗：不能改隐藏的源码文本。
    harness.shortcut(Shortcut::command('3'));
    harness.settle();
    assert!(
        harness.all(Role::MultilineTextInput).is_empty(),
        "preview-only hides the source editor"
    );
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    // 回到源码布局核对文本未被改动。
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(editor_value(&harness), "hello");
}

#[test]
fn typing_keeps_the_caret_inside_the_viewport() {
    let text = (0..80).map(|i| format!("line {i}\n")).collect::<String>();
    let (fixture, doc) = common::with_doc("source-scroll", &text);
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 600),
    );
    focus_editor(&mut harness);
    let before = harness.only(Role::MultilineTextInput).rect();
    // 连续回车把光标推到视口底之外；滚动跟随后画布整体上移。
    for _ in 0..60 {
        harness.key(Key::Enter);
    }
    harness.settle();
    let after = harness.only(Role::MultilineTextInput).rect();
    assert!(
        after.y < before.y - 10.0,
        "typing past the viewport must scroll the editor: before={before:?} after={after:?}"
    );
}

#[test]
fn find_and_replace_shortcuts_are_ignored_outside_editor_layouts() {
    let (fixture, doc) = common::with_doc("source-find-layout", "# Title\n\nBody text.\n");
    let mut harness = common::open(
        "preview",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    common::wait_until(&mut harness, 5000, "preview loaded", |h| {
        h.all(Role::Label)
            .iter()
            .any(|label| label.name() == Some("Title"))
    });
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    harness.shortcut(Shortcut::command('h'));
    harness.settle();
    assert!(
        harness.all(Role::TextInput).is_empty(),
        "preview has no find bar"
    );
    // 切回源码布局后，预览里的 Ctrl+F/Ctrl+H 不应留下隐藏的查找面板。
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert!(
        harness.all(Role::TextInput).is_empty(),
        "find bar must not open from preview shortcut"
    );
    // 源码布局下快捷键照常生效。
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(
        !harness.all(Role::TextInput).is_empty(),
        "Ctrl+F opens the find bar in source layout"
    );
}

#[test]
fn replace_all_is_one_undo_step() {
    let (fixture, doc) = common::with_doc("source-replace", "foo bar foo\nfoo\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.shortcut(Shortcut::command('h'));
    harness.settle();

    let inputs = harness.all(Role::TextInput);
    assert!(inputs.len() >= 2, "find and replace inputs are shown");
    let query = inputs[0].center();
    let replacement = inputs[1].center();
    harness.click_at(query);
    harness.type_text("foo");
    harness.click_at(replacement);
    harness.type_text("baz");
    harness.click(Role::Button, common::label("editor-replace-all"));
    harness.settle();
    assert_eq!(editor_value(&harness), "baz bar baz\nbaz\n");

    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness.all(Role::TextInput).is_empty(),
        "Escape closes the replace bar before refocusing the editor"
    );
    focus_editor(&mut harness);
    harness.shortcut(Shortcut::command('z'));
    assert_eq!(
        editor_value(&harness),
        "foo bar foo\nfoo\n",
        "replace all is undone in one step"
    );
}

#[test]
fn double_click_selects_a_word_and_drag_selects_a_range() {
    let (fixture, doc) = common::with_doc("source-select", "# Title\n\nBody text.\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    let rect = harness.only(Role::MultilineTextInput).rect();
    // 双击第一行 "Title" 附近：选词后输入 Q 只替换该词。
    let at = (rect.x + 70.0, rect.y + 12.0);
    harness.click_at(at);
    harness.click_at(at);
    harness.settle();
    harness.type_text("Q");
    let value = editor_value(&harness);
    assert!(
        !value.contains("Title"),
        "double click selected a word: {value:?}"
    );
    assert!(
        value.starts_with("# "),
        "only the word was replaced: {value:?}"
    );

    let (fixture, doc) = common::with_doc("source-drag", "hello world\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    let rect = harness.only(Role::MultilineTextInput).rect();
    let y = rect.y + 12.0;
    harness.press_at((rect.x + 50.0, y));
    harness.move_to((rect.x + 100.0, y));
    harness.release_at((rect.x + 100.0, y));
    harness.settle();
    harness.type_text("Q");
    let value = editor_value(&harness);
    assert!(
        value.contains('Q'),
        "typing replaces the dragged selection: {value:?}"
    );
    assert!(
        value.len() < "hello world\n".len(),
        "a drag selected several characters: {value:?}"
    );
}

#[test]
fn mouse_click_places_the_caret_in_the_first_line() {
    let (fixture, doc) = common::with_doc("source-mouse", "# Title\n\nbody\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    let rect = harness.only(Role::MultilineTextInput).rect();
    // x 落在文本列内（gutter 右侧），y 落在第一行。
    harness.click_at((rect.x + 80.0, rect.y + 12.0));
    harness.settle();
    harness.type_text("Z");
    let value = editor_value(&harness);
    assert!(
        value.lines().next().is_some_and(|line| line.contains('Z')),
        "typed text lands in the first line: {value:?}"
    );
    assert_eq!(value.lines().count(), 3, "line count unchanged");
}

fn editor_pixels(harness: &Harness<impl cpui::App>, rect: cpui::Rect) -> Vec<u32> {
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / 1300.0;
    let stride = snapshot.width as usize;
    let x0 = (rect.x * scale).floor().max(0.0) as usize;
    let y0 = (rect.y * scale).floor().max(0.0) as usize;
    let x1 = (rect.right() * scale).ceil().min(snapshot.width as f32) as usize;
    let y1 = (rect.bottom() * scale).ceil().min(snapshot.height as f32) as usize;
    let mut pixels = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            pixels.push(snapshot.pixels[y * stride + x]);
        }
    }
    pixels
}

#[test]
fn focused_editor_draws_and_blinks_the_caret() {
    use std::time::Duration;
    let (fixture, doc) = common::with_doc("source-caret", "alpha\nbeta\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    let rect = harness.only(Role::MultilineTextInput).rect();
    let unfocused = editor_pixels(&harness, rect);

    // 点行号区：聚焦并把光标落在 0 列（不与字形重叠）。
    harness.click_at((rect.x + 10.0, rect.y + 12.0));
    harness.settle();

    // 半周期内必须重绘出光标竖条：把 focused 时编辑区像素与失焦基线区分开。
    let mut focused = None;
    for _ in 0..30 {
        let pixels = editor_pixels(&harness, rect);
        if pixels != unfocused {
            focused = Some(pixels);
            break;
        }
        harness.advance(Duration::from_millis(50));
    }
    let focused = focused.expect("focused editor paints the caret within one blink period");

    // 再过半周期，cursor 像素必须熄灭（闪烁重绘已调度）。
    let mut hidden = false;
    for _ in 0..30 {
        harness.advance(Duration::from_millis(50));
        if editor_pixels(&harness, rect) == unfocused {
            hidden = true;
            break;
        }
    }
    assert!(hidden, "caret blinks off after half a period");
    assert_ne!(focused, unfocused);
}
