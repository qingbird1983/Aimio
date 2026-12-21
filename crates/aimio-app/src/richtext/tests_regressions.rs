//! 编辑页回归：IME 预编辑在基座排版中占位、阅读↔编辑切换保持视口内容锚点。

use std::time::Duration;

use aimio_i18n::tr;
use cpui_test::Role;

use super::{open_document, paragraph_screen_point, unlock};

#[test]
fn ime_preedit_is_typeset_and_shifts_following_text() {
    let (mut harness, root) = open_document("ime-preedit", "# T\n\nAlpha omega.\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "omega");
    harness.click_at((x, y));
    harness.settle();
    let before = harness
        .app
        .rich_editor
        .laid
        .as_ref()
        .expect("base layout")
        .blocks
        .iter()
        .find(|block| block.text.contains("omega"))
        .expect("paragraph")
        .clone();

    harness.compose("zhong");
    assert_eq!(harness.app.rich_editor.last_preedit, "zhong");
    assert!(
        !harness.app.editor.contains("zhong"),
        "preedit must not enter the document: {:?}",
        harness.app.editor
    );
    let laid = harness.app.rich_editor.laid.as_ref().expect("base layout");
    let block = laid
        .blocks
        .iter()
        .find(|block| block.text.contains("omega"))
        .expect("paragraph");
    assert!(
        block.text.contains("zhong") && block.text.ends_with("lpha omega."),
        "preedit must be typeset before the following text and push it: {:?}",
        block.text
    );
    assert_eq!(
        block.text.len(),
        before.text.len() + "zhong".len(),
        "following text stays in order after the preedit"
    );

    harness.type_text("中");
    harness.settle();
    assert!(
        harness.app.editor.contains("A中lpha omega."),
        "committed text replaces the preedit: {:?}",
        harness.app.editor
    );
    let laid = harness.app.rich_editor.laid.as_ref().expect("base layout");
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("A中lpha omega.") && !block.text.contains("zhong")),
        "commit lays out the real document again"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn toggling_edit_mode_keeps_scroll_position() {
    let mut markdown = String::new();
    for index in 0..80 {
        markdown.push_str(&format!(
            "Paragraph number {index} with enough words to form one complete line.\n\n"
        ));
    }
    let (mut harness, root) = open_document("scroll-sync", &markdown);
    harness.ctx.input.scroll_notches = true;
    for _ in 0..14 {
        harness.scroll_at((700., 400.), 0., 300.);
        harness.advance(Duration::from_millis(16));
    }
    harness.settle();
    let before = harness.app.preview_scroll;
    assert!(before > 300., "test setup must scroll first, got {before}");
    let reading_anchor = harness
        .app
        .base_reading
        .current_anchor()
        .expect("reading viewport anchor");

    harness.click(Role::Button, tr("richtext-lock-locked"));
    harness.settle();
    assert!(harness.app.is_editing_page());
    let editing = harness.app.rich_editor.view_offset;
    assert!(
        editing > 300.,
        "unlocking must not jump back to the top: editing={editing}"
    );
    let edit_anchor = harness
        .app
        .rich_editor
        .anchor
        .expect("editing viewport anchor");
    assert_eq!(
        edit_anchor.0, reading_anchor.0,
        "same top block after unlock"
    );
    assert!(
        (edit_anchor.1 - reading_anchor.1).abs() < 1.0,
        "same block offset after unlock: reading={reading_anchor:?} editing={edit_anchor:?}"
    );

    for _ in 0..3 {
        harness.scroll_at((700., 400.), 0., -300.);
        harness.advance(Duration::from_millis(16));
    }
    harness.settle();
    let scrolled = harness.app.rich_editor.view_offset;
    assert!(
        scrolled < editing - 100.,
        "test setup: edit page must scroll, got {scrolled} (was {editing})"
    );
    let edit_anchor = harness
        .app
        .rich_editor
        .anchor
        .expect("editing viewport anchor");
    harness.click(Role::Button, tr("richtext-lock-editing"));
    harness.settle();
    assert!(harness.app.page_locked);
    let back = harness.app.preview_scroll;
    assert!(
        back > 300. && harness.app.base_reading.current_anchor().is_some(),
        "locking must not jump back to the top: back={back}"
    );
    let back_anchor = harness
        .app
        .base_reading
        .current_anchor()
        .expect("reading viewport anchor");
    assert_eq!(back_anchor.0, edit_anchor.0, "same top block after lock");
    assert!(
        (back_anchor.1 - edit_anchor.1).abs() < 1.0,
        "same block offset after lock: editing={edit_anchor:?} reading={back_anchor:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
