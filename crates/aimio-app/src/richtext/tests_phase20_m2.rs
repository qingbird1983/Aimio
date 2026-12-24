//! Phase-20 M2 Harness 回归：嵌套容器内斜杠菜单与 Definition 源码框编辑。

use aimio_markdown::document::BlockKind;
use cpui::Key;
use cpui_test::Harness;

use super::{open_document, paragraph_screen_point, unlock};
use crate::app::App;

fn click_line_home(harness: &mut Harness<App>, needle: &str) {
    let (x, y) = paragraph_screen_point(harness, needle);
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Home);
    harness.settle();
}

fn slash_confirm(harness: &mut Harness<App>, query: &str) {
    harness.type_text("/");
    harness.settle();
    assert!(
        harness.app.rich_editor.slash.is_some(),
        "slash menu should open: {:?}",
        harness.app.editor
    );
    harness.type_text(query);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.rich_editor.slash.is_none(),
        "slash menu closes after confirm"
    );
}

fn child_kinds(harness: &Harness<App>, top: usize) -> Vec<String> {
    let editor = harness.app.rich_editor.editor.as_ref().expect("editor");
    editor
        .doc
        .blocks
        .get(top)
        .map(|block| {
            block
                .children
                .iter()
                .flat_map(|child| {
                    let mut kinds = vec![format!("{:?}", child.kind)];
                    for grand in &child.children {
                        kinds.push(format!("{:?}", grand.kind));
                    }
                    kinds
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn slash_menu_inserts_blocks_inside_list_and_quote() {
    // 列表项内 `/代码`：插入代码块并清理查询文本，结果留在列表项内，一步撤销回原文。
    let (mut harness, root) = open_document("phase20-m2-list", "- item\n");
    unlock(&mut harness);
    click_line_home(&mut harness, "item");
    slash_confirm(&mut harness, "code");
    assert!(
        child_kinds(&harness, 0)
            .iter()
            .any(|kind| kind.contains("CodeBlock")),
        "code block inserted inside list item: {:?} export={:?}",
        child_kinds(&harness, 0),
        harness.app.editor
    );
    let saved = harness.app.editor.clone();
    assert!(
        saved.contains("```") && saved.contains("item") && !saved.contains("/code"),
        "list item content stays without slash query: {saved:?}"
    );
    // 查询清理 + 插入同一步撤销：回到确认前（`/code` 与插入块一起撤回）。
    harness.shortcut(cpui::Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "- /codeitem\n");
    let _ = std::fs::remove_dir_all(&root);

    // 引用内 `/table`：表格插入到引用正文（仍在引用内）。
    let (mut harness, root) = open_document("phase20-m2-quote", "> quote\n");
    unlock(&mut harness);
    click_line_home(&mut harness, "quote");
    slash_confirm(&mut harness, "table");
    let editor = harness.app.rich_editor.editor.as_ref().expect("editor");
    assert!(
        matches!(editor.doc.blocks[0].kind, BlockKind::Blockquote { .. }),
        "quote container remains"
    );
    assert!(
        editor.doc.blocks[0]
            .children
            .iter()
            .any(|child| matches!(child.kind, BlockKind::Table { .. })),
        "table inserted inside quote: {:?}",
        child_kinds(&harness, 0)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn definition_source_box_is_visible_and_editable_in_editor() {
    let (mut harness, root) = open_document(
        "phase20-m2-def",
        "[ref]: https://e.com \"Title\"\n\nSee [ref][ref].\n",
    );
    unlock(&mut harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid").clone();
    let (bi, block) = laid
        .blocks
        .iter()
        .enumerate()
        .find(|(_, block)| block.text.contains("[ref]:"))
        .expect("definition source box laid in editing layout");
    assert!(
        !block.text.contains("See"),
        "definition is its own block: {:?}",
        block.text
    );
    let line = block.lines.first().expect("definition source line");
    let rect = super::editor_rect(&harness);
    harness.click_at((
        rect.x + line.left + 6.0,
        rect.y + laid.tops[bi] + line.top + line.line_h * 0.5,
    ));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("v2");
    harness.settle();
    assert!(
        harness.app.editor.contains("\"Title\"v2"),
        "definition source accepts input: {:?}",
        harness.app.editor
    );
    // 源码框编辑走源事务，可一步撤销。
    harness.shortcut(cpui::Shortcut::command('z'));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .starts_with("[ref]: https://e.com \"Title\"\n"),
        "definition edit undoes: {:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}
