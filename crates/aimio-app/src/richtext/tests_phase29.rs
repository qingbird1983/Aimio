//! Phase-29 统一块级源码展开层：编辑页双击非可编辑渲染块展开源码卡，并由 expand 清单门控。

use aimio_markdown::query::SourceExpandKind;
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
