//! Phase-11 W2 Harness 行为测试：编辑页查找/替换门控、模型可见叶匹配、高亮/跳转滚动、
//! 替换当前/全部（一步撤销、中文）与 10,000 命中上限标记。

use aimio_i18n::tr;
use aimio_richtext::DocPos;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::geometry;
use super::layout;
use super::tests::{editor_rect, open_document, unlock};
use crate::app::{App, Layout};

fn type_query(harness: &mut Harness<App>, query: &str) {
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(
        harness.app.rich_editor.find.open,
        "Ctrl+F opens the rich find bar"
    );
    harness.type_text(query);
    harness.settle();
}

/// 命中起点在页面内的窗口坐标（仅滚动为 0 且测试在开头段落用；x 取行内 32px 处）。
fn match_window_point(harness: &Harness<App>, index: usize) -> (f32, f32) {
    let state = &harness.app.rich_editor;
    let matched = &state.find.results.matches[index];
    let pos = DocPos {
        block: matched.block,
        path: matched.path.clone(),
        offset: matched.range.start,
    };
    let block_index = geometry::find_display_block(state, &pos).expect("display block");
    let block = &state.blocks[block_index];
    let cached = state.cache.get(&block.key).expect("layout");
    let layout = &cached.layout;
    let (_, line) = layout::line_for_offset(&layout.lines, matched.range.start);
    let rect = editor_rect(harness);
    let x = rect.x + state.col_x + layout.text_x + line.x + 32.0;
    let y = rect.y + state.ys[block_index] + layout.top_pad + line.top + 1.0;
    (x, y)
}

fn pixel_at(harness: &Harness<App>, x: f32, y: f32) -> u32 {
    let snapshot = harness.snapshot();
    let width = snapshot.width as usize;
    let height = snapshot.height as usize;
    let px = (x.max(0.0) as usize).min(width - 1);
    let py = (y.max(0.0) as usize).min(height - 1);
    snapshot.pixels[py * width + px] & 0x00ff_ffff
}

fn rgb(pixel: u32) -> (i32, i32, i32) {
    (
        ((pixel >> 16) & 0xff) as i32,
        ((pixel >> 8) & 0xff) as i32,
        (pixel & 0xff) as i32,
    )
}

fn near(pixel: u32, expected: (i32, i32, i32), tolerance: i32) -> bool {
    let (r, g, b) = rgb(pixel);
    (r - expected.0).abs() <= tolerance
        && (g - expected.1).abs() <= tolerance
        && (b - expected.2).abs() <= tolerance
}

fn blend_faded(background: u32, accent: u32, alpha: f32) -> (i32, i32, i32) {
    let sa = (alpha * 255.0 + 0.5) as i32;
    let da = 255 - sa;
    let bg = rgb(background);
    let fg = rgb(accent);
    let mix = |b: i32, f: i32| (f * sa + b * da + 127) / 255;
    (mix(bg.0, fg.0), mix(bg.1, fg.1), mix(bg.2, fg.2))
}

fn block_top(harness: &Harness<App>, index: usize) -> f32 {
    let state = &harness.app.rich_editor;
    let matched = &state.find.results.matches[index];
    let pos = DocPos {
        block: matched.block,
        path: matched.path.clone(),
        offset: matched.range.start,
    };
    let block = geometry::find_display_block(state, &pos).expect("display block");
    state.ys[block]
}

