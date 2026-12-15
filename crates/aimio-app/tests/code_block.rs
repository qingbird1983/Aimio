//! 代码块交互布局测试（W1）：语言标签 / 行号 / 悬停复制 / 折行↔横滚按块记忆。

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use cpui_test::{Harness, Role, Setup};

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-code-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

#[test]
fn multi_line_code_block_has_label_line_numbers_and_copy_action() {
    let markdown = "# Code\n\n```rust\nfn main() {\n    let x = 1;\n}\n```\n";
    let (root, file) = write_doc("multi", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1200, 800),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    harness.settle();

    assert!(
        harness.find(Role::Label, "Rust").is_some(),
        "language label"
    );
    for number in ["1", "2", "3"] {
        assert!(
            harness.find(Role::Label, number).is_some(),
            "line number {number}"
        );
    }

    let copy = cpui::t!("CodeCopy").to_string();
    let copied = cpui::t!("CodeCopied").to_string();
    assert!(
        harness.find(Role::Button, copy.as_str()).is_none(),
        "copy is revealed on hover"
    );

    // 悬停标题栏：复制按钮出现在右侧。
    let header = harness.get(Role::Label, "Rust").rect();
    harness.move_to((header.x + 4., header.y + header.h / 2.));
    let copy_button = harness.get(Role::Button, copy.as_str()).rect();
    assert!(copy_button.x > header.x, "copy button sits at the right");

    let frame = harness.click(Role::Button, copy.as_str());
    assert_eq!(
        frame.clipboard.as_deref(),
        Some("fn main() {\n    let x = 1;\n}"),
        "copy takes plain code without fences or line numbers"
    );
    harness.frame();
    assert!(
        harness.find(Role::Button, copied.as_str()).is_some(),
        "copied state shows a check"
    );
    harness.advance(Duration::from_millis(1300));
    assert!(
        harness.find(Role::Button, copy.as_str()).is_some(),
        "copy label returns after the feedback window"
    );
    assert!(harness.find(Role::Button, copied.as_str()).is_none());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn single_line_code_block_hides_line_numbers() {
    let markdown = "# H\n\n```javascript\nlet x = 1;\n```\n";
    let (root, file) = write_doc("single", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1200, 800),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    harness.settle();

    assert!(harness.find(Role::Label, "JavaScript").is_some());
    assert!(harness.find(Role::Label, "let x = 1;").is_some());
    assert!(
        harness.find(Role::Label, "1").is_none(),
        "single-line block shows no gutter"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn wrap_toggle_is_per_block_and_survives_frames() {
    let line_a = format!("let a = \"{}\";", "aaaaaaaaaa ".repeat(24).trim_end());
    let line_b = format!("let b = \"{}\";", "bbbbbbbbbb ".repeat(24).trim_end());
    let markdown = format!("# Code\n\n```rust\n{line_a}\n```\n\n```rust\n{line_b}\n```\n");
    let (root, file) = write_doc("wrap", &markdown);
    let mut harness = Harness::with(
        Setup::new().size(1200, 800),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    harness.settle();

    let scroll_label = cpui::t!("CodeScroll").to_string();
    let wrap_label = cpui::t!("CodeWrap").to_string();
    assert_eq!(
        harness
            .all(Role::Button)
            .iter()
            .filter(|element| element.name() == Some(scroll_label.as_str()))
            .count(),
        2,
        "both blocks default to soft wrap"
    );
    let wrapped_a = harness.get(Role::Label, &line_a).rect();
    let wrapped_b = harness.get(Role::Label, &line_b).rect();
    assert!(
        wrapped_a.h > 44.,
        "default wraps within the column: {wrapped_a:?}"
    );
    assert!(wrapped_b.h > 44., "second block also wraps: {wrapped_b:?}");

    // 切换第一块到横向滚动（按 y 取上方那个按钮）。
    let toggle = harness
        .all(Role::Button)
        .into_iter()
        .filter(|element| element.name() == Some(scroll_label.as_str()))
        .min_by(|a, b| a.rect().y.total_cmp(&b.rect().y))
        .expect("scroll toggle")
        .center();
    harness.click_at(toggle);
    harness.settle();
    let scroll_buttons = harness
        .all(Role::Button)
        .into_iter()
        .filter(|element| element.name() == Some(scroll_label.as_str()))
        .count();
    let wrap_buttons = harness
        .all(Role::Button)
        .into_iter()
        .filter(|element| element.name() == Some(wrap_label.as_str()))
        .count();
    assert_eq!(
        (scroll_buttons, wrap_buttons),
        (1, 1),
        "only block A toggles"
    );

    let single_a = harness.get(Role::Label, &line_a).rect();
    let still_wrapped_b = harness.get(Role::Label, &line_b).rect();
    assert!(
        single_a.h <= 30.,
        "horizontal mode keeps the long line on one row: {single_a:?}"
    );
    assert!(
        still_wrapped_b.h > 44.,
        "block B keeps its own wrap state: {still_wrapped_b:?}"
    );

    // 多帧后状态仍在（会话内按块记忆）。
    harness.frame();
    harness.frame();
    assert!(harness.find(Role::Button, wrap_label.as_str()).is_some());
    assert!(
        harness.get(Role::Label, &line_a).rect().h <= 30.,
        "horizontal mode persists across frames"
    );

    // 切回软折行。
    harness.click(Role::Button, wrap_label.as_str());
    harness.settle();
    assert!(
        harness.get(Role::Label, &line_a).rect().h > 44.,
        "toggling back restores wrapping"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn unknown_language_falls_back_to_plain_text_with_raw_label() {
    let markdown = "```brainfuck\n+++[>+<-]\n```\n";
    let (root, file) = write_doc("unknown", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1100, 700),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    harness.settle();

    assert!(harness.find(Role::Label, "brainfuck").is_some());
    assert!(harness.find(Role::Label, "+++[>+<-]").is_some());
    let _ = fs::remove_dir_all(&root);
}
