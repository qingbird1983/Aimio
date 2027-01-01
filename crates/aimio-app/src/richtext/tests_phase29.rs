//! Phase-29 统一块级源码展开层：编辑页双击非可编辑渲染块展开源码卡，并由 expand 清单门控。

use std::time::Duration;

use aimio_i18n::tr;
use aimio_markdown::query::SourceExpandKind;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use crate::app::App;

use super::{editor_rect, open_document, open_document_with, unlock};

fn html_block_point(harness: &Harness<App>) -> (f32, f32) {
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let origin = editor_rect(harness);
    let top = laid.tops[0];
    let height = laid.blocks[0].height;
    (origin.x + 24.0, origin.y + top + (height * 0.5).min(16.0))
}

fn double_click(harness: &mut Harness<App>, point: (f32, f32)) {
    harness.click_at(point);
    harness.click_at(point);
    harness.settle();
}

fn card_line_point(harness: &Harness<App>, block_index: usize, needle: &str) -> (f32, f32) {
    let origin = editor_rect(harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let top = laid.tops[block_index];
    let block = &laid.blocks[block_index];
    let line = block
        .lines
        .iter()
        .find(|line| line.source_card && block.text[line.range.clone()].contains(needle))
        .expect("source card line");
    (
        origin.x + line.left + 4.0,
        origin.y + top + line.top + line.line_h * 0.5,
    )
}

#[test]
fn mermaid_unified_source_card_edits_text_doc_and_undoes() {
    let markdown = "```mermaid\ngraph TD\nA-->B\n```\n\nTail\n";
    let (mut harness, root) = open_document("phase29-mermaid-edit", markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let center = {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        let origin = editor_rect(&harness);
        let rect = laid.blocks[0].media[0].rect;
        (
            origin.x + rect.x + rect.width * 0.5,
            origin.y + laid.tops[0] + rect.y + rect.height * 0.5,
        )
    };
    double_click(&mut harness, center);
    assert_eq!(harness.app.display.expanded, Some(block_id));
    assert_eq!(harness.app.rich_editor.source_focus, Some(block_id));
    {
        let block = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
        let map = block.source_card.as_ref().expect("unified source card map");
        let shown = &block.text[map.text_range.clone()];
        assert!(
            shown.starts_with("```mermaid") && shown.contains("A-->B"),
            "Mermaid source card shows the whole fenced block source: {shown:?}"
        );
    }

    // 卡内点击落 TextDoc 光标，输入直接写 TextDoc 并重建派生 RichDoc，块身份/展开态保持。
    let point = card_line_point(&harness, 0, "A-->B");
    harness.click_at(point);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_focus, Some(block_id));
    harness.type_text("!");
    harness.settle();
    assert_ne!(harness.app.text.text(), markdown);
    assert!(
        harness.app.text.text().contains('!')
            && harness.app.text.text().contains("-->B")
            && harness.app.text.text().ends_with("\n\nTail\n"),
        "typing in the Mermaid unified card updates the source: {:?}",
        harness.app.text.text()
    );
    assert_eq!(harness.app.display.expanded, Some(block_id));
    assert_eq!(
        harness.app.rich_editor.source_focus,
        Some(block_id),
        "block id survives TextDoc edit"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        markdown,
        "TextDoc undo restores source"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn source_card_undo_and_redo_shift_marker_pins() {
    let markdown = "```mermaid\ngraph TD\nA-->B\n```\n\nTail\n";
    let (mut harness, root) = open_document("phase29-undo-pin", markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    harness.app.display.expand(block_id);
    harness.settle();
    let point = card_line_point(&harness, 0, "A-->B");
    harness.click_at(point);
    harness.settle();
    let caret = harness.app.text.selection().caret;
    let pin = caret + 2..caret + 5;
    harness.app.display.marker_pins = vec![pin.clone()];
    harness.type_text("!");
    harness.settle();
    let shifted = pin.start + 1..pin.end + 1;
    assert_eq!(harness.app.display.marker_pins, vec![shifted.clone()]);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(
        harness.app.display.marker_pins,
        vec![pin],
        "undo shifts fixed markers back"
    );
    harness.shortcut(Shortcut::command('z').shift());
    harness.settle();
    assert_eq!(
        harness.app.display.marker_pins,
        vec![shifted],
        "redo shifts fixed markers forward"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn clicking_non_editable_block_draws_no_ring_and_double_click_expands() {
    let (mut harness, root) = open_document("phase29-select", "<div>Hello</div>\n\nBody\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    // 先点可编辑段落落光标，画布聚焦态稳定后记录像素基准。
    let (bx, by) = super::paragraph_screen_point(&harness, "Body");
    harness.click_at((bx, by));
    harness.settle();
    assert!(harness.app.text.selection().caret > 0);
    let point = html_block_point(&harness);
    harness.move_to(point);
    harness.settle();
    let before = harness.snapshot().pixels.clone();
    harness.click_at(point);
    harness.settle();
    assert_eq!(
        harness.snapshot().pixels,
        before,
        "clicking a non-editable object paints no block selection ring"
    );

    // 双击不可编辑块 → 展开统一源码卡。
    harness.advance(Duration::from_millis(600));
    let point = html_block_point(&harness);
    double_click(&mut harness, point);
    assert_eq!(harness.app.display.expanded, Some(block_id));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn context_menu_pins_and_unpins_markers() {
    let markdown = "**bold** alpha\n\nTail\n";
    let (mut harness, root) = open_document("phase29-pin", markdown);
    unlock(&mut harness);
    let (x, y) = super::paragraph_screen_point(&harness, "bold");
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-marker-pin"));
    harness.click(Role::MenuItem, tr("richtext-marker-pin"));
    harness.settle();
    assert_eq!(harness.app.display.marker_pins.len(), 1);
    let pin = harness.app.display.marker_pins[0].clone();
    assert_eq!(&markdown[pin], "bold");

    let (tx, ty) = super::paragraph_screen_point(&harness, "Tail");
    harness.advance(Duration::from_millis(600));
    harness.click_at((tx, ty));
    harness.settle();
    let block0 = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
    assert!(
        block0.text.contains("**bold**"),
        "pinned markers stay visible after caret leaves: {:?}",
        block0.text
    );

    harness.advance(Duration::from_millis(600));
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-marker-unpin"));
    harness.click(Role::MenuItem, tr("richtext-marker-unpin"));
    harness.settle();
    assert!(harness.app.display.marker_pins.is_empty());
    harness.advance(Duration::from_millis(600));
    harness.click_at((tx, ty));
    harness.settle();
    let block0 = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
    assert!(
        !block0.text.contains("**bold**"),
        "unpinned markers hide again after caret leaves: {:?}",
        block0.text
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn source_card_double_and_triple_click_select_word_and_block() {
    let markdown = "Alpha beta\n\nTail\n";
    let (mut harness, root) = open_document("phase29-card-select", markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    harness.app.display.expand(block_id);
    harness.settle();
    let point = card_line_point(&harness, 0, "Alpha beta");

    // 双击选词（源码卡内，不折叠卡）。
    harness.click_at(point);
    harness.click_at(point);
    harness.settle();
    let selected = harness.app.text.selection().range();
    assert_eq!(
        &markdown[selected], "Alpha",
        "double click selects the word under the pointer"
    );
    assert_eq!(harness.app.display.expanded, Some(block_id));

    // 三击选块（整块源文本）。
    harness.advance(Duration::from_millis(600));
    harness.click_at(point);
    harness.click_at(point);
    harness.click_at(point);
    harness.settle();
    let selected = harness.app.text.selection().range();
    assert_eq!(
        &markdown[selected], "Alpha beta",
        "triple click selects the whole block source"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn source_card_ime_preedit_renders_without_writing_text_doc() {
    let markdown = "```mermaid\ngraph TD\nA-->B\n```\n\nTail\n";
    let (mut harness, root) = open_document("phase29-card-ime", markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    harness.app.display.expand(block_id);
    harness.settle();
    let point = card_line_point(&harness, 0, "A-->B");
    harness.click_at(point);
    harness.settle();
    let before = harness.snapshot().pixels.clone();
    harness.compose("zhong");
    assert_eq!(harness.app.rich_editor.last_preedit, "zhong");
    assert_eq!(
        harness.app.text.text(),
        markdown,
        "preedit must not enter TextDoc"
    );
    assert_ne!(
        harness.snapshot().pixels.clone(),
        before,
        "preedit must be painted inside the source card"
    );
    let block = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
    let map = block
        .source_card
        .as_ref()
        .expect("source card stays open during preedit");
    assert!(
        block.text[map.text_range.clone()].contains("zhong"),
        "preedit text is typeset in the source card: {:?}",
        &block.text[map.text_range.clone()]
    );

    harness.type_text("中");
    harness.settle();
    assert_eq!(harness.app.rich_editor.last_preedit, "");
    assert!(harness.app.text.text().contains("中"));
    assert_eq!(harness.app.display.expanded, Some(block_id));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn math_unified_source_card_edits_text_doc() {
    let markdown = "$$\nx^2\n$$\n\nTail\n";
    let (mut harness, root) = open_document("phase29-math-edit", markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    harness.app.display.expand(block_id);
    harness.settle();
    let point = card_line_point(&harness, 0, "x^2");
    harness.click_at(point);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_focus, Some(block_id));
    harness.type_text("!");
    harness.settle();
    assert_ne!(harness.app.text.text(), markdown);
    assert!(harness.app.text.text().contains('!'));
    assert_eq!(harness.app.display.expanded, Some(block_id));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn source_card_expand_and_collapse_animate_without_scrolling_viewport() {
    let markdown = "```mermaid\ngraph TD\nA-->B\nC-->D\n```\n\nTail paragraph.\n";
    let (mut harness, root) = open_document_with("phase29-fold-anim", markdown, true);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let center = {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        let origin = super::editor_rect(&harness);
        let rect = laid.blocks[0].media[0].rect;
        (
            origin.x + rect.x + rect.width * 0.5,
            origin.y + laid.tops[0] + rect.y + rect.height * 0.5,
        )
    };
    let collapsed_top = harness.app.rich_editor.laid.as_ref().unwrap().tops[1];
    let offset_before = harness.app.viewport.offset();

    // 双击展开：动效中间帧高度介于收起与完全展开之间；画面不滚动。
    harness.click_at(center);
    harness.click_at(center);
    harness.advance(Duration::from_millis(80));
    assert_eq!(harness.app.display.expanded, Some(block_id));
    let mid_top = harness.app.rich_editor.laid.as_ref().unwrap().tops[1];
    assert!(
        mid_top > collapsed_top + 0.5,
        "expanding card has partial height: {collapsed_top} -> {mid_top}"
    );
    harness.settle();
    let open_top = harness.app.rich_editor.laid.as_ref().unwrap().tops[1];
    assert!(
        open_top > mid_top + 0.5,
        "expanding card finishes taller: {mid_top} -> {open_top}"
    );
    assert!(
        (harness.app.viewport.offset() - offset_before).abs() < 1.0,
        "double-click expand must not scroll the viewport: {offset_before} -> {}",
        harness.app.viewport.offset()
    );

    // 再次双击收起：同样有收叠中间帧，视口保持不动。
    harness.advance(Duration::from_millis(600));
    let offset_open = harness.app.viewport.offset();
    harness.click_at(center);
    harness.click_at(center);
    harness.advance(Duration::from_millis(80));
    assert_eq!(harness.app.display.expanded, None);
    let closing_top = harness.app.rich_editor.laid.as_ref().unwrap().tops[1];
    assert!(
        closing_top < open_top - 0.5 && closing_top > collapsed_top + 0.5,
        "collapsing card has partial height: {open_top} -> {closing_top}"
    );
    harness.settle();
    let closed_top = harness.app.rich_editor.laid.as_ref().unwrap().tops[1];
    assert!((closed_top - collapsed_top).abs() < 0.5);
    assert!(
        (harness.app.viewport.offset() - offset_open).abs() < 1.0,
        "double-click collapse must not scroll the viewport: {offset_open} -> {}",
        harness.app.viewport.offset()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn double_click_expand_near_viewport_bottom_keeps_upper_content_still() {
    let mut markdown = String::from("```rust\n");
    for i in 0..40 {
        markdown.push_str(&format!("fn line_{i}() {{}}\n"));
    }
    markdown.push_str("```\n\nTail paragraph.\n");
    let (mut harness, root) = open_document_with("phase29-expand-still", &markdown, true);
    unlock(&mut harness);
    let layout = harness.app.rich_editor.laid.as_ref().unwrap();
    assert!(
        layout.blocks[0].height > harness.app.rich_editor.view_h,
        "tall first block puts its source card below the viewport bottom"
    );
    let origin = super::editor_rect(&harness);
    let line = layout.blocks[0]
        .lines
        .iter()
        .find(|line| layout.blocks[0].text[line.range.clone()].contains("line_10"))
        .expect("code line");
    let click_point = (
        origin.x + line.left + 20.0,
        origin.y + layout.tops[0] + line.top + line.line_h * 0.5,
    );
    let offset_before = harness.app.viewport.offset();
    let tail_top_before = layout.tops[1];
    double_click(&mut harness, click_point);
    let layout = harness.app.rich_editor.laid.as_ref().unwrap();
    assert_eq!(harness.app.display.expanded, Some(layout.blocks[0].id));
    assert!(
        layout.blocks[0].source_card.is_some(),
        "double click expands the source card below the viewport-filling block"
    );
    assert!(
        layout.tops[0].abs() < 0.01,
        "the expanded block's own top stays put: {}",
        layout.tops[0]
    );
    assert!(
        layout.tops[1] > tail_top_before + 100.0,
        "the card grows downward and pushes following content down ({tail_top_before} -> {})",
        layout.tops[1]
    );
    assert!(
        (harness.app.viewport.offset() - offset_before).abs() < 1.0,
        "expanding with the card below the viewport must not scroll: {offset_before} -> {}",
        harness.app.viewport.offset()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn split_source_edit_keeps_expanded_block_identity() {
    use crate::app::Layout;
    let markdown = "A\n\nB\n";
    let (mut harness, root) = open_document("phase29-split-id", markdown);
    harness.app.set_layout(Layout::Split);
    harness.settle();
    let b_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[1].id;
    harness.app.display.expand(b_id);
    harness.settle();

    // 分栏左栏在文档顶部插入 New；防抖后后台整篇解析落地替换活文档。
    let rect = harness.only(Role::MultilineTextInput).rect();
    harness.click_at((rect.x + 10.0, rect.y + 12.0));
    harness.settle();
    harness.type_text("New\n\n");
    harness.settle();
    let expected = "New\n\nA\n\nB\n";
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| editor.doc.source == expected)
    {
        assert!(std::time::Instant::now() < deadline, "parse result landed");
        harness.advance(Duration::from_millis(50));
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.settle();
    let editor = harness.app.rich_editor.editor.as_ref().unwrap();
    assert_eq!(editor.doc.source, expected);
    assert_eq!(
        harness.app.display.expanded,
        Some(b_id),
        "expanded block id survives the source edit parse"
    );
    let block = editor.doc.find_block(b_id).expect("block id still exists");
    assert_eq!(
        block.text.text, "B",
        "block id still points at B, not the inserted block"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cross_block_selection_into_html_block_replaces_whole_selection() {
    use aimio_markdown::document::{BlockKind, DocPos, DocSelection, PlacePath};
    let markdown = "Intro paragraph\n\n<table>\n  <tr><td>Alpha cell</td></tr>\n</table>\n\nTail\n";
    let (mut harness, root) = open_document("phase29-cross-html", markdown);
    unlock(&mut harness);
    let selection = {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        let intro = editor.doc.blocks[0].id;
        let html = editor
            .doc
            .blocks
            .iter()
            .find(|block| matches!(block.kind, BlockKind::HtmlBlock { .. }))
            .expect("html block");
        let BlockKind::HtmlBlock { raw } = &html.kind else {
            unreachable!()
        };
        let end = DocPos {
            block: html.id,
            path: PlacePath::Text,
            offset: raw.find("Alpha").unwrap() + "Alpha".len(),
        };
        let start = DocPos {
            block: intro,
            path: PlacePath::Text,
            offset: 0,
        };
        editor.doc.source_selection(&DocSelection::new(start, end))
    };
    let set_selection = |harness: &mut Harness<App>| {
        harness
            .app
            .rich_editor
            .editor
            .as_mut()
            .unwrap()
            .set_source_selection(selection);
        harness.app.text.set_selection(selection);
        harness.app.rich_editor.refocus = true;
        harness.app.rich_editor.source_focus = None;
        harness.settle();
    };
    set_selection(&mut harness);
    harness.type_text("X");
    harness.settle();
    let text = harness.app.text.text().to_owned();
    assert!(
        text.starts_with("X cell</td></tr>"),
        "selection spanning into an HTML block must be replaced as a whole: {text:?}"
    );
    assert!(!text.contains("Intro paragraph"));
    assert!(text.ends_with("Tail\n"));

    // 撤销后同选区按 Backspace 同样整段删除，不残留前段。
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    set_selection(&mut harness);
    harness.key(Key::Backspace);
    harness.settle();
    let text = harness.app.text.text().to_owned();
    assert!(
        text.starts_with(" cell</td></tr>"),
        "backspace over the same selection deletes it as a whole: {text:?}"
    );
    assert!(!text.contains("Intro paragraph"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn double_click_html_block_expands_unified_source_and_respects_expand_kinds() {
    let (mut harness, root) = open_document("phase29-dbl", "<div>Hello</div>\n\nTail\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    assert_eq!(harness.app.display.expanded, None);
    let point = html_block_point(&harness);
    double_click(&mut harness, point);
    assert_eq!(harness.app.display.expanded, Some(block_id));

    let point = html_block_point(&harness);
    double_click(&mut harness, point);
    assert_eq!(harness.app.display.expanded, None);

    harness
        .app
        .config
        .editor_expand_kinds
        .retain(|kind| *kind != SourceExpandKind::Html);
    let point = html_block_point(&harness);
    double_click(&mut harness, point);
    assert_eq!(harness.app.display.expanded, None);
    let _ = std::fs::remove_dir_all(&root);
}
