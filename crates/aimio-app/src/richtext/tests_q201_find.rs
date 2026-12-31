//! Q-201-B Harness：查找条是贴编辑区右上角的浮层（富编辑 + 源码）——不占正文流、
//! 不挤压画布、查找跳转滚动正文时浮层不动、计数随查询变化、展开替换仍贴右上（同一行）、
//! 外点与 Esc 只关闭并回焦，不透传选区/正文/滚动。

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::{editor_rect, open_document, paragraph_screen_point, unlock};
use crate::app::{App, Layout};

const WINDOW_W: f32 = 1300.0;
const WINDOW_H: f32 = 820.0;

fn close_button(harness: &Harness<App>) -> cpui::Rect {
    harness.get(Role::Button, tr("editor-search-close")).rect()
}

fn input_rects(harness: &Harness<App>) -> Vec<cpui::Rect> {
    harness
        .all(Role::TextInput)
        .iter()
        .map(|input| input.rect())
        .collect()
}

/// 浮层贴 `pane` 右上角：控件都在 `pane` 内且不出窗口；查询框贴 `pane` 顶，关闭按钮贴 `pane` 右缘。
fn assert_top_right_overlay(harness: &Harness<App>, pane: cpui::Rect, inputs: usize) {
    let rects = input_rects(harness);
    assert_eq!(rects.len(), inputs, "overlay input count");
    let close = close_button(harness);
    for r in rects.iter().chain(std::iter::once(&close)) {
        assert!(
            r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= WINDOW_W + 0.5 && r.y + r.h <= WINDOW_H + 0.5,
            "overlay control inside window: {r:?}"
        );
        assert!(
            r.x >= pane.x - 0.5
                && r.y >= pane.y - 0.5
                && r.x + r.w <= pane.x + pane.w + 0.5
                && r.y + r.h <= pane.y + pane.h + 0.5,
            "overlay control inside editor pane {pane:?}: {r:?}"
        );
    }
    let right_gap = pane.x + pane.w - (close.x + close.w);
    assert!(
        (-0.5..=40.0).contains(&right_gap),
        "close button hugs the pane right edge: gap={right_gap} pane={pane:?} close={close:?}"
    );
    let top_gap = rects[0].y - pane.y;
    assert!(
        (-0.5..=32.0).contains(&top_gap),
        "query input sits at pane top: gap={top_gap} input={:?} pane={pane:?}",
        rects[0]
    );
    assert!(
        close.x > pane.x + pane.w * 0.5,
        "overlay is in the top-right, not bottom/left: close={close:?} pane={pane:?}"
    );
}