#[test]
fn find_shortcuts_gate_between_editing_page_and_source_editor() {
    let (mut harness, root) = open_document("w2-find-gate", "alpha beta\n");
    unlock(&mut harness);
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(harness.app.rich_editor.find.open);
    assert!(!harness.app.find.open, "source find state stays separate");
    assert_eq!(
        harness.all(Role::TextInput).len(),
        1,
        "rich find query input is shown"
    );
    harness.shortcut(Shortcut::command('h'));
    harness.settle();
    assert!(harness.app.rich_editor.find.open);
    assert!(harness.app.rich_editor.find.replace_open);
    assert_eq!(
        harness.all(Role::TextInput).len(),
        2,
        "replace row expands with its own input"
    );
    // Esc 关闭查找条并回焦编辑区：继续键入直接写正文。
    harness.key(Key::Escape);
    harness.settle();
    assert!(!harness.app.rich_editor.find.open);
    assert!(!harness.app.rich_editor.find.replace_open);
    harness.type_text("X");
    harness.settle();
    assert!(
        harness.app.editor.contains('X'),
        "editor regains focus after closing find: {:?}",
        harness.app.editor
    );
    // 源码布局快捷方式只作用于源码查找状态，不污染编辑页查找。
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Source);
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(harness.app.find.open);
    assert!(
        !harness.app.rich_editor.find.open,
        "source shortcut must not open the hidden rich find state"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn find_matches_visible_leaves_skips_objects_sources_and_truncates() {
    let markdown = "# target heading\n\nalpha **target** $target$ beta target\n\n```rust\nlet target = 1;\n```\n\n| h1 | target |\n| --- | --- |\n| target | x |\n\n$$\ntarget\n$$\n";
    let (mut harness, root) = open_document("w2-find-scope", markdown);
    unlock(&mut harness);
    type_query(&mut harness, "target");
    let state = &harness.app.rich_editor;
    let matches = &state.find.results.matches;
    assert!(!state.find.results.truncated);
    assert_eq!(matches.len(), 6, "matches={matches:?}");
    let math_id = state
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, aimio_richtext::BlockKind::MathBlock { .. }))
        .unwrap()
        .id;
    assert!(
        matches.iter().all(|matched| matched.block != math_id),
        "math source box does not participate in find"
    );
    // 代码块与表格单元格（含表头与数据行）均可命中。
    let kinds: Vec<_> = matches
        .iter()
        .map(|matched| {
            let block_index = geometry::find_display_block(
                state,
                &DocPos {
                    block: matched.block,
                    path: matched.path.clone(),
                    offset: matched.range.start,
                },
            )
            .unwrap();
            state.blocks[block_index].kind
        })
        .collect();
    assert!(
        kinds.contains(&super::display::DisplayKind::Code),
        "code block content participates in find: {kinds:?}"
    );
    assert!(
        kinds
            .iter()
            .filter(|kind| **kind == super::display::DisplayKind::TableCell)
            .count()
            == 2
    );
    let _ = std::fs::remove_dir_all(&root);

    // 命中上限 10,000：truncated 标记 + 计数旁 `+` 提示。
    let long = "a ".repeat(10_005);
    let (mut harness, root) = open_document("w2-find-limit", &long);
    unlock(&mut harness);
    type_query(&mut harness, "a");
    let find = &harness.app.rich_editor.find;
    assert_eq!(find.results.matches.len(), 10_000);
    assert!(find.results.truncated, "limit flag is set");
    harness.get(Role::Label, "+");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn find_highlight_all_current_jump_scroll() {
    let (mut harness, root) = open_document("w2-find-color", "needle alpha\n\nneedle beta\n");
    unlock(&mut harness);
    type_query(&mut harness, "needle");
    assert_eq!(harness.app.rich_editor.find.results.matches.len(), 2);
    let (x0, y0) = match_window_point(&harness, 0);
    let (x1, y1) = match_window_point(&harness, 1);
    let rect = editor_rect(&harness);
    let background = pixel_at(&harness, rect.x + 4.0, rect.y + 4.0);
    let current = pixel_at(&harness, x0, y0);
    let faded = pixel_at(&harness, x1, y1);
    assert!(
        near(current, (0xfa, 0xb8, 0x18), 3),
        "current match uses solid amber, pixel={current:#08x}"
    );
    let expected = blend_faded(background, 0xfab818, 0.22);
    assert!(
        near(faded, expected, 4),
        "other matches use faded amber: pixel={faded:#08x} expected={expected:?} bg={background:#08x}"
    );
    // 跳转下一个：当前命中换到第二处，像素颜色随之交换；不改变编辑器选区。
    let before_selection = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .clone();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.rich_editor.find.current, 1);
    assert_eq!(
        harness.app.rich_editor.editor.as_ref().unwrap().selection,
        before_selection,
        "find jump does not move the model selection"
    );
    let current_after = pixel_at(&harness, x1, y1);
    let faded_after = pixel_at(&harness, x0, y0);
    assert!(near(current_after, (0xfa, 0xb8, 0x18), 3));
    assert!(near(faded_after, expected, 4));
    let _ = std::fs::remove_dir_all(&root);

    // 长文档：Enter / Shift+Enter 切换命中并滚动到命中可见（不靠选区跟随）。
    let mut long = String::new();
    long.push_str("needle top\n\n");
    for index in 0..80 {
        long.push_str(&format!("paragraph {index} filler text\n\n"));
    }
    long.push_str("needle bottom\n");
    let (mut harness, root) = open_document("w2-find-scroll", &long);
    unlock(&mut harness);
    type_query(&mut harness, "needle");
    assert_eq!(harness.app.rich_editor.find.results.matches.len(), 2);
    assert_eq!(harness.app.rich_editor.find.current, 0);
    let bottom_y = block_top(&harness, 1);
    assert!(
        bottom_y > harness.app.rich_editor.view_h + harness.app.rich_editor.view_offset,
        "second match starts off screen"
    );
    harness.key(Key::Enter);
    harness.settle();
    harness.settle();
    let state = &harness.app.rich_editor;
    assert_eq!(state.find.current, 1);
    assert!(
        state.view_offset > 0.0,
        "jumping to an off-screen match scrolls to it"
    );
    let top_y = block_top(&harness, 1);
    assert!(
        top_y >= state.view_offset - 1.0 && top_y <= state.view_offset + state.view_h + 1.0,
        "match block is inside viewport: y={top_y} offset={} view_h={}",
        state.view_offset,
        state.view_h
    );
    harness.shortcut(Shortcut::new(Key::Enter).shift());
    harness.settle();
    harness.settle();
    let state = &harness.app.rich_editor;
    assert_eq!(state.find.current, 0, "Shift+Enter jumps to previous match");
    let first_y = block_top(&harness, 0);
    assert!(
        first_y >= state.view_offset - 1.0 && first_y <= state.view_offset + state.view_h + 1.0,
        "first match is back inside viewport: y={first_y} offset={} view_h={}",
        state.view_offset,
        state.view_h
    );
    assert!(
        state.view_offset < bottom_y,
        "jumping back scrolls toward the first match: offset={} bottom={bottom_y}",
        state.view_offset
    );
    let _ = std::fs::remove_dir_all(&root);
}

