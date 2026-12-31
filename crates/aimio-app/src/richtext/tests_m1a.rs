//! Phase-13 M1a Harness 回归：编辑页查找/替换（门控隔离、命中范围、高亮、跳转、替换撤销）
//! 与显示 Markdown 标记开关在编辑页的接线。

use aimio_i18n::tr;
use aimio_markdown::document::{BlockKind, DocPos, PlacePath};
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::{editor_rect, open_document, paragraph_screen_point, unlock};
use crate::app::{App, Layout};
use crate::preview::document_theme::FIND_HIGHLIGHT_CURRENT;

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

fn click_canvas(harness: &mut Harness<App>) {
    let rect = editor_rect(harness);
    harness.click_at((rect.x + 40.0, rect.y + 30.0));
    harness.settle();
}

#[test]
fn find_shortcuts_gate_between_editing_page_and_source_editor() {
    let (mut harness, root) = open_document("m1a-find-gate", "alpha beta\n");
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
    assert_eq!(harness.all(Role::TextInput).len(), 2);
    // Esc 关闭查找条并回焦编辑区：继续键入直接写正文。
    harness.key(Key::Escape);
    harness.settle();
    assert!(!harness.app.rich_editor.find.open);
    assert!(!harness.app.rich_editor.find.replace_open);
    harness.type_text("X");
    harness.settle();
    assert!(
        harness.app.text.text().contains('X'),
        "editor regains focus after closing find: {:?}",
        harness.app.text.text()
    );
    // 源码布局快捷键只作用于源码查找状态，不污染编辑页查找。
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Source);
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(harness.app.find.open);
    assert!(!harness.app.rich_editor.find.open);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn show_markup_click_inside_bold_does_not_select_after_marker_shift() {
    let (mut harness, root) = open_document("m1a-markup-shift", "Alpha **bold** omega\n");
    unlock(&mut harness);
    harness.app.config.show_markup = true;
    harness.settle();
    let rect = editor_rect(&harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid").clone();
    let id = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .doc
        .blocks[0]
        .id;
    let fonts = cpui::FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts");
    let engine = crate::md_base::CpuiText(&fonts);
    let pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 7,
    };
    let caret = aimio_markdown::query::caret_rect(&laid, &engine, &pos).expect("caret rect");
    let point = (
        rect.x + caret.x + 1.0,
        rect.y + caret.y + caret.height * 0.5,
    );
    harness.press_at(point);
    // 下一帧仍按住且指针未移动：光标处标记显现使文本重排，不应被误判为拖选。
    harness.move_to(point);
    let selection = &harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .doc_selection();
    assert!(
        selection.is_empty(),
        "single click keeps a caret without selecting shifted text: {selection:?}"
    );
    harness.release_at(point);
    harness.settle();
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("editor")
            .doc_selection()
            .is_empty()
    );
    harness.type_text("!");
    harness.settle();
    assert!(harness.app.text.text().contains('!'));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn find_matches_visible_leaves_skips_objects_sources_and_truncates() {
    let markdown = "# target heading\n\nalpha **target** $target$ beta target\n\n```rust\nlet target = 1;\n```\n\n| h1 | target |\n| --- | --- |\n| target | x |\n\n$$\ntarget\n$$\n";
    let (mut harness, root) = open_document("m1a-find-scope", markdown);
    unlock(&mut harness);
    type_query(&mut harness, "target");
    let state = &harness.app.rich_editor;
    let matches = &state.find.results.matches;
    assert!(!state.find.results.truncated);
    assert_eq!(matches.len(), 6, "matches={matches:?}");
    let doc = &state.editor.as_ref().unwrap().doc;
    let math_id = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::MathBlock { .. }))
        .unwrap()
        .id;
    let code_id = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        .unwrap()
        .id;
    let table_id = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Table { .. }))
        .unwrap()
        .id;
    assert!(matches.iter().all(|matched| matched.block != math_id));
    assert!(matches.iter().any(|matched| matched.block == code_id));
    assert!(
        matches
            .iter()
            .filter(|matched| matched.block == table_id)
            .count()
            == 2,
        "table header + cell participate"
    );
    let _ = std::fs::remove_dir_all(&root);

    // 命中上限 10,000：truncated 标记 + 计数旁 `+` 提示。
    let long = "a ".repeat(10_005);
    let (mut harness, root) = open_document("m1a-find-limit", &long);
    unlock(&mut harness);
    type_query(&mut harness, "a");
    let find = &harness.app.rich_editor.find;
    assert_eq!(find.results.matches.len(), 10_000);
    assert!(find.results.truncated);
    harness.get(Role::Label, "+");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn find_highlight_jump_scroll_and_replace_current_all_undo() {
    let (mut harness, root) = open_document("m1a-find-color", "needle alpha\n\nneedle beta\n");
    unlock(&mut harness);
    type_query(&mut harness, "needle");
    assert_eq!(harness.app.rich_editor.find.results.matches.len(), 2);

    let fonts = cpui::FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts");
    let engine = crate::md_base::CpuiText(&fonts);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid").clone();
    let view_h = harness.app.rich_editor.view_h.max(1.0);
    let rects = crate::richtext::find::highlight_rects(
        &laid,
        &engine,
        &harness.app.rich_editor.find,
        (0.0, view_h),
    );
    assert_eq!(rects.len(), 2, "both visible matches get highlight rects");
    assert_eq!(rects[0].1, FIND_HIGHLIGHT_CURRENT, "current match is solid");
    assert!(rects[1].1.a < 0.5, "other matches are faded");
    let first_block_bottom = laid.blocks[0].height + laid.tops[0];
    let clipped = crate::richtext::find::highlight_rects(
        &laid,
        &engine,
        &harness.app.rich_editor.find,
        (0.0, first_block_bottom),
    );
    assert_eq!(
        clipped.len(),
        1,
        "matches in off-viewport blocks are skipped before measuring"
    );
    let before_selection = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .clone();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.rich_editor.find.current, 1);
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection(),
        before_selection,
        "find jump does not move the model selection"
    );
    let _ = std::fs::remove_dir_all(&root);

    // 长文档：跳到屏外命中时滚动到可见（不靠选区跟随）。
    let mut long = String::from("needle top\n\n");
    for index in 0..80 {
        long.push_str(&format!("paragraph {index} filler text\n\n"));
    }
    long.push_str("needle bottom\n");
    let (mut harness, root) = open_document("m1a-find-scroll", &long);
    unlock(&mut harness);
    type_query(&mut harness, "needle");
    assert_eq!(harness.app.rich_editor.find.results.matches.len(), 2);
    assert_eq!(harness.app.rich_editor.find.current, 0);
    harness.key(Key::Enter);
    harness.settle();
    harness.settle();
    let state = &harness.app.rich_editor;
    let view_offset = harness.app.viewport.offset;
    assert_eq!(state.find.current, 1);
    assert!(view_offset > 0.0, "jump scrolls to off-screen match");
    let matched = state.find.results.matches[1].clone();
    let page_top = harness.app.reading_style(false).typo.page.top;
    let pos = DocPos {
        block: matched.block,
        path: matched.path.clone(),
        offset: matched.range.start,
    };
    let laid = state.laid.as_ref().expect("laid after jump");
    let rect = aimio_markdown::query::caret_rect(laid, &engine, &pos).expect("match rect");
    let cy = page_top + rect.y;
    assert!(
        cy >= view_offset - 1.0 && cy <= view_offset + state.view_h + 1.0,
        "match block inside viewport: y={cy} offset={} view_h={}",
        view_offset,
        state.view_h
    );
    let _ = std::fs::remove_dir_all(&root);

    // 替换当前（独立撤销步）、全部替换（一步撤销）、中文替换。
    let (mut harness, root) = open_document("m1a-replace", "foo foo\n\nfoo\n");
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
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.text.text(), "中文 foo\n\nfoo\n");
    let find = &harness.app.rich_editor.find;
    assert_eq!(find.results.matches.len(), 2);
    assert_eq!(find.replacement, "中文");
    assert_eq!(find.current, 0, "current advances after replacement");
    click_canvas(&mut harness);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "foo foo\n\nfoo\n",
        "replace current undo"
    );

    // 外点画布会按 Q-201-B 关闭查找条并回焦编辑器；继续替换前重开替换行。
    assert!(
        !harness.app.rich_editor.find.open,
        "clicking the body dismisses the floating find bar"
    );
    harness.shortcut(Shortcut::command('h'));
    harness.settle();
    let inputs = harness.all(Role::TextInput);
    assert_eq!(inputs.len(), 2);
    harness.click_at(inputs[1].center());
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.type_text("中文");
    harness.settle();
    harness.click(Role::Button, tr("editor-replace-all"));
    harness.settle();
    assert_eq!(harness.app.text.text(), "中文 中文\n\n中文\n");
    assert_eq!(harness.app.rich_editor.find.results.matches.len(), 0);
    click_canvas(&mut harness);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "foo foo\n\nfoo\n",
        "replace all undo"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn show_markup_config_controls_editing_layout_markers() {
    let (mut harness, root) = open_document("m1a-markup", "# Title\n\nAlpha **bold** omega.\n");
    unlock(&mut harness);
    let block_text = |harness: &Harness<App>, needle: &str| -> String {
        harness
            .app
            .rich_editor
            .laid
            .as_ref()
            .expect("laid")
            .blocks
            .iter()
            .find(|block| block.text.contains(needle))
            .map(|block| block.text.clone())
            .expect("block")
    };
    assert_eq!(block_text(&harness, "Title"), "Title");
    assert_eq!(block_text(&harness, "Alpha"), "Alpha bold omega.");

    harness.app.config.show_markup = true;
    harness.settle();
    // 智能识别：默认按渲染外观，只有聚焦编辑且光标落处显示标记。刚解锁未聚焦时
    // 不因默认选区停在标题首就提前显示 `#`。
    assert_eq!(block_text(&harness, "Title"), "Title");
    assert_eq!(block_text(&harness, "Alpha"), "Alpha bold omega.");

    // 光标进入正文普通文本（段首）：标题前缀隐藏，粗体未接触也不显示标记。
    let (x, y) = paragraph_screen_point(&harness, "Alpha");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Home);
    for _ in 0..7 {
        harness.key(Key::Right);
    }
    harness.settle();
    assert_eq!(block_text(&harness, "Title"), "Title");
    assert_eq!(block_text(&harness, "Alpha"), "Alpha **bold** omega.");
    // 打开标记后仍可正常在正文中键入。
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(harness.app.text.text().contains("Alpha **bold** omega.!"));

    harness.app.config.show_markup = false;
    harness.settle();
    assert_eq!(block_text(&harness, "Alpha"), "Alpha bold omega.!");
    let _ = std::fs::remove_dir_all(&root);
}
