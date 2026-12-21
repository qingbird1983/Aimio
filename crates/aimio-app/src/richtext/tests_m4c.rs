//! Phase-12 M4c-1：设置「显示 Markdown 标记」驱动编辑页核心 `edit` 标记态。

use cpui::Key;

use super::tests::{editor_rect, open_document, paragraph_point, unlock};

#[test]
fn show_markup_setting_switches_editor_markup_and_hidden_restores() {
    let (mut harness, root) = open_document(
        "m4c-markup",
        "**粗体** 与 [链接](https://example.com)\n\n# 标题 **加粗**\n",
    );
    unlock(&mut harness);
    harness.settle();
    let state = &harness.app.rich_editor;
    assert!(!state.show_markup, "markup hidden by default");
    let block = state
        .blocks
        .iter()
        .find(|block| block.text.contains("粗体"))
        .expect("paragraph")
        .clone();
    let hidden_layout = &state.cache.get(&block.key).expect("layout").layout;
    assert_eq!(hidden_layout.display_text, block.text);
    assert!(!hidden_layout.display_text.contains("**"));

    harness.app.config.show_markup = true;
    harness.settle();
    let state = &harness.app.rich_editor;
    assert!(state.show_markup);
    let shown = state.cache.get(&block.key).expect("layout").layout.clone();
    assert!(
        shown.display_text.contains("**粗体**"),
        "shown markup: {}",
        shown.display_text
    );
    assert!(shown.display_text.contains("[链接](https://example.com)"));
    let heading = state
        .blocks
        .iter()
        .find(|block| matches!(block.kind, super::DisplayKind::Heading(1)))
        .expect("heading")
        .clone();
    let head = &state.cache.get(&heading.key).expect("head").layout;
    assert!(head.display_text.starts_with("# "));
    assert!(head.display_text.contains("**加粗**"));

    harness.app.config.show_markup = false;
    harness.settle();
    let state = &harness.app.rich_editor;
    assert!(!state.show_markup);
    let restored = &state.cache.get(&block.key).expect("layout").layout;
    assert_eq!(restored.display_text, block.text);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn shown_markup_keeps_end_and_typing_in_model_offsets() {
    let (mut harness, root) = open_document("m4c-markup-caret", "**bold** tail\n");
    unlock(&mut harness);
    harness.app.config.show_markup = true;
    harness.settle();
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "bold");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("Z");
    harness.settle();
    assert_eq!(
        harness.app.editor, "**bold** tailZ\n",
        "End lands at model end, not before/after markup text"
    );
    harness.key(Key::Backspace);
    harness.settle();
    assert_eq!(harness.app.editor, "**bold** tail\n");
    harness.app.config.show_markup = false;
    harness.settle();
    let state = &harness.app.rich_editor;
    let block = state
        .blocks
        .iter()
        .find(|block| block.text.contains("tail"))
        .expect("paragraph")
        .clone();
    let restored = &state.cache.get(&block.key).expect("layout").layout;
    assert_eq!(restored.display_text, block.text);
    let _ = std::fs::remove_dir_all(&root);
}
