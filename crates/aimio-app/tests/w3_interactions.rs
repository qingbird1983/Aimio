//! W3 交互布局测试：表格悬停复制 TSV 与成功态反馈。

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use cpui_test::{Harness, Role, Setup};

mod common;

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-w3-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

#[test]
fn hovering_table_copies_tsv_and_shows_success_feedback() {
    let markdown = "| 名称 | 值 |\n| --- | --- |\n| 甲 | 1 |\n| 乙 | 2 |\n";
    let (root, file) = write_doc("table-copy", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    let copy = aimio_i18n::t!("preview-table-copy");
    let copied = aimio_i18n::t!("preview-table-copied");
    // 未悬停时不显示复制按钮。
    assert!(harness.find(Role::Button, copy).is_none());

    let header = harness.get(Role::Label, "名称").rect();
    harness.move_to((header.x + header.w / 2.0, header.y + header.h / 2.0));
    harness.frame();
    harness.get(Role::Button, copy);

    let frame = harness.click(Role::Button, copy);
    assert_eq!(
        frame.clipboard.as_deref(),
        Some("名称\t值\n甲\t1\n乙\t2"),
        "table copy is header + data TSV"
    );
    harness.frame();
    assert!(harness.find(Role::Button, copied).is_some());
    assert!(harness.find(Role::Button, copy).is_none());
    // 1500ms 后恢复「复制表格」。
    harness.advance(Duration::from_millis(1600));
    harness.settle();
    assert!(harness.find(Role::Button, copy).is_some());
    assert!(harness.find(Role::Button, copied).is_none());
    let _ = fs::remove_dir_all(&root);
}
