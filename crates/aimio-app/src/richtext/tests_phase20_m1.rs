//! Phase-20 M1 Harness 回归：编辑页输入辅助（行内定界符转换/自动配对/智能标点/开关/排除域）。

use std::time::Duration;

use cpui::{Key, Shortcut};
use cpui_test::Harness;

use super::{editor_rect, open_document, paragraph_screen_point, unlock};
use crate::app::App;

fn click_block_end(harness: &mut Harness<App>, needle: &str) {
    let (x, y) = paragraph_screen_point(harness, needle);
    harness.advance(Duration::from_millis(600));
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
}

fn type_chars(harness: &mut Harness<App>, text: &str) {
    for ch in text.chars() {
        harness.type_text(&ch.to_string());
    }
    harness.settle();
}

fn top_text(harness: &Harness<App>, top: usize) -> String {
    harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich editor")
        .doc
        .blocks
        .get(top)
        .map(|block| block.text.text.clone())
        .unwrap_or_default()
}

#[test]
fn input_assist_converts_pairs_and_respects_switch() {
    let (mut harness, root) = open_document("phase20-m1", "你好\n");
    unlock(&mut harness);
    click_block_end(&mut harness, "你好");
    // 定界符自动转换：`**粗**` 一步成为加粗文本，不残留定界符。
    type_chars(&mut harness, "**粗**");
    assert_eq!(top_text(&harness, 0), "你好粗", "bold conversion");
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("editor")
            .doc
            .blocks[0]
            .text
            .marks_at("你好".len())
            .bold,
        "bold mark applied"
    );
    // 自动配对：`(` 补 `)` 光标居中，后续字符落在括号内。
    type_chars(&mut harness, "(x");
    assert_eq!(top_text(&harness, 0), "你好粗(x)", "paired typing");
    // 智能标点：行尾 `a--` → `a—`。
    harness.key(Key::End);
    harness.settle();
    type_chars(&mut harness, "a--");
    let text = top_text(&harness, 0);
    assert_eq!(text, "你好粗(x)a—", "smart dash");
    // 撤销：智能标点独立分组（End 移动断开），再撤一次回到整段输入之前；
    // 规则与键入同组，不残留字面定界符。
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(top_text(&harness, 0), "你好粗(x)", "undo smart dash");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(top_text(&harness, 0), "你好", "grouped undo");

    // 关闭开关：同一路径退回普通键入（不配对、不转换）。
    harness.app.config.input_assist = false;
    harness.settle();
    click_block_end(&mut harness, "你好");
    type_chars(&mut harness, "**x**");
    assert!(
        top_text(&harness, 0).ends_with("**x**"),
        "switch off keeps literal: {:?}",
        top_text(&harness, 0)
    );
    type_chars(&mut harness, "(");
    assert!(
        top_text(&harness, 0).ends_with("**x**("),
        "switch off disables pairing: {:?}",
        top_text(&harness, 0)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn input_assist_exits_format_and_skips_closer() {
    let (mut harness, root) = open_document("phase20-m1-exit", "你好\n");
    unlock(&mut harness);
    click_block_end(&mut harness, "你好");
    type_chars(&mut harness, "**粗**");
    assert_eq!(top_text(&harness, 0), "你好粗");
    // 转换后退出格式：后续普通键入不再继承粗体。
    type_chars(&mut harness, "普通");
    assert_eq!(top_text(&harness, 0), "你好粗普通");
    let plain_at = "你好粗".len();
    assert!(
        !harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("editor")
            .doc
            .blocks[0]
            .text
            .marks_at(plain_at)
            .bold,
        "plain text after conversion"
    );
    // 可再次用定界符进入格式并再次退出。
    type_chars(&mut harness, "**再粗**");
    let bold_at = "你好粗普通".len();
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("editor")
            .doc
            .blocks[0]
            .text
            .marks_at(bold_at)
            .bold,
        "re-entered bold with delimiters"
    );
    type_chars(&mut harness, "尾");
    assert_eq!(top_text(&harness, 0), "你好粗普通再粗尾");
    assert!(
        !harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("editor")
            .doc
            .blocks[0]
            .text
            .marks_at("你好粗普通再粗".len())
            .bold,
        "exited bold again"
    );
    // 配对后键入闭字符跳过：不产生重复括号，退出后可继续普通输入。
    type_chars(&mut harness, "(x");
    assert_eq!(top_text(&harness, 0), "你好粗普通再粗尾(x)");
    type_chars(&mut harness, ")");
    assert_eq!(
        top_text(&harness, 0),
        "你好粗普通再粗尾(x)",
        "closer skipped"
    );
    type_chars(&mut harness, "y");
    assert_eq!(top_text(&harness, 0), "你好粗普通再粗尾(x)y");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn input_assist_tab_out_and_smart_rollback_with_real_keys() {
    let (mut harness, root) = open_document("phase20-m1-tab", "ab\n");
    unlock(&mut harness);
    click_block_end(&mut harness, "ab");
    type_chars(&mut harness, "(x");
    assert_eq!(top_text(&harness, 0), "ab(x)");
    harness.key(Key::Tab);
    harness.settle();
    type_chars(&mut harness, "y");
    assert_eq!(top_text(&harness, 0), "ab(x)y", "tab exits active pair");
    harness.key(Key::End);
    harness.settle();
    type_chars(&mut harness, " 好**粗**");
    assert_eq!(top_text(&harness, 0), "ab(x)y 好粗");
    harness.key(Key::Backspace);
    harness.settle();
    assert_eq!(
        top_text(&harness, 0),
        "ab(x)y 好**粗**",
        "backspace rolls converted literal back"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn input_assist_skips_code_blocks_and_source_boxes() {
    // 代码块：不做定界符转换与智能标点，仍保留括号配对。
    let (mut harness, root) = open_document("phase20-code", "```rust\nlet x = 1;\n```\n");
    unlock(&mut harness);
    click_block_end(&mut harness, "let x = 1;");
    type_chars(&mut harness, "**a**");
    let code = top_text(&harness, 0);
    assert!(code.ends_with("**a**"), "code keeps literal: {code:?}");
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("editor")
            .doc
            .blocks[0]
            .text
            .runs
            .iter()
            .all(|run| run.marks.is_plain()),
        "code must not gain text marks"
    );
    type_chars(&mut harness, "(");
    assert!(top_text(&harness, 0).ends_with("**a**()"));
    harness.key(Key::End);
    harness.settle();
    type_chars(&mut harness, "--");
    assert!(
        top_text(&harness, 0).ends_with("**a**()--"),
        "code keeps literal dashes: {:?}",
        top_text(&harness, 0)
    );
    let _ = std::fs::remove_dir_all(&root);

    // 公式源码卡输入直写 TextDoc，不参与编辑页输入辅助（字面 `--` 不被改写）。
    let (mut harness, root) = open_document("phase20-src", "$$\nE = mc^2\n$$\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    harness.app.display.expand(block_id);
    harness.settle();
    let point = {
        let origin = editor_rect(&harness);
        let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
        let block = &laid.blocks[0];
        let line = block
            .lines
            .iter()
            .find(|line| line.source_card && block.text[line.range.clone()].contains("E = mc^2"))
            .expect("source card line");
        (
            origin.x + line.left + 4.0,
            origin.y + laid.tops[0] + line.top + line.line_h * 0.5,
        )
    };
    harness.click_at(point);
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    type_chars(&mut harness, "--");
    assert_eq!(
        harness.app.text.text(),
        "$$\nE = mc^2--\n$$\n",
        "formula source card keeps literal dashes"
    );
    let _ = std::fs::remove_dir_all(&root);
}
