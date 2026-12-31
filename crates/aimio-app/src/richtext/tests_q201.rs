//! Q-201-A Harness：锚定输入浮层（链接 / Callout / 代码语言）不占正文流、
//! 底部锚点翻上、外点与 Esc 关闭回焦且不穿透、面板互斥。

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::Role;

use super::{editor_rect, open_document, paragraph_screen_point, unlock};

const WINDOW_W: f32 = 1300.0;
const WINDOW_H: f32 = 820.0;

/// 浮层控件都落在窗口内（四周留 4px 的设计边距之外只允许取整误差）。
fn assert_panel_inside_window(harness: &cpui_test::Harness<crate::app::App>) {
    let mut controls = 0usize;
    for role in [Role::TextInput, Role::MenuItem] {
        for control in harness.all(role) {
            let r = control.rect();
            assert!(
                r.x >= 0.0
                    && r.y >= 0.0
                    && r.x + r.w <= WINDOW_W + 0.5
                    && r.y + r.h <= WINDOW_H + 0.5,
                "panel control inside window: {r:?}"
            );
            controls += 1;
        }
    }
    assert!(controls > 0, "panel shows its controls");
    for name in [tr("richtext-link-apply"), tr("workspace-cancel")] {
        if let Some(button) = harness.find(Role::Button, name) {
            let r = button.rect();
            assert!(
                r.x >= 0.0
                    && r.y >= 0.0
                    && r.x + r.w <= WINDOW_W + 0.5
                    && r.y + r.h <= WINDOW_H + 0.5,
                "panel action `{name}` inside window: {r:?}"
            );
        }
    }
}

