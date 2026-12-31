use std::time::{Duration, Instant};

use super::*;

#[test]
fn long_document_loads_async_and_shows_prefix_before_full_parse() {
    let dir = std::env::temp_dir().join(format!(
        "aimio-async-open-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("long.md");
    let mut text = String::from("# Long\n\n");
    let mut index = 0usize;
    while text.len() < 160 * 1024 {
        index += 1;
        text.push_str(&format!(
            "## Section {index}\n\nParagraph {index} with **bold** and `code`.\n\n"
        ));
    }
    std::fs::write(&path, &text).unwrap();

    let mut app = crate::boot::offscreen("empty", None, None, false);
    let started = Instant::now();
    app.open_document(path.clone());
    assert!(
        matches!(app.document, Document::Loading { .. }),
        "open action frame must not read the file synchronously"
    );
    assert!(app.source.is_empty());
    assert!(
        started.elapsed() < Duration::from_millis(100),
        "opening a long document returns immediately"
    );

    let deadline = Instant::now() + Duration::from_secs(30);
    while matches!(app.document, Document::Loading { .. }) {
        app.poll_document_load();
        assert!(Instant::now() < deadline, "async document load timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(matches!(app.document, Document::Loaded { .. }));
    assert_eq!(app.text.text().len(), text.len());

    // 首屏前缀先回填，整篇解析随后完成并替换（规范 12 / Q-211）。
    let mut prefix_blocks = None;
    while prefix_blocks.is_none() {
        app.poll_parse();
        if let Some(rich) = app.rich_editor.editor.as_ref().map(|e| &e.doc) {
            prefix_blocks = Some(rich.blocks.len());
        }
        assert!(Instant::now() < deadline, "prefix parse timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    let prefix_blocks = prefix_blocks.expect("prefix rich");
    while !app.units_ready {
        app.poll_parse();
        assert!(Instant::now() < deadline, "full parse timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    let full_blocks = app
        .rich_editor
        .editor
        .as_ref()
        .expect("full rich")
        .doc
        .blocks
        .len();
    assert!(
        full_blocks > prefix_blocks,
        "full parse replaces the prefix ({prefix_blocks} -> {full_blocks})"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dead_load_thread_lands_in_failed_instead_of_a_stuck_skeleton() {
    // 审计 35·9:读盘线程意外死亡(通道断开)时页面不能永久骨架、同路径重载入口
    // 也不该被 Loading 短路拦住——转读失败态兜底(与正常 IO 错误同口径)。
    let mut app = crate::boot::offscreen("empty", None, None, false);
    let path = std::env::temp_dir().join(format!("aimio-dead-thread-{}.md", std::process::id()));
    app.document_path = Some(path.clone());
    app.document = Document::Loading {
        name: path.display().to_string(),
    };
    let (tx, rx) = std::sync::mpsc::channel::<DocumentLoad>();
    app.load_rx = Some(rx);
    drop(tx); // 线程体 panic 的等价形态:所有 sender 消失

    app.poll_document_load();

    assert!(app.load_rx.is_none(), "the dead channel is released");
    assert!(
        matches!(app.document, Document::Failed { .. }),
        "the skeleton page falls through to the read-failed state"
    );
    assert!(app.units_ready, "the loading indicator must not stay on");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn external_open_hides_sidebar_but_in_app_open_keeps_it() {
    let dir = std::env::temp_dir().join(format!(
        "aimio-external-open-{}-{}",
        std::process::id(),
        "q155"
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let first = dir.join("first.md");
    let second = dir.join("second.md");
    std::fs::write(&first, "# first\n").unwrap();
    std::fs::write(&second, "# second\n").unwrap();

    let mut app = crate::boot::offscreen("empty", None, None, false);
    app.config.opened_file_hides_sidebar = true;
    app.sidebar_open = true;
    app.open_external_file(first.clone());
    assert!(!app.sidebar_open, "external document collapses the sidebar");
    assert_eq!(app.document_path.as_deref(), Some(first.as_path()));
    assert!(
        app.workspaces.is_empty(),
        "external document must not join the library"
    );
    assert!(app.config.workspaces.is_empty());
    // config_file=None 的会话（测试 / 子窗口）把 remember 经共享队列发回根
    // 会话合并写盘（审计 43·30），本地 config.recent 不直接更新。
    assert_eq!(
        app.config.recent.first().map(|item| item.path.clone()),
        None,
        "remember is queued for the root session instead of a local update"
    );
    assert_eq!(app.doc_windows.queue.take_remembers().len(), 1);

    app.sidebar_open = true;
    app.open_document(second.clone());
    assert!(
        app.sidebar_open,
        "in-app open must not collapse the sidebar"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn switching_and_clearing_document_drop_pending_anchor() {
    let dir = std::env::temp_dir().join(format!(
        "aimio-pending-anchor-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.md");
    let b = dir.join("b.md");
    std::fs::write(&a, "# A\n").unwrap();
    std::fs::write(&b, "# B\n").unwrap();
    let mut app = crate::boot::offscreen("empty", None, None, false);
    app.pending_anchor = Some("intro".into());
    app.switch_to(a);
    assert!(
        app.pending_anchor.is_none(),
        "switch_to must drop the previous document's pending anchor"
    );
    app.pending_anchor = Some("intro".into());
    app.clear_document();
    assert!(
        app.pending_anchor.is_none(),
        "clear_document must drop the pending anchor"
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    while matches!(app.document, Document::Loading { .. }) && Instant::now() < deadline {
        app.poll_document_load();
        std::thread::sleep(Duration::from_millis(2));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// 审计 36 Should 20：宫格点击当前已打开文档的早退分支必须清掉 suppress 标记。
#[test]
fn same_document_early_return_clears_suppress_sidebar_sync() {
    let dir = std::env::temp_dir().join(format!(
        "aimio-suppress-sync-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let doc = dir.join("a.md");
    std::fs::write(&doc, "# A\n").unwrap();
    let mut app = crate::boot::offscreen("empty", None, None, false);
    app.document = Document::Loaded {
        name: doc.display().to_string(),
    };
    app.document_path = Some(doc.clone());
    app.suppress_sidebar_sync = true;
    app.open_document(doc);
    assert!(
        !app.suppress_sidebar_sync,
        "same-document early return must clear suppress_sidebar_sync"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 审计 36 Should 8：混合分隔符/`..` 写法的工作区根仍能匹配文档并联动侧栏。
#[test]
fn switch_to_matches_workspace_with_forward_slashes_and_dot_segments() {
    let dir = std::env::temp_dir().join(format!(
        "aimio-normalized-workspace-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let doc = dir.join("a.md");
    std::fs::write(&doc, "# A\n").unwrap();
    let workspace = PathBuf::from(format!(
        "{}/sub/..",
        dir.display().to_string().replace('\\', "/")
    ));
    let mut app = crate::boot::offscreen("empty", None, None, false);
    app.workspaces = vec![workspace.clone()];
    app.library_expanded = true;
    app.suppress_sidebar_sync = false;
    app.switch_to(doc.clone());
    assert_eq!(
        app.active_workspace.as_ref(),
        Some(&workspace),
        "mixed separators and .. must still match the workspace root"
    );
    assert_eq!(
        app.sidebar_selected.as_ref(),
        Some(&doc),
        "sidebar follows the opened document"
    );
    assert!(
        app.expanded.contains(&dir),
        "parent chain expands to the document directory"
    );
    assert!(
        !app.expanded.contains(&dir.parent().unwrap().to_path_buf()),
        "parent chain stops at the matched workspace root"
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    while matches!(app.document, Document::Loading { .. }) && Instant::now() < deadline {
        app.poll_document_load();
        std::thread::sleep(Duration::from_millis(2));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
