//! Phase-11 W1 Harness 行为测试：结构编辑路由、块转换/插入/右键菜单、输入规则、
//! pending marks/跨叶格式、链接面板升级、失败 toast 与快捷键门控。

use aimio_i18n::tr;
use aimio_richtext::BlockKind;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::{App, Layout};

fn click_block(harness: &mut Harness<App>, needle: &str) -> (f32, f32) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    (x, y)
}

fn shift_key(harness: &mut Harness<App>, key: Key) {
    harness.shortcut(Shortcut::new(key).shift());
    harness.settle();
}

#[test]
fn structural_enter_tab_and_backspace_route_through_flow_rules() {
    // 列表项段尾回车续项 → 新项文本；Tab 缩进为嵌套项，Shift+Tab 退回。
    let (mut harness, root) = open_document("w1-list", "- alpha\n- beta\n- gamma\n");
    unlock(&mut harness);
    click_block(&mut harness, "alpha");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.type_text("delta");
    harness.settle();
    assert_eq!(harness.app.editor, "- alpha\n- delta\n- beta\n- gamma\n");
    harness.key(Key::Tab);
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "- alpha\n\n  - delta\n- beta\n- gamma\n"
    );
    shift_key(&mut harness, Key::Tab);
    harness.settle();
    assert_eq!(harness.app.editor, "- alpha\n- delta\n- beta\n- gamma\n");
    // 顶层首项段首退格退出列表；非首项并入前项。
    click_block(&mut harness, "delta");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Backspace);
    harness.settle();
    assert_eq!(harness.app.editor, "- alphadelta\n- beta\n- gamma\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "- alpha\n- delta\n- beta\n- gamma\n");
    let _ = std::fs::remove_dir_all(&root);

    // 代码块 Enter 继承当前行缩进，Tab/Shift+Tab 单行缩进与反缩进。
    let (mut harness, root) = open_document("w1-code", "```rust\n  let a;\n```\n");
    unlock(&mut harness);
    click_block(&mut harness, "let a");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.type_text("let b;");
    harness.settle();
    assert_eq!(harness.app.editor, "```rust\n  let a;\n  let b;\n```\n");
    click_block(&mut harness, "let a");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Tab);
    harness.settle();
    assert_eq!(harness.app.editor, "```rust\n      let a;\n  let b;\n```\n");
    shift_key(&mut harness, Key::Tab);
    harness.settle();
    assert_eq!(harness.app.editor, "```rust\n  let a;\n  let b;\n```\n");
    let _ = std::fs::remove_dir_all(&root);

    // 表格单元格 Shift+Enter 硬换行（导出生 `<br>`）。
    let (mut harness, root) = open_document("w1-break", "ab\n\nTail\n");
    unlock(&mut harness);
    click_block(&mut harness, "ab");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Left);
    harness.settle();
    shift_key(&mut harness, Key::Enter);
    harness.settle();
    assert_eq!(harness.app.editor, "a  \nb\n\nTail\n");
    let state = &harness.app.rich_editor;
    let first = &state.blocks[0];
    let layout = &state.cache.get(&first.key).expect("layout").layout;
    assert_eq!(layout.lines.len(), 2, "hard break wraps into two lines");
    assert!(state.ys[1] >= state.ys[0] + layout.height - 0.01);
    let _ = std::fs::remove_dir_all(&root);

    let (mut harness, root) =
        open_document("w1-cell-break", "| a | b |\n| --- | --- |\n| xy | z |\n");
    unlock(&mut harness);
    click_block(&mut harness, "xy");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Right);
    harness.settle();
    shift_key(&mut harness, Key::Enter);
    harness.settle();
    assert!(
        harness.app.editor.contains("| x<br>y | z |"),
        "editor={:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);

    // 引用内段落回车续段仍留在容器内（子块数增加）。
    let (mut harness, root) = open_document("w1-quote", "> first\n\nTail\n");
    unlock(&mut harness);
    click_block(&mut harness, "first");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.type_text("second");
    harness.settle();
    assert!(harness.app.editor.contains("> first"));
    assert!(harness.app.editor.contains("second"));
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn block_rules_trigger_for_half_full_width_and_two_step_undo() {
    let (mut harness, root) = open_document("w1-rule-heading", "hello\n");
    unlock(&mut harness);
    click_block(&mut harness, "hello");
    harness.key(Key::Home);
    harness.settle();
    harness.type_text("# ");
    harness.settle();
    assert_eq!(harness.app.editor, "# hello\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        let block = &editor.doc.blocks[0];
        assert!(matches!(block.kind, BlockKind::Paragraph));
        assert_eq!(block.text.text, "# hello");
    }
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "hello\n");

    // 全角标记同样触发，且清理 marker 后不残留全角字符。
    click_block(&mut harness, "hello");
    harness.key(Key::Home);
    harness.settle();
    harness.type_text("＃ ");
    harness.settle();
    assert_eq!(harness.app.editor, "# hello\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "hello\n");

    // 任务/有序/引用/无序规则（逐个撤销回到原文）。
    for (marker, expected) in [
        ("- ", "- hello\n"),
        ("1. ", "1. hello\n"),
        ("- [ ] ", "- [ ] hello\n"),
        ("> ", "> hello\n"),
    ] {
        click_block(&mut harness, "hello");
        harness.key(Key::Home);
        harness.settle();
        harness.type_text(marker);
        harness.settle();
        assert_eq!(harness.app.editor, expected, "marker {marker:?}");
        harness.shortcut(Shortcut::command('z'));
        harness.settle();
        {
            let editor = harness.app.rich_editor.editor.as_ref().unwrap();
            assert!(matches!(editor.doc.blocks[0].kind, BlockKind::Paragraph));
            assert_eq!(editor.doc.blocks[0].text.text, format!("{marker}hello"));
        }
        harness.shortcut(Shortcut::command('z'));
        harness.settle();
        assert_eq!(harness.app.editor, "hello\n", "marker {marker:?} undo");
    }

    // 非触发上下文：标题、代码块、列表项、表格单元格都不误触发。
    let (mut harness, root2) = open_document("w1-rule-ctx", "## heading\n");
    unlock(&mut harness);
    click_block(&mut harness, "heading");
    harness.key(Key::Home);
    harness.settle();
    harness.type_text("- ");
    harness.settle();
    assert_eq!(harness.app.editor, "## \\- heading\n");
    let _ = std::fs::remove_dir_all(&root2);
    let (mut harness, root2) = open_document("w1-rule-code", "```\ncode\n```\n");
    unlock(&mut harness);
    click_block(&mut harness, "code");
    harness.key(Key::Home);
    harness.settle();
    harness.type_text("# ");
    harness.settle();
    assert_eq!(harness.app.editor, "```\n# code\n```\n");
    let _ = std::fs::remove_dir_all(&root2);
    let (mut harness, root2) = open_document("w1-rule-table", "| A |\n| --- |\n| x |\n");
    unlock(&mut harness);
    click_block(&mut harness, "x");
    harness.key(Key::Home);
    harness.settle();
    harness.type_text("- ");
    harness.settle();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        let BlockKind::Table { rows, .. } = &editor.doc.blocks[0].kind else {
            panic!("table expected");
        };
        assert_eq!(rows[0][0].text, "- x");
    }
    let _ = std::fs::remove_dir_all(&root2);

    // Enter 规则：围栏语言行 → 代码块；第二次撤销退打字、第一次退转换。
    let (mut harness, root2) = open_document("w1-rule-fence", "intro\n");
    unlock(&mut harness);
    click_block(&mut harness, "intro");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.type_text("```rust");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        assert!(matches!(
            editor.doc.blocks[1].kind,
            BlockKind::CodeBlock { lang: Some(ref lang) } if lang == "rust"
        ));
    }
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        assert!(matches!(editor.doc.blocks[1].kind, BlockKind::Paragraph));
        assert_eq!(editor.doc.blocks[1].text.text, "```rust");
    }
    let _ = std::fs::remove_dir_all(&root2);
    let _ = std::fs::remove_dir_all(&root);

    // 分隔线 Enter 规则：非首块 `---` 转分隔线并保留新段。
    let (mut harness, root2) = open_document("w1-rule-hr2", "intro\n");
    unlock(&mut harness);
    click_block(&mut harness, "intro");
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.type_text("---");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        assert!(
            editor
                .doc
                .blocks
                .iter()
                .any(|block| matches!(block.kind, BlockKind::ThematicBreak)),
            "editor={:?}",
            harness.app.editor
        );
    }
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        assert!(editor
            .doc
            .blocks
            .iter()
            .any(|block| matches!(block.kind, BlockKind::Paragraph) && block.text.text == "---"));
    }
    let _ = std::fs::remove_dir_all(&root2);
}

