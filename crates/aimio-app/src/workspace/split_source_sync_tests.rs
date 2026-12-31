//! Q-242 分栏源码编辑 → 预览同步回归：防抖触发、活文档替换、源码/预览切换。
//!
//! 覆盖：左栏源码输入/删除后右栏渲染最新文本（200ms 节流 + 后台解析落地）、
//! 连续输入以最新为准、源码布局编辑后切回预览显示新文本、长文档（首屏前缀渐进解析）
//! 与编辑页解锁期间后台解析不替换活文档。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role, Setup};

use crate::app::{App, Layout};

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-split-sync-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, markdown).unwrap();
    (root, path)
}

fn open_with_page(tag: &str, page: &str, markdown: &str) -> (Harness<App>, PathBuf, PathBuf) {
    let (root, path) = write_doc(tag, markdown);
    let mut harness = Harness::with(
        Setup::new().size(1400, 800).motion(true),
        crate::boot::offscreen(page, Some(path.clone()), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = None;
    harness.ctx.set_keymap(crate::default_keymap());
    wait_until(&mut harness, "document ready", |app| {
        app.units_ready && app.rich_editor.editor.is_some()
    });
    for _ in 0..5 {
        harness.advance(Duration::from_millis(16));
    }
    (harness, root, path)
}

fn open_split(tag: &str, markdown: &str) -> (Harness<App>, PathBuf, PathBuf) {
    let (harness, root, path) = open_with_page(tag, "document", markdown);
    assert_eq!(
        harness.app.layout,
        Layout::Split,
        "document page opens in split layout"
    );
    (harness, root, path)
}

fn wait_until(harness: &mut Harness<App>, what: &str, mut cond: impl FnMut(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        harness.advance(Duration::from_millis(16));
        if cond(&harness.app) {
            break;
        }
        assert!(Instant::now() < deadline, "timeout waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.advance(Duration::from_millis(16));
}

fn wait_source_synced(harness: &mut Harness<App>, expected: &str) {
    wait_until(harness, "source/parse/live document sync", |app| {
        app.source == app.text.text()
            && app.units_ready
            && app
                .rich_editor
                .editor
                .as_ref()
                .is_some_and(|editor| editor.doc.source == app.text.text())
    });
    assert!(
        harness.app.text.text().contains(expected),
        "expected {expected:?} in editor: {:?}",
        harness.app.text.text()
    );
    harness.settle();
}

fn focus_source_editor(harness: &mut Harness<App>) {
    let pane = harness
        .app
        .editor_response
        .expect("source editor rendered")
        .rect();
    harness.click_at((pane.x + 80.0, pane.y + 40.0));
    harness.settle();
    assert!(
        harness.app.source_editor.focused,
        "clicking the source pane focuses the source editor"
    );
}

fn place_caret(harness: &mut Harness<App>, at: usize) {
    harness
        .app
        .text
        .set_selection(aimio_markdown::document::SourceSelection::caret(at));
    harness.app.source_editor.preferred_x = None;
    harness.settle();
}

/// 右栏（分栏左栏之外的坐标区）是否有包含指定文本的无障碍 Label。
fn right_has(harness: &Harness<App>, needle: &str) -> bool {
    let left_right = harness
        .app
        .editor_response
        .expect("source editor rendered")
        .rect()
        .right();
    harness.all(Role::Label).into_iter().any(|label| {
        label.rect().x >= left_right - 1.0 && label.name().is_some_and(|name| name.contains(needle))
    })
}

fn page_has(harness: &Harness<App>, needle: &str) -> bool {
    harness
        .all(Role::Label)
        .into_iter()
        .any(|label| label.name().is_some_and(|name| name.contains(needle)))
}

#[test]
fn split_source_edit_shows_in_right_preview_and_delete_clears_it() {
    let (mut harness, root, path) =
        open_split("edit-sync", "# 标题\n\n第一段正文。\n\n第二段正文。\n");
    let original = harness.app.text.text().to_owned();
    focus_source_editor(&mut harness);
    let caret = harness.app.text.text().find("第一段正文。").unwrap() + "第一段正文。".len();
    place_caret(&mut harness, caret);

    harness.type_text("NEWTEXT");
    harness.settle();
    assert!(
        harness.app.text.text().contains("第一段正文。NEWTEXT"),
        "typed text lands in source: {:?}",
        harness.app.text.text()
    );
    wait_source_synced(&mut harness, "NEWTEXT");
    assert!(
        right_has(&harness, "NEWTEXT"),
        "right preview renders the edited source text"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        original,
        "source edits never write the disk before save"
    );
    assert!(harness.app.dirty, "source edit marks the document dirty");

    // 删除刚输入的文字：右栏同样跟着消失。
    for _ in 0.."NEWTEXT".len() {
        harness.key(Key::Backspace);
    }
    harness.settle();
    assert!(
        !harness.app.text.text().contains("NEWTEXT"),
        "backspace deletes typed text: {:?}",
        harness.app.text.text()
    );
    wait_source_synced(&mut harness, "第一段正文。");
    assert!(
        !right_has(&harness, "NEWTEXT"),
        "right preview drops the deleted text"
    );
    assert!(
        right_has(&harness, "第一段正文。"),
        "right preview keeps the surrounding paragraph"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn split_source_multiple_edits_land_on_latest_text() {
    let (mut harness, root, _path) = open_split("latest", "# 标题\n\n第一段正文。\n");
    focus_source_editor(&mut harness);
    let caret = harness.app.text.text().find("第一段正文。").unwrap() + "第一段正文。".len();
    place_caret(&mut harness, caret);

    harness.type_text("AAAA");
    harness.settle();
    harness.advance(Duration::from_millis(40));
    harness.type_text("BBBB");
    harness.settle();
    assert!(
        harness.app.text.text().contains("第一段正文。AAAABBBB"),
        "both bursts landed: {:?}",
        harness.app.text.text()
    );
    wait_source_synced(&mut harness, "AAAABBBB");
    assert!(
        right_has(&harness, "AAAABBBB"),
        "right preview shows the latest combined edit"
    );
    let live = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("live document")
        .doc
        .source
        .clone();
    assert_eq!(
        live,
        harness.app.text.text(),
        "live document tracks latest source"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn source_layout_edit_then_preview_shows_new_text() {
    let (mut harness, root, _path) =
        open_with_page("source-layout", "editor", "# 标题\n\n第一段正文。\n");
    assert_eq!(harness.app.layout, Layout::Source);
    focus_source_editor(&mut harness);
    let caret = harness.app.text.text().find("第一段正文。").unwrap() + "第一段正文。".len();
    place_caret(&mut harness, caret);
    harness.type_text("SOURCETEXT");
    harness.settle();
    wait_source_synced(&mut harness, "SOURCETEXT");

    harness.shortcut(Shortcut::command('3'));
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Preview);
    assert!(harness.app.page_locked, "preview opens locked for reading");
    wait_until(&mut harness, "preview renders new text", |_| true);
    assert!(
        page_has(&harness, "SOURCETEXT"),
        "preview page shows the edited source text"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn split_long_document_source_edit_syncs_after_progressive_parse() {
    let mut markdown = String::from("# Long\n\nLONGSTART 第一段正文。\n\n");
    for index in 0..400 {
        markdown.push_str(&format!(
            "## 段 {index}\n\n段落 {index}：这是一段用于撑开文档长度的中文正文，测试后台解析与预览同步。\n\n"
        ));
    }
    assert!(
        markdown.len() > 32 * 1024,
        "fixture crosses the prefix threshold"
    );
    let (mut harness, root, _path) = open_split("long", &markdown);
    focus_source_editor(&mut harness);
    let caret = harness
        .app
        .text
        .text()
        .find("LONGSTART 第一段正文。")
        .unwrap()
        + "LONGSTART 第一段正文。".len();
    place_caret(&mut harness, caret);
    harness.type_text("LONGTEXT");
    harness.settle();
    wait_source_synced(&mut harness, "LONGTEXT");
    assert!(
        right_has(&harness, "LONGSTART 第一段正文。LONGTEXT"),
        "long document right preview shows the edit after full parse"
    );
    let _ = std::fs::remove_dir_all(&root);
}

fn paragraph_screen_point(harness: &Harness<App>, needle: &str) -> (f32, f32) {
    let rect = harness
        .find(Role::MultilineTextInput, tr("richtext-editor-label"))
        .expect("rich editor canvas")
        .rect();
    let laid = harness.app.rich_editor.laid.as_ref().expect("base layout");
    let (bi, block) = laid
        .blocks
        .iter()
        .enumerate()
        .find(|(_, block)| block.text.contains(needle))
        .expect("paragraph block");
    let offset = block.text.find(needle).unwrap_or(0);
    let line = block
        .lines
        .iter()
        .find(|line| offset >= line.range.start && offset < line.range.end)
        .or_else(|| block.lines.iter().find(|line| offset <= line.range.end))
        .or_else(|| block.lines.first())
        .expect("laid line");
    let y = laid.tops[bi] + line.top + line.line_h * 0.5;
    let x = line.left + 6.0;
    (rect.x + x, rect.y + y)
}

#[test]
fn split_source_edit_keeps_both_scroll_positions() {
    let mut markdown = String::from("# 标题\n\n");
    for index in 0..160 {
        markdown.push_str(&format!(
            "段落 {index}：这是一段用来撑开高度并验证分栏滚动同步的中文正文，编辑时两侧都不应跳回顶部。\n\n"
        ));
    }
    let (mut harness, root, _path) = open_split("scroll-sync", &markdown);
    harness.ctx.input.scroll_notches = true;
    for _ in 0..8 {
        harness.scroll_at((500.0, 400.0), 0.0, 200.0);
        harness.advance(Duration::from_millis(16));
    }
    harness.settle();
    let source_before = harness.app.source_scroll_offset;
    let right_before = harness.app.viewport.offset;
    assert!(
        source_before > 300.0,
        "theme setup: source pane is scrolled, got {source_before}"
    );
    assert!(
        right_before > 200.0,
        "theme setup: right preview followed the scroll, got {right_before}"
    );

    let pane = harness
        .app
        .editor_response
        .expect("source editor rendered")
        .rect();
    harness.click_at((pane.x + 120.0, pane.y + 60.0));
    harness.settle();
    assert!(
        harness.app.source_editor.focused,
        "clicking inside the scrolled source pane focuses it"
    );
    harness.type_text("SCROLLTEXT");
    harness.settle();
    wait_source_synced(&mut harness, "SCROLLTEXT");
    let source_after = harness.app.source_scroll_offset;
    let right_after = harness.app.viewport.offset;
    assert!(
        source_after > source_before * 0.5,
        "left source must not jump to the top after sync: before={source_before} after={source_after}"
    );
    assert!(
        right_after > right_before * 0.5,
        "right preview must not jump to the top after sync: before={right_before} after={right_after}"
    );
    assert!(
        source_after < source_before + 900.0,
        "left source must not be dragged far by the refresh: before={source_before} after={source_after}"
    );
    assert!(
        right_after < right_before + 900.0,
        "right preview must not be dragged far by the refresh: before={right_before} after={right_after}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn editing_session_keeps_live_document_when_background_parse_lands() {
    let (mut harness, root, _path) = open_with_page(
        "edit-protect",
        "preview",
        "# 标题\n\n第一段正文。\n\n第二段正文。\n",
    );
    harness.app.toggle_lock();
    harness.settle();
    assert!(harness.app.is_editing_page(), "unlocked editing page");
    let ids_before: Vec<_> = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("live document")
        .doc
        .blocks
        .iter()
        .map(|block| block.id)
        .collect();

    let (x, y) = paragraph_screen_point(&harness, "第一段正文。");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("EDITX");
    harness.settle();
    // 推进超过 200ms 防抖，让后台整篇解析落地（编辑页中不得替换活文档）。
    for _ in 0..30 {
        harness.advance(Duration::from_millis(16));
        std::thread::sleep(Duration::from_millis(2));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while !harness.app.units_ready {
        assert!(Instant::now() < deadline, "background parse timeout");
        harness.advance(Duration::from_millis(16));
        std::thread::sleep(Duration::from_millis(2));
    }
    let live = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("live document");
    let ids_after: Vec<_> = live.doc.blocks.iter().map(|block| block.id).collect();
    assert_eq!(
        ids_after, ids_before,
        "editing session keeps live block identities across background parse"
    );
    assert!(
        live.source().contains("第一段正文。EDITX"),
        "editing session keeps the edit: {:?}",
        live.source()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn split_right_preview_selection_syncs_to_left_source_editor() {
    let (mut harness, root, _path) = open_split(
        "split-selection",
        "# 标题\n\n第一段正文 复制我 结尾。\n\n第二段正文。\n",
    );
    let left = harness
        .app
        .editor_response
        .expect("source editor response")
        .rect();
    let rect = harness
        .all(Role::Label)
        .into_iter()
        .find(|e| e.name().is_some_and(|n| n.contains("第一段正文")))
        .expect("right paragraph label")
        .rect();
    assert!(
        rect.x >= left.right() - 1.0,
        "paragraph label belongs to the right preview pane: {rect:?} vs {left:?}"
    );

    let before_snap = harness.snapshot();
    let before_pixels = before_snap.pixels.clone();
    let width = before_snap.width as usize;
    let height = before_snap.height as usize;
    let scale = before_snap.width as f32 / 1400.0;

    // 右栏单击落会话唯一选区，焦点回左栏源码编辑器。
    harness.click_at((rect.x + 8.0, rect.y + rect.h * 0.5));
    harness.settle();
    let clicked = harness.app.text.selection();
    let editor_selection = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .selection;
    assert_eq!(
        clicked, editor_selection,
        "right preview click writes the single session selection"
    );
    assert!(
        clicked.is_empty() && clicked.caret > 0,
        "right preview click leaves a collapsed caret selection"
    );
    // 折叠选区只画光标标记（无选区高亮）：右栏段落区域像素出现光标竖条。
    let after_pixels = harness.snapshot().pixels.clone();
    let x0 = ((rect.x - 1.0).max(0.0) * scale) as usize;
    let x1 = (((rect.x + rect.w + 1.0) * scale).ceil() as usize).min(width);
    let y0 = ((rect.y - 1.0).max(0.0) * scale) as usize;
    let y1 = (((rect.y + rect.h + 1.0) * scale).ceil() as usize).min(height);
    let mut collapsed_caret_changed = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            if before_pixels[y * width + x] != after_pixels[y * width + x] {
                collapsed_caret_changed += 1;
            }
        }
    }
    assert!(
        collapsed_caret_changed > 0,
        "right preview paints the collapsed caret marker"
    );
    assert!(
        harness.app.source_editor.focused || harness.app.editor_was_focused,
        "focus returns to the left source editor"
    );

    // 右栏拖选写非空选区并同步左栏；左栏源码视图跟随光标（follow 被消费）。
    let y = rect.y + rect.h * 0.5;
    harness.drag_at((rect.x + 2.0, y), (rect.x + rect.w - 2.0, y));
    harness.settle();
    let dragged = harness.app.text.selection();
    assert!(
        !dragged.is_empty(),
        "right preview drag writes a non-empty selection"
    );
    let slice = &harness.app.text.text()[dragged.range()];
    assert!(
        slice.contains("第一段正文"),
        "selected source slice: {slice:?}"
    );
    let editor = harness.app.rich_editor.editor.as_ref().expect("editor");
    assert_eq!(
        editor.selection, dragged,
        "planner selection mirrors canonical selection"
    );
    assert!(
        !harness.app.source_editor.follow,
        "left source reveal consumed follow flag"
    );

    let picked_pixels = harness.snapshot().pixels.clone();
    // 左栏移动光标：写同一会话选区（右栏每帧读取同一值绘制高亮）。
    harness.click_at((left.x + 40.0, left.y + 40.0));
    harness.settle();
    let left_selection = harness.app.text.selection();
    assert_ne!(
        left_selection, dragged,
        "left source click moves the shared selection"
    );
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("editor")
            .selection,
        left_selection
    );
    // 右栏同一段落区域像素随共享选区改变（高亮跟随左栏选区，无本地选区残留）。
    let moved = harness.snapshot();
    let scale = moved.width as f32 / 1400.0;
    let width = moved.width as usize;
    let x0 = ((rect.x - 1.0).max(0.0) * scale) as usize;
    let x1 = (((rect.x + rect.w + 1.0) * scale).ceil() as usize).min(width);
    let y0 = ((rect.y - 1.0).max(0.0) * scale) as usize;
    let y1 = (((rect.y + rect.h + 1.0) * scale).ceil() as usize).min(moved.height as usize);
    let mut changed = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            if picked_pixels[y * width + x] != moved.pixels[y * width + x] {
                changed += 1;
            }
        }
    }
    assert!(
        changed > 0,
        "right preview highlight follows the shared selection"
    );
    let _ = std::fs::remove_dir_all(&root);
}
