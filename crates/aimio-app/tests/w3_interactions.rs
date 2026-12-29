//! 表格悬停复制在预览模式隐藏（编辑页复制与成功态反馈见 richtext 测试）。

use std::fs;
use std::path::PathBuf;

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
fn preview_hides_table_copy_button() {
    let markdown = "| 名称 | 值 |\n| --- | --- |\n| 甲 | 1 |\n| 乙 | 2 |\n";
    let (root, file) = write_doc("table-copy", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    let copy = aimio_i18n::t!("preview-table-copy");
    let copied = aimio_i18n::t!("preview-table-copied");
    assert!(harness.find(Role::Button, copy).is_none());

    let header = harness.get(Role::Label, "名称").rect();
    harness.move_to((header.x + header.w / 2.0, header.y + header.h / 2.0));
    harness.settle();
    // 预览模式悬停也不显示复制按钮/成功态反馈。
    assert!(harness.find(Role::Button, copy).is_none());
    assert!(harness.find(Role::Button, copied).is_none());
    let _ = fs::remove_dir_all(&root);
}