fn click_canvas(harness: &mut Harness<App>) {
    let rect = editor_rect(harness);
    harness.click_at((rect.x + 40.0, rect.y + 120.0));
    harness.settle();
}

#[test]
fn replace_current_all_undo_and_chinese() {
    let (mut harness, root) = open_document("w2-replace", "foo foo\n\nfoo\n");
    unlock(&mut harness);
    type_query(&mut harness, "foo");
    harness.shortcut(Shortcut::command('h'));
    harness.settle();
    assert!(harness.app.rich_editor.find.replace_open);
    let inputs = harness.all(Role::TextInput);
    assert_eq!(inputs.len(), 2);
    harness.click_at(inputs[1].center());
    harness.settle();
    harness.type_text("中文");
    harness.settle();
    // 替换输入框 Enter = 替换当前命中（独立撤销步），随后定位到替换点之后的下一个命中。
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "中文 foo\n\nfoo\n");
    let find = &harness.app.rich_editor.find;
    assert_eq!(find.results.matches.len(), 2);
    assert_eq!(find.replacement, "中文");
    assert_eq!(
        find.current, 0,
        "current advances to next match after replacement"
    );
    // 点击编辑区回焦后 Ctrl+Z 只撤销模型替换（独立一步）。
    click_canvas(&mut harness);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(
        harness.app.editor, "foo foo\n\nfoo\n",
        "replace current is one undo step"
    );

    // 全部替换：一次模型事务一步撤销。
    let inputs = harness.all(Role::TextInput);
    assert_eq!(inputs.len(), 2);
    harness.click_at(inputs[1].center());
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.type_text("中文");
    harness.settle();
    harness.click(Role::Button, tr("editor-replace-all"));
    harness.settle();
    assert_eq!(harness.app.editor, "中文 中文\n\n中文\n");
    assert_eq!(harness.app.rich_editor.find.results.matches.len(), 0);
    click_canvas(&mut harness);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(
        harness.app.editor, "foo foo\n\nfoo\n",
        "replace all is one undo step"
    );

    // 无命中时不改动正文；空查询全部替换给出失败提示。
    let inputs = harness.all(Role::TextInput);
    if inputs.len() == 2 {
        harness.click_at(inputs[0].center());
        harness.settle();
        harness.shortcut(Shortcut::command('a'));
        harness.type_text("zzz");
        harness.settle();
        assert_eq!(harness.app.rich_editor.find.results.matches.len(), 0);
        harness.click(Role::Button, tr("editor-replace-all"));
        harness.settle();
        harness.get(Role::Status, tr("richtext-edit-unsupported"));
        assert_eq!(harness.app.editor, "foo foo\n\nfoo\n");
    }
    let _ = std::fs::remove_dir_all(&root);
}
