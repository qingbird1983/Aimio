//! 键盘 / 输入法 / 文件对话框打桩（standards/07 §7 配方）：
//! 验证应用全局快捷键、输入法组合提交、系统文件对话框结果收割三条链路。

mod common;

use cpui::Shortcut;
use cpui_test::{Harness, Role};

fn editor_value(harness: &Harness<impl cpui::App>) -> String {
    harness
        .only(Role::MultilineTextInput)
        .node
        .value()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn global_shortcut_toggles_the_sidebar() {
    let (fixture, doc) = common::with_doc("shortcut", "# A\n\n正文。\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    harness.get(Role::TreeItem, "资料库");

    harness.shortcut(Shortcut::command(']'));
    harness.settle();
    assert!(
        harness.find(Role::TreeItem, "资料库").is_none(),
        "Ctrl+] collapses the sidebar"
    );
    // 左上导航按钮在侧栏隐藏后仍常显示。
    harness.get(Role::Button, "回到主页");
    harness.get(Role::Button, "后退");
    harness.get(Role::Button, "前进");

    harness.shortcut(Shortcut::command(']'));
    harness.settle();
    harness.get(Role::TreeItem, "资料库");
}

#[test]
fn editor_composes_ime_preedit_and_commits_chinese() {
    let (fixture, doc) = common::with_doc("ime", "# 标题\n\n正文\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1100, 760),
    );
    let editor = harness.only(Role::MultilineTextInput);
    let rect = editor.rect();
    harness.click_at((rect.x + rect.w / 2.0, rect.y + rect.h / 2.0));

    let focused = harness.focused().expect("editor receives focus");
    assert_eq!(focused.node.role(), Role::MultilineTextInput);

    let before = editor_value(&harness);

    // 组合中：无障碍只暴露已提交文本，preedit 不写入编辑器值。
    harness.compose("ni hao");
    assert_eq!(
        editor_value(&harness),
        before,
        "preedit is not committed text"
    );

    harness.type_text("你好");
    let after = editor_value(&harness);
    assert!(
        after.contains("你好") && after.len() > before.len(),
        "committed IME text lands in the editor: {after:?}"
    );
}

#[test]
fn open_file_shortcut_accepts_a_mocked_file_dialog_choice() {
    let (fixture, first) = common::with_doc("dialog", "# First\n");
    let second = fixture.write("second.md", "# Second body\n");
    let mut harness = common::open(
        "document",
        Some(first),
        Some(fixture.root.clone()),
        false,
        (1200, 800),
    );

    let _ = harness.shortcut(Shortcut::command('o'));
    assert_eq!(
        harness.app.dialog_request(),
        Some("open-file"),
        "Ctrl+O asks for an open dialog"
    );
    harness.app.choose_file_dialog(second);
    harness.frame();

    common::wait_until(&mut harness, 3000, "second document loads", |h| {
        h.all(Role::MultilineTextInput).into_iter().any(|element| {
            element
                .node
                .value()
                .is_some_and(|value| value.contains("# Second body"))
        })
    });
}
