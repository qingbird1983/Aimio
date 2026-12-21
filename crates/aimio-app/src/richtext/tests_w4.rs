//! Phase-10 W4 Harness 行为测试：表格单元格编辑/导航/行列菜单、代码块高亮与语言、
//! 公式/Mermaid/HTML 源码框与预览、行内公式与硬换行显示、frontmatter/脚注保真。

use aimio_i18n::tr;
use aimio_richtext::{InlineObject, PlacePath};
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::display::{DisplayKind, SourceKind};
use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::App;

fn click_block(harness: &mut Harness<App>, needle: &str) -> (f32, f32) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    (x, y)
}

fn block_index(harness: &Harness<App>, needle: &str) -> usize {
    harness
        .app
        .rich_editor
        .blocks
        .iter()
        .position(|block| block.text.contains(needle))
        .expect("display block")
}

#[test]
fn table_cells_edit_navigate_and_context_menu() {
    let markdown = "| H1 | H2 |\n| :--- | ---: |\n| alpha | beta |\n\nTail\n";
    let (mut harness, root) = open_document("w4-table", markdown);
    unlock(&mut harness);
    let table_count = harness
        .app
        .rich_editor
        .blocks
        .iter()
        .filter(|block| block.kind == DisplayKind::TableCell)
        .count();
    assert_eq!(table_count, 4, "2 columns x 2 rows");
    let layout = &harness.app.rich_editor;
    let first = layout
        .blocks
        .iter()
        .find(|block| block.table.as_ref().is_some_and(|meta| meta.header))
        .unwrap();
    assert!(first.table.as_ref().unwrap().header);
    let cell = layout.cache.get(&first.key).unwrap().layout.cell_h;
    assert!(cell > 0.0 && cell == layout.cache.get(&first.key).unwrap().layout.height);

    // 单元格内输入与撤销。
    click_block(&mut harness, "alpha");
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(harness.app.editor.contains("| alpha! | beta |"));
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(harness.app.editor.contains("| alpha | beta |"));

    // Tab / Shift+Tab 在单元格之间移动（选住目标格内容）。
    click_block(&mut harness, "alpha");
    harness.key(Key::Tab);
    harness.settle();
    let selection = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .clone();
    assert_eq!(selection.caret.path, PlacePath::Cell(3));
    assert!(!selection.is_empty());
    harness.ctx.input.shift = true;
    harness.key(Key::Tab);
    harness.ctx.input.shift = false;
    harness.settle();
    let selection = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .clone();
    assert_eq!(selection.caret.path, PlacePath::Cell(2));

    // Enter 在表头进入下一行同列；在末行插入新行（先 Esc 收起选区浮动工具栏，避免其覆盖表头）。
    harness.key(Key::Escape);
    harness.settle();
    click_block(&mut harness, "H1");
    harness.key(Key::Enter);
    harness.settle();
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret
        .clone();
    assert_eq!(caret.path, PlacePath::Cell(2));
    assert_eq!(harness.app.editor, markdown);
    click_block(&mut harness, "alpha");
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "| H1 | H2 |\n| :--- | ---: |\n| alpha | beta |\n|  |  |\n\nTail\n"
    );
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret
        .clone();
    assert_eq!(caret.path, PlacePath::Cell(4));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 右键菜单：表格行列增删/对齐入口可用。
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "beta");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    for key in [
        "richtext-table-row-above",
        "richtext-table-row-below",
        "richtext-table-row-delete",
        "richtext-table-col-left",
        "richtext-table-col-right",
        "richtext-table-col-delete",
        "richtext-table-align-center",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-table-col-right"));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .starts_with("| H1 | H2 |  |\n| :--- | ---: | --- |")
    );
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    let (x, y) = paragraph_point(&harness, "alpha");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-table-align-center"));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .starts_with("| H1 | H2 |\n| :---: | ---: |")
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn code_block_highlight_language_panel_and_mermaid_preview() {
    let markdown = "```rust\nfn main() {}\n```\n\nTail\n";
    let (mut harness, root) = open_document("w4-code", markdown);
    unlock(&mut harness);
    let index = block_index(&harness, "fn main");
    let block = &harness.app.rich_editor.blocks[index];
    assert_eq!(block.kind, DisplayKind::Code);
    assert_eq!(block.code_lang.as_deref(), Some("rust"));
    let layout = &harness
        .app
        .rich_editor
        .cache
        .get(&block.key)
        .unwrap()
        .layout;
    assert!(layout.spans.len() > 1, "syntax highlight splits runs");
    let keyword = harness.app.reading_style(false).colors.syntax.keyword;
    assert!(
        layout
            .spans
            .iter()
            .any(|span| span.color == crate::md_base::core_color(keyword))
    );

    // 右键菜单改代码块语言。
    let rect = editor_rect(&harness);
    let (x, y) = click_block(&mut harness, "fn main");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-code-language-action"));
    harness.settle();
    assert!(
        !harness.all(Role::TextInput).is_empty(),
        "language panel opens"
    );
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("python");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "```python\nfn main() {}\n```\n\nTail\n");
    assert!(harness.all(Role::TextInput).is_empty());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);
    let _ = std::fs::remove_dir_all(&root);

    // Mermaid 代码块：源码框 + 画布内图表预览（布局预留预览区）。
    let mermaid_doc = "```mermaid\nflowchart TD\nA[Start] --> B[End]\n```\n";
    let (mut harness, root) = open_document("w4-mermaid", mermaid_doc);
    unlock(&mut harness);
    let index = block_index(&harness, "flowchart");
    let block = &harness.app.rich_editor.blocks[index];
    let layout = &harness
        .app
        .rich_editor
        .cache
        .get(&block.key)
        .unwrap()
        .layout;
    assert!(layout.preview_h > 0.0, "mermaid preview height reserved");
    assert_eq!(harness.app.editor, mermaid_doc);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn math_and_html_source_boxes_preview_and_edit() {
    let markdown = "$$\nx^2 + y^2\n$$\n\n<div><b>Hello</b> world</div>\n\nTail\n";
    let (mut harness, root) = open_document("w4-source", markdown);
    unlock(&mut harness);
    let math_index = block_index(&harness, "x^2 + y^2");
    let html_index = block_index(&harness, "<div>");
    {
        let state = &harness.app.rich_editor;
        let math = &state.blocks[math_index];
        assert_eq!(math.kind, DisplayKind::Source(SourceKind::Math));
        assert!(math.editable);
        let layout = &state.cache.get(&math.key).unwrap().layout;
        assert!(layout.preview_h > 0.0, "math preview reserved");
        let html = &state.blocks[html_index];
        assert_eq!(html.kind, DisplayKind::Source(SourceKind::Html));
        assert!(html.editable);
        let layout = &state.cache.get(&html.key).unwrap().layout;
        assert_eq!(layout.preview_text, "Hello world");
        assert!(layout.preview_h > 0.0);
    }

    // 源码框内输入/换行直接改模型，未编辑 Tail 原字节保留。
    click_block(&mut harness, "x^2");
    harness.key(Key::End);
    harness.settle();
    harness.type_text("\n+ 1");
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "$$\nx^2 + y^2\n+ 1\n$$\n\n<div><b>Hello</b> world</div>\n\nTail\n"
    );
    harness.key(Key::Backspace);
    harness.settle();
    assert!(harness.app.editor.starts_with("$$\nx^2 + y^2\n+ \n$$\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(harness.app.editor.starts_with("$$\nx^2 + y^2\n+ 1\n$$\n"));

    click_block(&mut harness, "Hello");
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("<div><b>Hello</b> world</div>!\n\nTail\n")
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn editing_page_outline_jumps_to_model_heading() {
    let markdown = "# One\n\nBody one.\n\n## Two\n\nBody two.\n\n### Three\n\nBody three.\n";
    let (mut harness, root) = open_document("w4-outline", markdown);
    unlock(&mut harness);
    harness.app.outline_open = true;
    harness.settle();
    let labels: Vec<String> = harness
        .all(Role::Label)
        .iter()
        .filter_map(|node| node.name().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|label| label == "Two"),
        "outline lists model headings: {labels:?}"
    );
    let target_index = 2;
    harness.app.outline_target = Some(target_index);
    harness.settle();
    let state = &harness.app.rich_editor;
    let heading = state
        .blocks
        .iter()
        .find(|block| block.kind == DisplayKind::Heading(3))
        .expect("third heading display block");
    let caret = &state.editor.as_ref().unwrap().selection.caret;
    assert_eq!(caret.block, heading.id);
    assert_eq!(caret.path, heading.path);
    assert_eq!(harness.app.outline_active, Some(target_index));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn inline_math_and_image_context_menu_edit_panels() {
    let markdown = "Use $x^2$ and ![alt](pic.png) here.\n";
    let (mut harness, root) = open_document("w4-inline-edit", markdown);
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "Use");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-inline-math-edit"));
    harness.get(Role::MenuItem, tr("richtext-image-edit"));
    harness.click(Role::MenuItem, tr("richtext-inline-math-edit"));
    harness.settle();
    assert_eq!(harness.all(Role::TextInput).len(), 1);
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("a+b");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "Use $a+b$ and ![alt](pic.png) here.\n");
    assert!(harness.all(Role::TextInput).is_empty());

    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-image-edit"));
    harness.settle();
    let inputs = harness.all(Role::TextInput);
    assert_eq!(inputs.len(), 3, "image panel has url + alt + title inputs");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("new.png");
    harness.settle();
    let inputs = harness.all(Role::TextInput);
    harness.click_at(inputs[1].center());
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("new alt");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "Use $a+b$ and ![new alt](new.png) here.\n"
    );
    assert!(harness.all(Role::TextInput).is_empty());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(harness.app.editor.contains("![alt](pic.png)"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn inline_objects_render_as_chips_break_wraps_and_frontmatter_preserved() {
    let markdown = "Use $x^2$ and ![alt](pic.png) here.\n\nline  \nbreak\n";
    let (mut harness, root) = open_document("w4-inline", markdown);
    unlock(&mut harness);
    let state = &harness.app.rich_editor;
    let first = &state.blocks[0];
    assert!(first.runs.iter().any(|run| {
        matches!(
            run.marks.inline,
            Some(InlineObject::Math(ref tex)) if tex == "x^2"
        )
    }));
    assert!(
        first
            .runs
            .iter()
            .any(|run| { matches!(run.marks.inline, Some(InlineObject::Image { .. })) })
    );
    let second = &state.blocks[1];
    let layout = &state.cache.get(&second.key).unwrap().layout;
    assert_eq!(layout.lines.len(), 2, "hard break wraps into two lines");
    assert!(
        layout
            .spans
            .iter()
            .any(|span| span.object.as_ref().is_some_and(InlineObject::is_break))
    );
    // 文本编辑保留行内对象原文与语义，导出不丢公式/图片/硬换行。
    click_block(&mut harness, "Use");
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .starts_with("Use $x^2$ and ![alt](pic.png) here.!\n\nline  \nbreak\n")
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);
    let _ = std::fs::remove_dir_all(&root);

    // frontmatter/脚注定义/引用定义保持原字节；正文编辑不触达它们。
    let rich = "---\ntitle: T\n---\n\nText[^1] and [ref]\n\n[^1]: Note\n\n[ref]: https://e.test\n";
    let (mut harness, root) = open_document("w4-preserve", rich);
    unlock(&mut harness);
    click_block(&mut harness, "Text");
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(harness.app.editor.starts_with("---\ntitle: T\n---\n\n"));
    assert!(harness.app.editor.contains("Text[^1] and [ref]"));
    assert!(
        harness
            .app
            .editor
            .ends_with("\n\n[^1]: Note\n\n[ref]: https://e.test\n")
    );
    let _ = std::fs::remove_dir_all(&root);
}
