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

    let deadline = Instant::now() + Duration::from_secs(5);
    while matches!(app.document, Document::Loading { .. }) {
        app.poll_document_load();
        assert!(Instant::now() < deadline, "async document load timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(matches!(app.document, Document::Loaded { .. }));
    assert_eq!(app.editor.len(), text.len());

    // 首屏前缀先回填，整篇解析随后完成并替换（规范 12 / Q-211）。
    let mut prefix_blocks = None;
    while prefix_blocks.is_none() {
        app.poll_parse();
        if let Some(rich) = app.source_rich.as_ref() {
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
    let full_blocks = app.source_rich.as_ref().expect("full rich").blocks.len();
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
    assert_eq!(
        app.config.recent.first().map(|item| item.path.clone()),
        Some(first.display().to_string())
    );

    app.sidebar_open = true;
    app.open_document(second.clone());
    assert!(
        app.sidebar_open,
        "in-app open must not collapse the sidebar"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