#[test]
fn link_panel_floats_without_moving_the_page_and_dismisses_cleanly() {
    let markdown = "First paragraph here\n\nSecond paragraph here\n";
    let (mut harness, root) = open_document("q201-link-float", markdown);
    unlock(&mut harness);

    let (x, y) = paragraph_screen_point(&harness, "First");
    harness.click_at((x, y));
    harness.settle();
    let canvas_before = editor_rect(&harness);
    let offset_before = harness.app.viewport.offset();
    let selection_before = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .clone();

    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_some());
    assert_eq!(harness.all(Role::TextInput).len(), 3);
    assert_panel_inside_window(&harness);
    assert_eq!(
        editor_rect(&harness),
        canvas_before,
        "opening the link panel must not move or shrink the editor canvas"
    );
    assert_eq!(
        harness.app.viewport.offset(),
        offset_before,
        "opening the link panel must not change the scroll offset"
    );

    // 外点：点在面板外、正文内；这一下只关闭面板，不得穿透改光标或滚动。
    let outside = (
        canvas_before.x + canvas_before.w - 12.0,
        canvas_before.y + 120.0,
    );
    harness.click_at(outside);
    harness.settle();
    assert!(
        harness.app.rich_editor.link_edit.is_none(),
        "outside press dismisses the panel"
    );
    assert!(
        harness.app.rich_editor.focused,
        "dismissing returns focus to the editor"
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
    assert_eq!(editor_rect(&harness), canvas_before);
    assert_eq!(harness.app.viewport.offset(), offset_before);

    // Esc 同样是取消关闭并回焦，不改正文。
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_none());
    assert!(harness.app.rich_editor.focused);
    assert_eq!(harness.app.text.text(), markdown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn callout_and_language_panels_float_without_moving_the_document() {
    let markdown = "Intro paragraph\n\n> [!NOTE] 标题\n> 正文段落\n\n```rust\nfn main() {}\n```\n";
    let (mut harness, root) = open_document("q201-callout-lang-float", markdown);
    unlock(&mut harness);
    let canvas = editor_rect(&harness);
    let offset = harness.app.viewport.offset();

    // Callout 头部面板
    let head = harness.get(Role::Button, tr("richtext-callout-edit"));
    harness.click_at(head.center());
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_some());
    assert!(harness.all(Role::TextInput).is_empty());
    assert_eq!(harness.all(Role::MenuItem).len(), 5);
    assert_panel_inside_window(&harness);
    assert_eq!(
        editor_rect(&harness),
        canvas,
        "callout panel must not occupy the document flow"
    );
    assert_eq!(harness.app.viewport.offset(), offset);
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_none());
    assert!(harness.app.rich_editor.focused);

    // 代码语言面板（右键代码块 → 菜单打开）
    let (x, y) = {
        let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
        let (bi, block) = laid
            .blocks
            .iter()
            .enumerate()
            .find(|(_, block)| block.text.contains("fn main"))
            .expect("code block");
        let line = block.lines.first().expect("code line");
        let rect = editor_rect(&harness);
        (
            rect.x + line.left + 12.0,
            rect.y + laid.tops[bi] + line.top + line.line_h * 0.5,
        )
    };
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-code-language-action"));
    harness.settle();
    assert!(harness.app.rich_editor.lang_edit.is_some());
    assert_eq!(harness.all(Role::TextInput).len(), 1);
    assert_panel_inside_window(&harness);
    assert_eq!(
        editor_rect(&harness),
        canvas,
        "language panel must not occupy the document flow"
    );
    assert_eq!(harness.app.viewport.offset(), offset);
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.lang_edit.is_none());
    assert!(harness.app.rich_editor.focused);
    assert_eq!(harness.app.text.text(), markdown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn anchored_panel_flips_above_when_below_space_runs_out() {
    let markdown = (0..48)
        .map(|i| format!("Paragraph {i} fills the page with some words.\n"))
        .collect::<Vec<_>>()
        .join("\n");
    let (mut harness, root) = open_document("q201-flip", &markdown);
    unlock(&mut harness);
    let editor = editor_rect(&harness);
    let scroll_point = (editor.x + 200.0, editor.y + 260.0);
    for _ in 0..4 {
        harness.scroll_at(scroll_point, 0.0, 600.0);
        harness.settle();
    }
    let anchor = paragraph_screen_point(&harness, "Paragraph 47");
    assert!(
        anchor.1 > editor.y + 100.0 && anchor.1 < WINDOW_H,
        "tail paragraph is on screen: {anchor:?}"
    );
    harness.click_at(anchor);
    harness.settle();
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_some());
    assert_panel_inside_window(&harness);
    let inputs = harness.all(Role::TextInput);
    assert_eq!(inputs.len(), 3);
    let bottom = inputs
        .iter()
        .map(|input| input.rect().y + input.rect().h)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        bottom < anchor.1,
        "a panel anchored near the window bottom flips above the caret (panel bottom {bottom}, anchor y {})",
        anchor.1
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn anchored_editor_panels_are_mutually_exclusive() {
    let markdown = "[link](https://e.test)\n\n> [!NOTE] 标题\n> 正文\n\n```rust\nlet x = 1;\n```\n";
    let (mut harness, root) = open_document("q201-exclusive", markdown);
    unlock(&mut harness);
    let (callout_id, code_id) = {
        let doc = &harness.app.rich_editor.editor.as_ref().unwrap().doc;
        let callout = doc
            .blocks
            .iter()
            .find_map(|block| match &block.kind {
                aimio_markdown::document::BlockKind::Blockquote { callout: Some(_) } => {
                    Some(block.id)
                }
                _ => None,
            })
            .expect("callout block");
        let code = doc
            .blocks
            .iter()
            .find_map(|block| match &block.kind {
                aimio_markdown::document::BlockKind::CodeBlock { .. } => Some(block.id),
                _ => None,
            })
            .expect("code block");
        (callout, code)
    };
    let (x, y) = paragraph_screen_point(&harness, "link");
    harness.click_at((x, y));
    harness.settle();
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_some());
    crate::richtext::callout_bar::open(&mut harness.app, callout_id);
    assert!(harness.app.rich_editor.callout_edit.is_some());
    assert!(harness.app.rich_editor.link_edit.is_none());
    crate::richtext::lang_bar::open(&mut harness.app, code_id, "rs".into());
    assert!(harness.app.rich_editor.lang_edit.is_some());
    assert!(harness.app.rich_editor.callout_edit.is_none());
    crate::richtext::links::open_panel(&mut harness.app);
    assert!(harness.app.rich_editor.link_edit.is_some());
    assert!(harness.app.rich_editor.lang_edit.is_none());
    let _ = std::fs::remove_dir_all(&root);
}
