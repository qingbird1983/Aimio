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
fn split_copy_and_select_all_from_focused_source_editor_stay_in_source() {
    let (fixture, doc) = common::with_doc("split-copy", "# Title\n\nbody\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.shortcut(Shortcut::command('a'));
    let frame = harness.shortcut(Shortcut::command('c'));
    assert_eq!(
        frame.clipboard.as_deref(),
        Some("# Title\n\nbody\n"),
        "split copy must keep raw Markdown from the focused source editor"
    );
    harness.type_text("hello");
    assert_eq!(
        editor_value(&harness),
        "hello",
        "typing replaces the full source selection, not a preview-clamped range"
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
    let before = harness.app.source_scroll_offset();
    // 连续回车把光标推到视口底之外；滚动跟随使偏移下移。
    // cpui 0.5 起无障碍矩形裁到滚动视口，画布 rect 不再随滚动上移，故改以滚动偏移断言。
    for _ in 0..60 {
        harness.key(Key::Enter);
    }
    harness.settle();
    let after = harness.app.source_scroll_offset();
    assert!(
        after > before + 10.0,
        "typing past the viewport must scroll the editor: before={before} after={after}"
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
    common::wait_until(&mut harness, common::WAIT_MS, "preview loaded", |h| {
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

/// 空文档（全空格行）里，文本区唯一够高的深色竖条是光标竖条：
/// 按列统计非背景像素，返回最靠右的满高列（逻辑 x）；隐藏相位返回 None。
fn caret_column(harness: &Harness<impl cpui::App>, rect: cpui::Rect) -> Option<f32> {
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / 1300.0;
    let stride = snapshot.width as usize;
    let y0 = ((rect.y + 6.0) * scale).floor().max(0.0) as usize;
    let y1 = ((rect.y + 24.0) * scale).ceil().min(snapshot.height as f32) as usize;
    let x0 = ((rect.x + 30.0) * scale).floor().max(0.0) as usize;
    let x1 = (rect.right() * scale).ceil().min(snapshot.width as f32) as usize;
    if y1 <= y0 || x1 <= x0 {
        return None;
    }
    let bg =
        snapshot.pixels[y0 * stride + ((rect.x + rect.w * 0.5) * scale) as usize] & 0x00ff_ffff;
    let threshold = (y1 - y0) / 2;
    let mut best: Option<(usize, usize)> = None;
    for x in x0..x1 {
        let count = (y0..y1)
            .filter(|&y| snapshot.pixels[y * stride + x] & 0x00ff_ffff != bg)
            .count();
        if count >= threshold && best.is_none_or(|(_, c)| count >= c) {
            best = Some((x, count));
        }
    }
    best.map(|(x, _)| x as f32 / scale)
}

/// 等到光标进入可见相位：先到隐藏相位，再等它重新出现（即新周期的起点）。
fn visible_caret_x(harness: &mut Harness<impl cpui::App>, rect: cpui::Rect) -> f32 {
    use std::time::Duration;
    for _ in 0..40 {
        if caret_column(harness, rect).is_none() {
            break;
        }
        harness.advance(Duration::from_millis(50));
    }
    for _ in 0..40 {
        harness.advance(Duration::from_millis(50));
        if let Some(x) = caret_column(harness, rect) {
            return x;
        }
    }
    panic!("caret never becomes visible");
}

#[test]
fn source_caret_glides_between_columns_and_snaps_without_motion() {
    use std::time::Duration;
    // 全空格行：没有字形墨迹，光标竖条是文本区唯一深色像素。
    let (fixture, doc) = common::with_doc("source-caret-glide", "        ");
    let mut harness = Harness::with(
        cpui_test::Setup::new()
            .motion(true)
            .size(1300, 820)
            .theme(aimio_app::theme(false)),
        aimio_app::offscreen("document", Some(doc), Some(fixture.root.clone()), false),
    );
    harness.ctx.set_keymap(aimio_app::default_keymap());
    common::wait_idle(&mut harness, common::WAIT_MS);
    let rect = harness.only(Role::MultilineTextInput).rect();
    harness.click_at((rect.x + 10.0, rect.y + 12.0)); // 行号区 → 光标在 0 列
    harness.settle();
    let start = visible_caret_x(&mut harness, rect);
    harness.key(Key::End);
    // 按键帧光标不能瞬移到行末：先经过中间列。
    let mut saw_between = false;
    let mut max_x = start;
    for _ in 0..48 {
        harness.advance(Duration::from_millis(16));
        let sampled = caret_column(&harness, rect);
        if let Some(x) = sampled {
            max_x = max_x.max(x);
            if x > start + 2.0 && x < start + 30.0 {
                saw_between = true;
                break;
            }
        }
    }
    assert!(
        saw_between,
        "caret glides through intermediate columns: start={start} max={max_x}"
    );
    // 继续推进：弹簧收敛到行末（8 个空格 ≈ 64px）。
    for _ in 0..60 {
        harness.advance(Duration::from_millis(50));
        if let Some(x) = caret_column(&harness, rect) {
            max_x = max_x.max(x);
            if x > start + 40.0 {
                break;
            }
        }
    }
    assert!(
        max_x > start + 40.0,
        "caret reaches the line end: start={start} max={max_x}"
    );

    // reduce_motion：同样的操作立即落在行末。
    let (fixture, doc) = common::with_doc("source-caret-snap", "        ");
    let mut reduced = Harness::with(
        cpui_test::Setup::new()
            .size(1300, 820)
            .theme(aimio_app::theme(false)),
        aimio_app::offscreen("document", Some(doc), Some(fixture.root.clone()), false),
    );
    reduced.ctx.set_keymap(aimio_app::default_keymap());
    common::wait_idle(&mut reduced, common::WAIT_MS);
    let rect = reduced.only(Role::MultilineTextInput).rect();
    reduced.click_at((rect.x + 10.0, rect.y + 12.0));
    reduced.settle();
    let start = visible_caret_x(&mut reduced, rect);
    reduced.key(Key::End);
    let mut landed = start;
    for _ in 0..20 {
        reduced.advance(Duration::from_millis(16));
        if let Some(x) = caret_column(&reduced, rect) {
            landed = x;
            break;
        }
    }
    assert!(
        landed > start + 40.0,
        "reduce_motion snaps the caret to the line end: start={start} landed={landed}"
    );
}

/// 审计 45·6：CRLF 文档下行尾输入、Enter、Backspace/Delete 不得拆坏 `\r\n`。
#[test]
fn crlf_document_edits_preserve_line_endings() {
    // 行尾（End/点击行尾）输入保持在 `\r\n` 之前。
    let (fixture, doc) = common::with_doc("source-crlf-type", "abc\r\ndef\r\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.key(Key::End);
    harness.type_text("X");
    assert_eq!(editor_value(&harness), "abcX\r\ndef\r\n");

    // Delete 在行尾删除整对 `\r\n`，不留下裸 `\r`。
    let (fixture, doc) = common::with_doc("source-crlf-delete", "abc\r\ndef\r\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.key(Key::End);
    harness.key(Key::Delete);
    assert_eq!(editor_value(&harness), "abcdef\r\n");

    // Backspace 跨行删除整对 `\r\n`，不留下裸 `\n`。
    let (fixture, doc) = common::with_doc("source-crlf-backspace", "abc\r\ndef\r\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.key(Key::End);
    harness.key(Key::Right);
    harness.key(Key::Backspace);
    assert_eq!(editor_value(&harness), "abcdef\r\n");

    // Enter 沿用文件换行风格（CRLF）。
    let (fixture, doc) = common::with_doc("source-crlf-enter", "abc\r\ndef\r\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    focus_editor(&mut harness);
    harness.key(Key::End);
    harness.key(Key::Enter);
    harness.type_text("Z");
    assert_eq!(editor_value(&harness), "abc\r\nZ\r\ndef\r\n");
}
