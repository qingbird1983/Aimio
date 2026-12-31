//! Phase-13 M3 Harness 回归：块输入规则、跨叶格式与 pending、剪贴板 Markdown/源码框。

use std::time::Duration;

use cpui::{Key, Shortcut};
use cpui_test::Harness;

use super::{editor_rect, open_document, paragraph_screen_point, unlock};
use crate::app::App;

fn shift_key(harness: &mut Harness<App>, key: Key) {
    harness.shortcut(Shortcut::new(key).shift());
    harness.settle();
}

fn click_block_start(harness: &mut Harness<App>, needle: &str) {
    let (x, y) = paragraph_screen_point(harness, needle);
    harness.advance(Duration::from_millis(600));
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Home);
    harness.settle();
}

/// 模拟剪贴板粘贴：文本进 `input.text`，Ctrl+V 触发 `pasted()`。
fn card_line_point(harness: &Harness<App>, needle: &str) -> (f32, f32) {
    let origin = editor_rect(harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    for (bi, block) in laid.blocks.iter().enumerate() {
        if let Some(line) = block
            .lines
            .iter()
            .find(|line| line.source_card && block.text[line.range.clone()].contains(needle))
        {
            return (
                origin.x + line.left + 4.0,
                origin.y + laid.tops[bi] + line.top + line.line_h * 0.5,
            );
        }
    }
    panic!("source card line containing {needle}");
}

fn paste(harness: &mut Harness<App>, text: &str) {
    harness.ctx.input.text.push_str(text);
    harness.ctx.input.push_shortcut(Shortcut::command('v'));
    let _ = harness.frame();
    harness.settle();
}

fn top_kinds(harness: &Harness<App>) -> Vec<String> {
    let editor = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich editor");
    editor
        .doc
        .blocks
        .iter()
        .map(|block| format!("{:?}", block.kind))
        .collect()
}

#[test]
fn block_input_rules_convert_with_marker_cleanup_and_one_step_undo() {
    // 行首前缀规则（空格触发）：标题/引用/无序/有序/任务（含全角）；marker 清理、一步撤销。
    for (typed, expected) in [
        ("# ", "# Alpha\n"),
        ("> ", "> Alpha\n"),
        ("- ", "- Alpha\n"),
        ("1. ", "1. Alpha\n"),
        ("- [ ] ", "- [ ] Alpha\n"),
        ("＃ ", "# Alpha\n"),
    ] {
        let (mut harness, root) = open_document("m3-rule", "Alpha\n");
        unlock(&mut harness);
        click_block_start(&mut harness, "Alpha");
        harness.type_text(typed);
        harness.settle();
        assert_eq!(harness.app.text.text(), expected, "typed {typed:?}");
        // 转换本身一步撤销回普通段落，再撤销输入回到原文。
        harness.shortcut(Shortcut::command('z'));
        harness.settle();
        assert!(
            top_kinds(&harness)[0].contains("Paragraph"),
            "one-step undo restores paragraph for {typed:?}: {:?} editor={:?}",
            top_kinds(&harness),
            harness.app.text.text()
        );
        harness.shortcut(Shortcut::command('z'));
        harness.settle();
        assert_eq!(harness.app.text.text(), "Alpha\n", "second undo {typed:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    // 空隙围栏 + Enter → 代码块（保留语言）。
    let (mut harness, root) = open_document("m3-fence", "Alpha\n");
    unlock(&mut harness);
    click_block_start(&mut harness, "Alpha");
    shift_key(&mut harness, Key::End);
    harness.type_text("```rust");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.text.text().starts_with("```rust\n"),
        "fence enter creates code block: {:?}",
        harness.app.text.text()
    );
    assert!(
        top_kinds(&harness)
            .iter()
            .any(|kind| kind.contains("CodeBlock")),
        "code block kind: {:?}",
        top_kinds(&harness)
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(
        top_kinds(&harness)[0].contains("Paragraph"),
        "undo fence restores paragraph: {:?}",
        top_kinds(&harness)
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "Alpha\n");
    let _ = std::fs::remove_dir_all(&root);

    // `---` + Enter（非首块）：在首段后回车新起一段，输入整段 `---` 后回车 → 分隔线。
    let (mut harness, root) = open_document("m3-break", "First\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "First");
    harness.click_at((x, y));
    harness.settle();
    let dbg_click = format!(
        "{:?}",
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection()
    );
    harness.key(Key::End);
    harness.settle();
    let dbg_end = format!(
        "{:?}",
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection()
    );
    harness.key(Key::Enter);
    harness.settle();
    let dbg_enter = {
        let ed = harness.app.rich_editor.editor.as_ref().unwrap();
        format!(
            "sel={:?} blocks={:?} editor={:?}",
            ed.doc_selection(),
            ed.doc
                .blocks
                .iter()
                .map(|b| format!("{}:{:?}", b.id, b.text.text))
                .collect::<Vec<_>>(),
            ed.source()
        )
    };
    harness.type_text("---");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        top_kinds(&harness)
            .iter()
            .any(|kind| kind.contains("ThematicBreak")),
        "thematic break kind: {:?} editor={:?} click={dbg_click} end={dbg_end} enter={dbg_enter}",
        top_kinds(&harness),
        harness.app.text.text()
    );
    assert!(harness.app.text.text().starts_with("First\n\n---\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert!(
        !top_kinds(&harness)
            .iter()
            .any(|kind| kind.contains("ThematicBreak")),
        "undo break restores paragraph: {:?}",
        top_kinds(&harness)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cross_leaf_format_pending_and_markdown_clipboard() {
    let markdown = "Alpha one.\n\nBeta two.\n";
    let (mut harness, root) = open_document("m3-format", markdown);
    unlock(&mut harness);
    click_block_start(&mut harness, "Alpha");
    shift_key(&mut harness, Key::Down);
    shift_key(&mut harness, Key::End);
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    assert!(
        harness.app.text.text().contains("**Alpha one.**")
            && harness.app.text.text().contains("**Beta two.**"),
        "cross-leaf bold both blocks: {:?}",
        harness.app.text.text()
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // 空选区 pending：加粗后输入文字应被包裹。
    click_block_start(&mut harness, "Alpha");
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    harness.type_text("hi");
    harness.settle();
    assert!(
        harness.app.text.text().contains("**hi**"),
        "pending bold wraps input: {:?}",
        harness.app.text.text()
    );
    // 再撤销干净回到原文。
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    let _ = std::fs::remove_dir_all(&root);

    // 复制带格式选区输出 Markdown（跨块全选）。
    let (mut harness, root) = open_document("m3-copy", "Alpha **bold** one.\n\nTail.\n");
    unlock(&mut harness);
    click_block_start(&mut harness, "Alpha");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    let out = harness.shortcut(Shortcut::command('c'));
    let copied = out.clipboard.expect("copy writes markdown clip");
    assert!(
        copied.contains("**bold**") && copied.contains("Tail"),
        "copied markdown: {copied:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn structured_plain_and_source_box_paste() {
    // 结构化 Markdown 粘贴生成块：一步撤销回原段落。
    let (mut harness, root) = open_document("m3-paste", "Body\n");
    unlock(&mut harness);
    click_block_start(&mut harness, "Body");
    paste(&mut harness, "# Heading\n\n- item one\n");
    let kinds = top_kinds(&harness);
    assert!(
        kinds.iter().any(|kind| kind.contains("Heading")),
        "structured paste heading: {kinds:?} editor={:?}",
        harness.app.text.text()
    );
    assert!(
        kinds.iter().any(|kind| kind.contains("List")),
        "structured paste list: {kinds:?} editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.text.text().contains("- item one"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "Body\n");
    let _ = std::fs::remove_dir_all(&root);

    // 纯文本粘贴保留在段落内（不拆块）。
    let (mut harness, root) = open_document("m3-paste-plain", "Body\n\nTail\n");
    unlock(&mut harness);
    click_block_start(&mut harness, "Body");
    paste(&mut harness, "plain words");
    assert!(
        harness.app.text.text().contains("plain wordsBody")
            || harness.app.text.text().contains("plain words"),
        "plain paste inserts text: {:?}",
        harness.app.text.text()
    );
    assert!(
        !top_kinds(&harness)
            .iter()
            .any(|kind| kind.contains("Heading") || kind.contains("List")),
        "plain paste does not create blocks: {:?}",
        top_kinds(&harness)
    );
    let _ = std::fs::remove_dir_all(&root);

    // 块公式走统一源码卡：卡内粘贴直写 TextDoc（仅替换公式行），其余块不变、一步撤销。
    let markdown = "$$\nE = mc^2\n$$\n\nTail\n";
    let (mut harness, root) = open_document("m3-paste-source", markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    harness.app.display.expand(block_id);
    harness.settle();
    let point = card_line_point(&harness, "E = mc^2");
    harness.click_at(point);
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.shift = true;
    harness.key(Key::Home);
    harness.ctx.input.shift = false;
    harness.settle();
    paste(&mut harness, "E = mc^2 + y");
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "$$\nE = mc^2 + y\n$$\n\nTail\n",
        "source card paste edits formula tex"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    let _ = std::fs::remove_dir_all(&root);

    // HTML 源码卡内粘贴同样走源事务（先展开默认折叠的源码卡）。
    let html = "<p>Hello</p>\n\nTail\n";
    let (mut harness, root) = open_document("m3-paste-html", html);
    unlock(&mut harness);
    super::reveal_source_containing(&mut harness, "<p>Hello");
    let (x, y) = paragraph_screen_point(&harness, "<p>Hello");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    paste(&mut harness, "<b>x</b>");
    assert!(
        harness.app.text.text().starts_with("<p>Hello</p>")
            && harness.app.text.text().contains("<b>x</b>"),
        "html source paste edits raw: {:?}",
        harness.app.text.text()
    );
    assert!(harness.app.text.text().ends_with("\n\nTail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), html);
    let _ = std::fs::remove_dir_all(&root);
}
