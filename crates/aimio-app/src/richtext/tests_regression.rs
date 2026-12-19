//! 审计 25 回归行为测试（Harness）：隐藏编辑页快捷键、剪贴板对象/段落、嵌套源码/代码/表格、
//! 选区翻译门控、图片按视口加载与长题注折行。

use std::collections::HashSet;

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::display::{DisplayKind, SourceKind};
use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::{App, MainView};

fn click_block(harness: &mut Harness<App>, needle: &str) -> (f32, f32) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    (x, y)
}

#[test]
fn hidden_edit_page_view_switches_ignore_global_format_and_link_shortcuts() {
    let source = "Hello world\n";
    let (mut harness, root) = open_document("reg-hidden", source);
    unlock(&mut harness);
    click_block(&mut harness, "Hello");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    assert_eq!(harness.app.editor, source);

    // 主页：解锁态残留但页面不可见，格式/链接快捷键不得改隐藏文档或开链接面板。
    harness.app.enter_home();
    harness.settle();
    assert!(!harness.app.is_editing_page());
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    assert_eq!(harness.app.editor, source);
    assert!(!harness.app.dirty);

    // 设置页。
    harness.app.enter_library_content();
    harness.settle();
    harness.app.toggle_settings();
    harness.settle();
    assert!(!harness.app.is_editing_page());
    harness.shortcut(Shortcut::command('b'));
    harness.shortcut(Shortcut::command('i'));
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert_eq!(harness.app.editor, source);
    assert!(!harness.app.dirty);
    assert!(
        harness.app.rich_editor.link_edit.is_none(),
        "link shortcut must not open panel while editing page is hidden"
    );

    // 宫格。
    harness.app.close_settings();
    harness.settle();
    harness.app.main_view = MainView::Gallery;
    harness.settle();
    assert!(!harness.app.is_editing_page());
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    assert_eq!(harness.app.editor, source);
    assert!(!harness.app.dirty);

    // 回到文档表面：快捷键恢复生效。
    harness.app.main_view = MainView::Document;
    harness.settle();
    assert!(harness.app.is_editing_page());
    click_block(&mut harness, "Hello");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    assert_eq!(harness.app.editor, "**Hello world**\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn copy_selection_serializes_inline_objects_and_blank_lines_between_blocks() {
    let markdown = "Use $x^2$ and ![alt](pic.png) with <kbd>Ctrl</kbd>.\n\nSecond para.\n";
    let (mut harness, root) = open_document("reg-copy", markdown);
    unlock(&mut harness);
    click_block(&mut harness, "Use");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    let copied = harness
        .shortcut(Shortcut::command('c'))
        .clipboard
        .expect("clipboard");
    assert!(!copied.contains('\u{FFFC}'), "{copied:?}");
    assert!(copied.contains("$x^2$"), "{copied:?}");
    assert!(copied.contains("![alt](pic.png)"), "{copied:?}");
    assert!(copied.contains("<kbd>Ctrl</kbd>"), "{copied:?}");
    assert!(
        copied.contains("\n\nSecond para."),
        "blocks separated by a blank line: {copied:?}"
    );
    let _ = std::fs::remove_dir_all(&root);

    // 两段文本复制→全选替换粘贴：恢复成两个独立段落（不被压成一个硬换行段）。
    let (mut harness, root) = open_document("reg-copy-paste", "First\n\nSecond\n");
    unlock(&mut harness);
    click_block(&mut harness, "First");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    let copied = harness
        .shortcut(Shortcut::command('c'))
        .clipboard
        .expect("clipboard");
    assert_eq!(copied, "First\n\nSecond");
    harness.ctx.input.text.push_str(&copied);
    harness.shortcut(Shortcut::command('v'));
    harness.settle();
    assert_eq!(harness.app.editor, "First\n\nSecond\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn nested_source_boxes_edit_in_quote_and_callout() {
    let source = "> $$\n> x^2\n> $$\n\n> [!NOTE] 标题\n> ![pic](a.png)\n";
    let (mut harness, root) = open_document("reg-nested-source", source);
    unlock(&mut harness);
    let math = harness
        .app
        .rich_editor
        .blocks
        .iter()
        .find(|block| block.text.contains("x^2"))
        .expect("nested math source block");
    assert!(matches!(math.kind, DisplayKind::Source(SourceKind::Math)));
    assert_ne!(math.own_id, math.id, "nested source has its own block id");

    click_block(&mut harness, "x^2");
    harness.key(Key::End);
    harness.settle();
    harness.type_text("\n+ 1");
    harness.settle();
    assert!(
        harness.app.editor.starts_with("> $$\n> x^2\n> + 1\n> $$\n"),
        "editor={:?}",
        harness.app.editor
    );

    // callout 内嵌套图片源码框：输入走子块自身 id，选区保持顶层+嵌套路径。
    click_block(&mut harness, "![pic]");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Backspace);
    harness.settle();
    harness.type_text("b)");
    harness.settle();
    assert!(
        harness.app.editor.contains("> ![pic](a.pngb)"),
        "editor={:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn nested_code_language_and_quote_tables_edit_and_layout_independently() {
    let markdown = "> ```rust\n> fn a() {}\n> ```\n\n> | H1 | H2 |\n> | --- | --- |\n> | one | two |\n>\n> tail\n>\n> | H3 | H4 | H5 |\n> | --- | --- | --- |\n> | three | four | five |\n";
    let (mut harness, root) = open_document("reg-nested-tables", markdown);
    unlock(&mut harness);

    // 嵌套代码块语言面板。
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "fn a");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-code-language-action"));
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("python");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .starts_with("> ```python\n> fn a() {}\n> ```\n"),
        "editor={:?}",
        harness.app.editor
    );

    // 同引用两张表：各自布局盒/列宽/单元格身份独立。
    {
        let state = &harness.app.rich_editor;
        let mut cols: Vec<usize> = state.tables.values().map(|table| table.cols).collect();
        cols.sort_unstable();
        assert_eq!(cols, vec![2, 3], "both nested tables laid out");
        let own_ids: HashSet<u64> = state
            .blocks
            .iter()
            .filter(|block| block.table.is_some())
            .map(|block| block.own_id)
            .collect();
        assert_eq!(own_ids.len(), 2, "two distinct nested table ids");
    }

    // 第一张表单元格输入。
    click_block(&mut harness, "two");
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness.app.editor.contains("> | one | two! |"),
        "editor={:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.contains("> | three | four | five |"));

    // 右键菜单对齐只改嵌套的第一张表。
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "one");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-table-align-center"));
    harness.settle();
    assert!(
        harness.app.editor.contains("> | :---: | --- |"),
        "editor={:?}",
        harness.app.editor
    );
    assert!(
        harness.app.editor.contains("> | --- | --- | --- |"),
        "second table delimiters untouched"
    );

    // 第二张表末行 Enter 只在该表插入新行。
    click_block(&mut harness, "five");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("> | three | four | five |\n> |  |  |  |"),
        "editor={:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn selection_translation_result_does_not_bypass_unlocked_rich_session() {
    let source = "# T\n\nHello world\n";
    let (mut harness, root) = open_document("reg-selgate", source);
    unlock(&mut harness);
    click_block(&mut harness, "Hello");
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    let edited = harness.app.editor.clone();
    assert!(edited.contains("Hello world!"), "{edited:?}");
    let steps_before = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich session")
        .history
        .undo_steps();
    assert!(steps_before > 0);

    let (tx, rx) = std::sync::mpsc::channel();
    harness.app.selection_rx = Some(rx);
    tx.send((edited.len(), edited.clone(), Ok("译文".to_owned())))
        .expect("send");
    harness.frame();

    assert_eq!(
        harness.app.editor, edited,
        "in-flight selection translation must not mutate unlocked editing page"
    );
    let session = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich session remains");
    assert_eq!(session.export(), edited);
    assert_eq!(
        session.history.undo_steps(),
        steps_before,
        "session/history must not be reset by a late selection translation"
    );

    // 解锁态下临时切到设置页也必须丢弃在途选区译文（编辑模式仍然激活）。
    harness.app.toggle_settings();
    harness.settle();
    assert!(!harness.app.is_editing_page());
    let (tx, rx) = std::sync::mpsc::channel();
    harness.app.selection_rx = Some(rx);
    tx.send((edited.len(), edited.clone(), Ok("译文".to_owned())))
        .expect("send");
    harness.frame();
    assert_eq!(harness.app.editor, edited);
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("rich session remains")
            .history
            .undo_steps(),
        steps_before
    );
    harness.app.close_settings();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn offscreen_image_blocks_are_not_loaded_and_near_viewport_are() {
    let mut markdown = String::new();
    for index in 0..140 {
        markdown.push_str(&format!(
            "![remote {index:03}](https://e.test/{index}.png)\n\n"
        ));
    }
    let (mut harness, root) = open_document("reg-images-view", &markdown);
    unlock(&mut harness);
    harness.settle();
    for _ in 0..3 {
        harness.frame();
    }
    let state = &harness.app.rich_editor;
    let images: Vec<usize> = state
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| block.image.is_some())
        .map(|(index, _)| index)
        .collect();
    assert_eq!(images.len(), 140);
    let first_key = state.blocks[images[0]].key;
    let last_key = state.blocks[*images.last().expect("last image")].key;
    assert!(state.images.contains_key(&first_key), "near image prepared");
    assert!(
        state.images.len() < 60,
        "only viewport-neighborhood images prepared: {}",
        state.images.len()
    );
    assert!(
        !state.images.contains_key(&last_key),
        "far offscreen image must not be prepared"
    );
    let loaded = state.images.len();
    harness.frame();
    assert_eq!(harness.app.rich_editor.images.len(), loaded);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn long_image_caption_wraps_within_column_and_grows_block_height() {
    let long = "This is a deliberately long image caption that should wrap across several lines inside the reading column without overflowing or overlapping the next block of the document. ".repeat(3);
    let markdown = format!("![{long}](https://e.test/long.png)\n\nTail\n");
    let (mut harness, root) = open_document("reg-caption", &markdown);
    unlock(&mut harness);
    harness.settle();
    let state = &harness.app.rich_editor;
    let index = state
        .blocks
        .iter()
        .position(|block| block.image.is_some())
        .expect("image block");
    let block = &state.blocks[index];
    let layout = &state.cache.get(&block.key).expect("layout").layout;
    let img = layout.image.as_ref().expect("image layout");
    let caption = img.caption.as_ref().expect("caption");
    assert!(
        caption.lines.len() > 2,
        "long alt wraps: lines={}",
        caption.lines.len()
    );
    let typo = harness.app.typography();
    let z = typo.body.size / 16.0;
    let expected_min = layout.card_h
        + 8.0 * z
        + img.h
        + 8.0 * z
        + caption.lines.len() as f32 * typo.body.line_height;
    assert!(
        layout.height >= expected_min - 0.01,
        "height {} >= {} (all caption lines reserved)",
        layout.height,
        expected_min
    );
    let next_index = state
        .blocks
        .iter()
        .enumerate()
        .skip(index + 1)
        .find(|(_, block)| block.editable)
        .map(|(index, _)| index)
        .expect("next editable block");
    assert!(
        state.ys[next_index] >= state.ys[index] + layout.height - 0.01,
        "next block stays below wrapped caption"
    );
    let _ = std::fs::remove_dir_all(&root);
}