#[test]
fn pending_marks_lifecycle_ime_and_cross_leaf_format() {
    let (mut harness, root) = open_document("w1-pending", "hello world\n");
    unlock(&mut harness);
    click_block(&mut harness, "hello");
    harness.key(Key::End);
    harness.settle();
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .as_ref()
            .is_some_and(|marks| marks.bold)
    );
    harness.type_text("bold");
    harness.settle();
    assert_eq!(harness.app.editor, "hello world**bold**\n");
    // 撤销清 pending。
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "hello world\n");
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .is_none()
    );

    // 删除保持 pending：退格删掉字符后接着输入仍带粗体。
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    harness.type_text("x");
    harness.settle();
    assert_eq!(harness.app.editor, "hello world**x**\n");
    harness.key(Key::Backspace);
    harness.settle();
    assert_eq!(harness.app.editor, "hello world\n");
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .as_ref()
            .is_some_and(|marks| marks.bold)
    );
    harness.type_text("y");
    harness.settle();
    assert_eq!(harness.app.editor, "hello world**y**\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "hello world\n");

    // 方向键清 pending；IME 提交同样使用 pending 样式。
    click_block(&mut harness, "hello");
    harness.key(Key::End);
    harness.settle();
    harness.shortcut(Shortcut::command('i'));
    harness.settle();
    harness.key(Key::Left);
    harness.settle();
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .is_none()
    );
    harness.key(Key::End);
    harness.settle();
    harness.shortcut(Shortcut::command('i'));
    harness.settle();
    harness.compose("zhong");
    harness.type_text("中");
    harness.settle();
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        let block = editor
            .doc
            .blocks
            .iter()
            .find(|block| block.text.text.contains('中'))
            .expect("committed IME text");
        let offset = block.text.text.find('中').unwrap();
        assert!(
            block.text.marks_at(offset).italic,
            "IME commit carries pending italic"
        );
    }
    // 点击清 pending。
    click_block(&mut harness, "hello");
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .is_none()
    );
    // Esc 清 pending。
    harness.key(Key::End);
    harness.settle();
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .is_some()
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&root);

    // 右键菜单格式项在空选区下同样置 pending（菜单关闭后焦点归还编辑页）。
    let (mut harness, root) = open_document("w1-menu-pending", "hello\n");
    unlock(&mut harness);
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "hello");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("settings-editor-selection-bold"));
    harness.settle();
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .as_ref()
            .is_some_and(|marks| marks.bold)
    );
    harness.type_text("x");
    harness.settle();
    assert!(harness.app.editor.contains("x") && harness.app.editor.contains("**x**"));
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .is_some()
    );
    // 切布局立即清 pending（不等下一帧）。
    harness.shortcut(Shortcut::command('1'));
    assert_eq!(harness.app.layout, Layout::Source);
    assert!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .pending_marks
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&root);

    // 跨叶格式：Ctrl+A 跨段落加粗/取消一步撤销。
    let (mut harness, root) = open_document("w1-cross", "one\n\ntwo\n");
    unlock(&mut harness);
    click_block(&mut harness, "one");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    assert_eq!(harness.app.editor, "**one**\n\n**two**\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "one\n\ntwo\n");
    let _ = std::fs::remove_dir_all(&root);

    // 仅代码块选区格式失败 → toast 且文档不变。
    let (mut harness, root) = open_document("w1-format-fail", "```\ncode\n```\n");
    unlock(&mut harness);
    click_block(&mut harness, "code");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.shortcut(Shortcut::command('b'));
    harness.settle();
    assert_eq!(harness.app.editor, "```\ncode\n```\n");
    harness.get(Role::Status, tr("richtext-edit-unsupported"));
    let _ = std::fs::remove_dir_all(&root);
}