#[test]
fn rich_find_bar_floats_top_right_and_stays_pinned_while_body_scrolls() {
    let markdown = format!(
        "Alpha beta one.\n\n{}\n\nOmega beta needle-end.\n",
        (0..60)
            .map(|i| format!("Paragraph {i} fills the page with words.\n"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let (mut harness, root) = open_document("q201b-rich-pin", &markdown);
    unlock(&mut harness);
    let (cx, cy) = paragraph_screen_point(&harness, "Alpha");
    harness.click_at((cx, cy));
    harness.settle();
    let selection_before = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .clone();
    let canvas = editor_rect(&harness);
    let offset_before = harness.app.viewport.offset();

    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(
        harness.app.rich_editor.find.open,
        "Ctrl+F opens the rich find bar"
    );
    let pane = harness
        .app
        .rich_editor
        .view_rect
        .expect("rich editor viewport rect");
    assert_top_right_overlay(&harness, pane, 1);
    assert_eq!(
        editor_rect(&harness),
        canvas,
        "opening the find bar must not move or shrink the editor canvas"
    );
    assert_eq!(
        harness.app.viewport.offset(),
        offset_before,
        "opening the find bar must not change the scroll offset"
    );
    let field_before = input_rects(&harness)[0];
    let close_before = close_button(&harness);

    // 查询命中只出现在文末：查找跳转滚动正文，浮层（及查询框）坐标保持不变。
    let query = "needle-end";
    harness.type_text(query);
    harness.settle();
    assert_eq!(
        harness.app.rich_editor.find.results.matches.len(),
        1,
        "one match at the end of the long document: {}",
        harness.app.rich_editor.find.results.matches.len()
    );
    assert_eq!(harness.app.rich_editor.find.current, 0);
    harness.get(Role::Label, "1/1");
    assert!(
        harness.app.viewport.offset() > offset_before + 1.0,
        "find jump scrolls the body under the overlay: before={offset_before} after={}",
        harness.app.viewport.offset()
    );
    assert_eq!(
        harness.app.rich_editor.find.query,
        query.to_string(),
        "typing goes into the focused query field, not the document"
    );
    assert_eq!(
        input_rects(&harness),
        vec![field_before],
        "query field stays pinned while the body scrolls"
    );
    assert_eq!(
        close_button(&harness),
        close_before,
        "close button stays pinned while the body scrolls"
    );
    assert_eq!(
        harness.app.rich_editor.view_rect,
        Some(pane),
        "the editor viewport rect is unaffected by the body scroll"
    );
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection(),
        selection_before,
        "find jump must not change the editor selection"
    );

    // 外点（正文内、浮层外）：只关闭并回焦，不透传到正文选区，也不改滚动。
    let scrolled = harness.app.viewport.offset();
    let outside = (pane.x + 80.0, pane.y + pane.h - 120.0);
    harness.click_at(outside);
    harness.settle();
    assert!(
        !harness.app.rich_editor.find.open,
        "outside press dismisses the find bar"
    );
    assert!(
        harness.app.rich_editor.focused,
        "dismissing returns focus to the rich editor"
    );
    assert_eq!(
        harness.app.text.text(),
        markdown,
        "outside press must not edit the document"
    );
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection(),
        selection_before,
        "outside press must not reach the editor caret"
    );
    assert!(
        input_rects(&harness).is_empty(),
        "overlay inputs are gone after dismissal"
    );
    assert_eq!(
        harness.app.viewport.offset(),
        scrolled,
        "dismissing the find bar must not scroll the document"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rich_find_replace_row_stays_in_overlay_and_escape_restores_editing() {
    let markdown = "Alpha beta one.\n\nBeta two here.\n\nGamma three.\n";
    let (mut harness, root) = open_document("q201b-rich-replace", markdown);
    unlock(&mut harness);
    let (cx, cy) = paragraph_screen_point(&harness, "Alpha");
    harness.click_at((cx, cy));
    harness.settle();
    let selection_before = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .clone();
    let canvas = editor_rect(&harness);
    let offset_before = harness.app.viewport.offset();

    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    let query_before = input_rects(&harness)[0];
    let close_before = close_button(&harness);
    let pane = harness
        .app
        .rich_editor
        .view_rect
        .expect("rich editor viewport rect");
    assert_top_right_overlay(&harness, pane, 1);
    harness.shortcut(Shortcut::command('h'));
    harness.settle();
    assert!(
        harness.app.rich_editor.find.replace_open,
        "Ctrl+H expands the replace row in the overlay"
    );
    assert_top_right_overlay(&harness, pane, 2);
    assert_eq!(
        editor_rect(&harness),
        canvas,
        "the replace row must not occupy the document flow"
    );
    let fields = input_rects(&harness);
    // 面板右缘钉在编辑区右上角；展开变宽向左伸，查询框随面板左缘左移但仍在同一行。
    let close_after = close_button(&harness);
    assert!(
        (close_after.x + close_after.w - close_before.x - close_before.w).abs() < 0.5
            && (close_after.y - close_before.y).abs() < 0.5,
        "expanding replace keeps the overlay pinned top-right: {close_before:?} -> {close_after:?}"
    );
    assert!(
        (fields[0].y - query_before.y).abs() < 0.5,
        "query field stays on the same row: {query_before:?} -> {fields:?}"
    );
    assert!(
        fields[1].x > fields[0].x,
        "replace field follows the query field: {fields:?}"
    );
    assert!(
        (fields[1].y - fields[0].y).abs() < 1.0,
        "query and replace share one row: {fields:?}"
    );
    assert_eq!(harness.all(Role::TextInput).len(), 2);

    // 无结果：计数显示 0。
    harness.type_text("zzz");
    harness.settle();
    assert!(harness.app.rich_editor.find.results.matches.is_empty());
    harness.get(Role::Label, "0");

    // Esc 只关闭并回焦，不改选区/正文/滚动；继续键入直接写正文。
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        !harness.app.rich_editor.find.open,
        "Escape dismisses the find bar"
    );
    assert!(
        !harness.app.rich_editor.find.replace_open,
        "replace row closes with the bar"
    );
    assert!(
        harness.app.rich_editor.focused,
        "Escape returns focus to the rich editor"
    );
    assert_eq!(
        harness.app.text.text(),
        markdown,
        "Escape must not edit the document"
    );
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection(),
        selection_before,
        "Escape must not reach the editor caret"
    );
    assert_eq!(
        harness.app.viewport.offset(),
        offset_before,
        "closing the find bar must not scroll the document"
    );
    harness.type_text("Z");
    harness.settle();
    assert!(
        harness.app.text.text().contains('Z'),
        "the rich editor regains focus after closing: {:?}",
        harness.app.text.text()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn source_find_bar_floats_top_right_and_close_keeps_source_scroll() {
    let markdown = format!(
        "# Title\n\nBody line.\n\n{}\n\nTail line.\n",
        (0..80)
            .map(|i| format!("Source line {i} with body words.\n"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let (mut harness, root) = open_document("q201b-source-pin", &markdown);
    unlock(&mut harness);
    harness.shortcut(Shortcut::command('1'));
    harness.settle();
    assert_eq!(harness.app.layout, Layout::Source);
    let pane = harness
        .app
        .editor_response
        .as_ref()
        .expect("source editor scroll response")
        .rect();

    // 先把源码滚到中间：后面验证浮层打开与关闭回焦都不拉动源码。
    harness.scroll_at((pane.x + 200.0, pane.y + 300.0), 0.0, 600.0);
    harness.settle();
    let scrolled = harness.app.source_scroll_offset;
    assert!(
        scrolled > 1.0,
        "the long source scrolls: source_scroll_offset={scrolled}"
    );

    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(harness.app.find.open, "Ctrl+F opens the source find bar");
    assert!(
        !harness.app.rich_editor.find.open,
        "source find state does not pollute the rich find bar"
    );
    assert_eq!(harness.all(Role::TextInput).len(), 1);
    assert_top_right_overlay(&harness, pane, 1);
    assert_eq!(
        harness.app.source_scroll_offset, scrolled,
        "opening the source find bar must not change the source scroll offset"
    );
    let close_before = close_button(&harness);
    let field_before = input_rects(&harness)[0];
    assert_eq!(
        harness
            .app
            .editor_response
            .as_ref()
            .expect("source editor scroll response")
            .rect(),
        pane,
        "opening the source find bar must not move the source viewport"
    );

    harness.type_text("Source line 70");
    harness.settle();
    assert!(
        harness.app.text.text().contains("Source line 70"),
        "typing goes into the focused query field, not the source text"
    );
    assert_eq!(
        close_button(&harness),
        close_before,
        "source find bar stays pinned while the query changes"
    );
    assert_eq!(input_rects(&harness), vec![field_before]);

    // Esc：关闭并回焦源码；不得把源码滚回文首，也不得改正文。
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        !harness.app.find.open,
        "Escape dismisses the source find bar"
    );
    assert!(
        harness.app.source_editor.focused,
        "Escape returns focus to the source editor"
    );
    assert_eq!(
        harness.focused().map(|e| e.node.role()),
        Some(Role::MultilineTextInput),
        "Escape returns focus to the source editor in cpui"
    );
    assert_eq!(
        harness.app.text.text(),
        markdown,
        "Escape must not edit the source text"
    );
    assert!(
        harness.app.source_scroll_offset > 1.0,
        "closing the source find bar must not pull the source back to the top: offset={}",
        harness.app.source_scroll_offset
    );
    assert!(
        (harness.app.source_scroll_offset - scrolled).abs() <= 1.0,
        "closing keeps the scroll offset: before={scrolled} after={}",
        harness.app.source_scroll_offset
    );
    harness.type_text("Q");
    harness.settle();
    assert!(
        harness.app.text.text().contains('Q'),
        "the source editor regains focus after closing: {:?}",
        harness.app.text.text()
    );

    // 外点（源码区内、浮层外）：只关闭并回焦，不改滚动与正文。
    let kept = harness.app.source_scroll_offset;
    let text_before = harness.app.text.text().to_owned();
    harness.shortcut(Shortcut::command('f'));
    harness.settle();
    assert!(harness.app.find.open);
    let outside = (pane.x + 80.0, pane.y + pane.h - 120.0);
    harness.click_at(outside);
    harness.settle();
    assert!(
        !harness.app.find.open,
        "outside press dismisses the source find bar"
    );
    assert!(
        harness.app.source_editor.focused,
        "outside press returns focus to the source editor"
    );
    assert_eq!(
        harness.app.text.text(),
        text_before,
        "outside press must not edit the source text"
    );
    assert!(
        (harness.app.source_scroll_offset - kept).abs() <= 1.0,
        "outside press must not scroll the source: before={kept} after={}",
        harness.app.source_scroll_offset
    );
    let _ = std::fs::remove_dir_all(&root);
}
