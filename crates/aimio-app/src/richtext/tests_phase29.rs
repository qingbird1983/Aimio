//! Phase-29 统一块级源码展开层：编辑页双击非可编辑渲染块展开源码卡，并由 expand 清单门控。

use aimio_markdown::query::SourceExpandKind;
use cpui::Shortcut;
use cpui_test::Harness;

use crate::app::App;

use super::{editor_rect, open_document, unlock};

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
    assert_ne!(harness.app.editor, markdown);
    assert!(
        harness.app.editor.contains('!')
            && harness.app.editor.contains("-->B")
            && harness.app.editor.ends_with("\n\nTail\n"),
        "typing in the Mermaid unified card updates the source: {:?}",
        harness.app.editor
    );
    assert_eq!(harness.app.display.expanded, Some(block_id));
    assert_eq!(
        harness.app.rich_editor.source_focus,
        Some(block_id),
        "block id survives TextDoc edit"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown, "TextDoc undo restores source");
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
    assert_ne!(harness.app.editor, markdown);
    assert!(harness.app.editor.contains('!'));
    assert_eq!(harness.app.display.expanded, Some(block_id));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);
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
    assert_eq!(harness.app.rich_editor.source_open, Some(block_id));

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
