//! Q-200 编辑页尾随空格回归：真实键入空格后覆盖层光标位置随每个空格前进，
//! 之后再输入文字，空格与文字顺序/光标位置一致。

use aimio_markdown::query;
use cpui::Key;
use cpui_test::Harness;

use super::{open_document, paragraph_screen_point, unlock};
use crate::app::App;

#[test]
fn typed_spaces_advance_editing_caret_geometry() {
    let (mut harness, root) = open_document("trailing-space", "ab\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "ab");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();

    let fonts = cpui::FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts");
    let engine = crate::md_base::CpuiText(&fonts);
    let caret_xy = |harness: &Harness<App>| -> (f32, f32) {
        let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
        let caret = harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("editor")
            .doc_selection()
            .caret
            .clone();
        let rect = query::caret_rect(laid, &engine, &caret).expect("caret rect");
        (rect.x, rect.y)
    };

    let mut last = caret_xy(&harness);
    for index in 0..3 {
        harness.type_text(" ");
        harness.settle();
        let next = caret_xy(&harness);
        assert!(
            next.0 > last.0 + 1.0,
            "space {index} must advance caret: {last:?} -> {next:?}"
        );
        last = next;
    }
    let text = &harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .doc
        .blocks[0]
        .text
        .text;
    assert_eq!(text, "ab   ", "spaces are kept in the model");
    harness.type_text("c");
    harness.settle();
    let after = caret_xy(&harness);
    assert!(
        after.0 > last.0 + 1.0,
        "text after spaces advances caret: {last:?} -> {after:?}"
    );
    let text = &harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .doc
        .blocks[0]
        .text
        .text;
    assert_eq!(text, "ab   c");
    let _ = std::fs::remove_dir_all(&root);
}
