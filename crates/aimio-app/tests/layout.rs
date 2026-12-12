//! 侧栏布局锁定(W5):同层图标/文字同列,子级缩进 14/级。
//!
//! 用 cpui-test Harness 的 rect 断言,不靠截图目测——偏离 1px 测试就红。

use std::fs;
use std::path::PathBuf;

use cpui_test::{Harness, Role, Setup};

/// 临时工作区:workspace/a.md、c.md、sub/b.md。
fn workspace() -> PathBuf {
    let root = std::env::temp_dir().join(format!("aimio-layout-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("a.md"), "# A\n").unwrap();
    fs::write(root.join("c.md"), "# C\n").unwrap();
    fs::write(root.join("sub/b.md"), "# B\n").unwrap();
    root
}

#[test]
fn sidebar_rows_align_on_one_column() {
    let root = workspace();
    let name = root.file_name().unwrap().to_string_lossy().into_owned();
    let mut harness = Harness::with(
        Setup::new().size(1440, 900),
        aimio_app::offscreen(
            "document",
            Some(root.join("a.md")),
            Some(root.clone()),
            false,
        ),
    );
    harness.settle();

    // 工作区行、顶层目录、顶层文件:文字同一列。
    // 工作区名在顶栏面包屑也出现一次,取 y 更大(侧栏)的那个。
    let workspace_row = harness
        .all(Role::Label)
        .into_iter()
        .filter(|element| element.name() == Some(name.as_str()))
        .max_by(|a, b| a.rect().y.total_cmp(&b.rect().y))
        .expect("workspace row")
        .rect();
    let top_dir = harness.get(Role::Label, "sub").rect();
    let top_file = harness.get(Role::Label, "c.md").rect();
    assert_eq!(workspace_row.x, top_dir.x, "workspace row and top dir");
    assert_eq!(top_dir.x, top_file.x, "top dir and top file");

    // 展开目录后,子级文件缩进一级(14)。
    harness.click(Role::Label, "sub");
    harness.settle();
    let child = harness.get(Role::Label, "b.md").rect();
    assert_eq!(child.x, top_file.x + 14.0, "child indent");

    let _ = fs::remove_dir_all(&root);
}
