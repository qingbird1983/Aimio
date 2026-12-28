//! dir_view 单元测试（目录节点/摘要/轻量根摘要与持久化）。

use super::*;

fn scratch(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "aimio-dirview-{tag}-{}-{nanos}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn summary_has_direct_counts_and_first_doc_without_reading_grandchildren() {
    let base = scratch("summary");
    let root = base.join("ws");
    std::fs::create_dir_all(root.join("sub/deep")).unwrap();
    std::fs::write(root.join("a.md"), "# a").unwrap();
    std::fs::write(root.join("sub/one.md"), "# one").unwrap();
    std::fs::write(root.join("sub/two.md"), "# two").unwrap();
    std::fs::write(root.join("sub/note.txt"), "open format").unwrap();
    std::fs::write(root.join("sub/image.bin"), "unsupported").unwrap();
    std::fs::write(root.join("sub/deep/three.md"), "# three").unwrap();
    let nodes = base.join("data/workspaces");

    let listing = load_dir_listing(Some(&nodes), &root, &root);
    assert_eq!(listing.files.len(), 1);
    assert_eq!(listing.folders.len(), 1);
    let sub = &listing.folders[0];
    assert_eq!(sub.name, "sub");
    assert!(
        !sub.summary_loaded,
        "entering a directory only reads direct entries; child summaries are lazy"
    );
    let summary = load_folder_summary(&root.join("sub"));
    assert_eq!(summary.folder_count, 1, "sub has deep dir");
    assert_eq!(
        summary.file_count, 3,
        "sub has one.md + two.md + note.txt (all open formats; .bin skipped)"
    );
    assert_eq!(summary.by_format, [2, 1, 0, 0], "2 md + 1 txt");
    assert_eq!(summary.by_format[ContentFormat::Md.index()], 2);
    assert_eq!(
        summary.first_doc.as_ref().map(|doc| doc.name.as_str()),
        Some("one.md"),
        "paper front doc only counts .md"
    );

    // 只写入当前目录节点一个文件；子目录/孙目录节点按需生成，不读孙层。
    assert!(node_path(&nodes, &root, &root).exists());
    assert!(!node_path(&nodes, &root, &root.join("sub")).exists());
    assert!(!node_path(&nodes, &root, &root.join("sub/deep")).exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn root_summary_reads_only_root_direct_layer() {
    let base = scratch("root-summary");
    let root = base.join("ws");
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("AGENTS.md"), "# A").unwrap();
    std::fs::write(root.join("sub/deep.md"), "# D").unwrap();
    let summary = read_root_summary(&root);
    assert_eq!(summary.item_count, 2, "one direct folder + one direct doc");
    assert_eq!(summary.docs.len(), 1);
    assert_eq!(summary.docs[0].name, "AGENTS.md");
    assert_eq!(summary.by_format, [1, 0, 0, 0]);
    assert!(!summary.truncated);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn persisted_node_round_trips_and_corrupt_node_falls_back_to_live_read() {
    let base = scratch("roundtrip");
    let root = base.join("ws");
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("note.md"), "# n").unwrap();
    std::fs::write(root.join("docs/guide.md"), "# g").unwrap();
    let nodes = base.join("wsnodes");

    let first = load_dir_listing(Some(&nodes), &root, &root);
    let second = load_dir_listing(Some(&nodes), &root, &root);
    assert_eq!(first, second, "persisted node matches live read");

    let path = node_path(&nodes, &root, &root);
    std::fs::write(&path, "{bad").unwrap();
    let listing = load_dir_listing(Some(&nodes), &root, &root);
    assert!(
        !listing.folders[0].summary_loaded,
        "corrupt node re-read live light listing"
    );
    assert_eq!(
        load_folder_summary(&root.join("docs"))
            .first_doc
            .as_ref()
            .map(|doc| doc.name.as_str()),
        Some("guide.md"),
        "on-demand child summary reads direct docs"
    );
    assert!(path.exists(), "live read rewrites valid node");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn deferred_read_does_not_write_on_the_calling_frame_and_persists_separately() {
    let base = scratch("deferred");
    let root = base.join("ws");
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::write(root.join("note.md"), "# n").unwrap();
    std::fs::write(root.join("docs/guide.md"), "# g").unwrap();
    let nodes = base.join("nodes");

    let (listing, pending) = load_dir_listing_deferred(Some(&nodes), &root, &root);
    assert!(
        !node_path(&nodes, &root, &root).exists(),
        "UI 动作帧读目录不写盘"
    );
    let node = pending.expect("missing node is returned for background persistence");
    persist_dir_node(&nodes, &root, &root, &node);
    assert!(node_path(&nodes, &root, &root).exists());

    let (again, pending_again) = load_dir_listing_deferred(Some(&nodes), &root, &root);
    assert_eq!(listing, again);
    assert!(pending_again.is_none(), "persisted node needs no re-write");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn remove_workspace_nodes_drops_its_tree_and_legacy_snapshot_files() {
    let base = scratch("remove");
    let root = base.join("ws");
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::write(root.join("a/x.md"), "# x").unwrap();
    let nodes = base.join("nodes");
    load_dir_listing(Some(&nodes), &root, &root);
    assert!(node_path(&nodes, &root, &root).exists());

    std::fs::write(nodes.join("ws-legacy.json"), "{}").unwrap();
    cleanup_legacy_workspace_snapshots(&nodes).expect("cleanup");
    assert!(!nodes.join("ws-legacy.json").exists());
    assert!(node_path(&nodes, &root, &root).exists());

    remove_workspace_nodes(&nodes, &root);
    assert!(!node_path(&nodes, &root, &root).exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn deep_tree_reads_only_entered_layer() {
    let base = scratch("deep");
    let root = base.join("ws");
    let mut dir = root.clone();
    std::fs::create_dir_all(&dir).unwrap();
    for level in 0..40 {
        let next = dir.join(format!("d{level}"));
        std::fs::create_dir(&next).unwrap();
        dir = next;
    }
    let nodes = base.join("data/workspaces");

    let _ = load_dir_listing(Some(&nodes), &root, &root);
    assert!(node_path(&nodes, &root, &root).exists());
    assert!(!node_path(&nodes, &root, &root.join("d0")).exists());

    let mut current = root.clone();
    for level in 0..3 {
        let child = current.join(format!("d{level}"));
        let listing = load_dir_listing(Some(&nodes), &root, &child);
        assert_eq!(listing.dir, child);
        assert_eq!(listing.folders.len(), 1);
        assert!(node_path(&nodes, &root, &child).exists());
        let next = child.join(format!("d{}", level + 1));
        assert!(
            !node_path(&nodes, &root, &next).exists(),
            "third layer under {child:?} must stay unread regardless of depth"
        );
        current = child;
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn pruning_gone_children_removes_ghost_node_files() {
    // 审计 35·3:删除目录后只重写父节点会让子目录节点文件残留;重建同名目录
    // 命中三项校验全过的旧节点(幽灵内容)且永不修正。剪除后重建读到新内容。
    let base = scratch("prune");
    let root = base.join("ws");
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("sub/old.md"), "# old").unwrap();
    let nodes = base.join("nodes");
    let _ = load_dir_listing(Some(&nodes), &root, &root);
    let _ = load_dir_listing(Some(&nodes), &root, &root.join("sub"));
    assert!(node_path(&nodes, &root, &root.join("sub")).exists());

    std::fs::remove_dir_all(root.join("sub")).unwrap();
    write_dir_node_pruning_gone_children(Some(&nodes), &root, &root);
    assert!(
        !node_path(&nodes, &root, &root.join("sub")).exists(),
        "removed child's node file must be pruned"
    );

    // 同名重建(不同内容):不再命中幽灵节点。
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("sub/new.md"), "# new").unwrap();
    let listing = load_dir_listing(Some(&nodes), &root, &root.join("sub"));
    assert_eq!(listing.files.len(), 1);
    assert_eq!(listing.files[0].name, "new.md");
    assert!(listing.folders.is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn dir_mtime_keeps_nanosecond_precision_and_detects_same_second_change() {
    let base = scratch("nanos");
    let root = base.join("ws");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.md"), "# a").unwrap();
    let modified = std::fs::symlink_metadata(&root)
        .unwrap()
        .modified()
        .unwrap();
    let node = read_node(&root, &root);
    assert_eq!(node.dir_mtime, unix_secs(Some(modified)));
    assert_eq!(node.dir_mtime_nanos, unix_nanos(Some(modified)));

    let nodes = base.join("nodes");
    let _ = load_dir_listing(Some(&nodes), &root, &root);
    // 同一秒内新增文件:秒级基线会漏检,纳秒基线必须触发 live 重读并看到新文件。
    std::thread::sleep(std::time::Duration::from_millis(5));
    std::fs::write(root.join("b.md"), "# b").unwrap();
    let (listing, pending) = load_dir_listing_deferred(Some(&nodes), &root, &root);
    let names: Vec<&str> = listing.files.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"b.md"), "{names:?}");
    assert!(pending.is_some(), "nanos mismatch must trigger live reread");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn legacy_node_without_nanos_is_reread_and_rewritten() {
    let base = scratch("legacy-mtime");
    let root = base.join("ws");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.md"), "# a").unwrap();
    let nodes = base.join("nodes");
    let _ = load_dir_listing(Some(&nodes), &root, &root);
    let path = node_path(&nodes, &root, &root);
    let mut legacy = read_saved_node(&nodes, &root, &root).unwrap();
    legacy.dir_mtime_nanos = None;
    std::fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();

    let listing = load_dir_listing(Some(&nodes), &root, &root);
    assert_eq!(listing.files.len(), 1);
    assert!(
        read_saved_node(&nodes, &root, &root)
            .unwrap()
            .dir_mtime_nanos
            .is_some(),
        "old node without nanos must be reread and rewritten with nanos"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn unreadable_directory_is_not_persisted_as_valid_empty_node() {
    let base = scratch("unreadable");
    let root = base.join("ws");
    let dir = root.join("gone");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.md"), "# a").unwrap();
    let nodes = base.join("nodes");
    let _ = load_dir_listing(Some(&nodes), &root, &dir);
    let path = node_path(&nodes, &root, &dir);
    let before = std::fs::read(&path).unwrap();

    std::fs::remove_dir_all(&dir).unwrap();
    let (listing, pending) = load_dir_listing_deferred(Some(&nodes), &root, &dir);
    assert!(listing.files.is_empty() && listing.folders.is_empty());
    assert!(
        pending.is_none(),
        "failed read_dir must not produce a persistable node"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "failed read_dir must not overwrite the previous node"
    );
    let empty = read_node(&root, &dir);
    assert_eq!(empty.dir_mtime_nanos, None);
    assert_eq!(empty.dir_mtime, None);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn stale_node_rereads_when_directory_mtime_changes() {
    // 审计 35·4:外部编辑器增删文件会更新目录自身 mtime;节点命中校验比对
    // mtime 不一致时走 live 重读,外部修改不再永久不可见。
    let base = scratch("mtime");
    let root = base.join("ws");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.md"), "# a").unwrap();
    let nodes = base.join("nodes");
    let _ = load_dir_listing(Some(&nodes), &root, &root);
    assert!(node_path(&nodes, &root, &root).exists());

    // mtime 是秒级精度:连续操作可能同秒,这里换一个能改变目录 mtime 的强信号——
    // 外部新建文件 + 轮询等待 mtime 前进。
    let mut attempts = 0;
    loop {
        std::fs::write(root.join("external.md"), "# ext").unwrap();
        let (listing, pending) = load_dir_listing_deferred(Some(&nodes), &root, &root);
        let names: Vec<&str> = listing.files.iter().map(|f| f.name.as_str()).collect();
        if names.contains(&"external.md") {
            assert!(
                pending.is_some(),
                "mtime mismatch must fall back to live read (which persists)"
            );
            break;
        }
        attempts += 1;
        assert!(
            attempts < 40,
            "directory mtime should eventually differ after external add"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = std::fs::remove_file(root.join("external.md"));
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = std::fs::remove_dir_all(&base);
}
