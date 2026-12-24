//! index 单元测试（宫格条目/卡片/摘要占位与根摘要装配）。

use super::*;

#[test]
fn same_path_matches_case_and_prefix_variants_without_io() {
    assert!(same_path(
        Path::new(r"F:\Docs\notes"),
        Path::new(r"f:\docs\notes")
    ));
    assert!(same_path(
        Path::new(r"\\?\F:\Docs\notes"),
        Path::new(r"F:\Docs\notes")
    ));
    assert!(!same_spelling(Path::new("D:\\资料"), Path::new("D:\\文档")));
    assert!(same_spelling(
        Path::new("D:\\资料\\笔记"),
        Path::new("d:\\资料\\笔记")
    ));
}

#[test]
fn folder_front_is_first_direct_markdown_by_order_and_layers_cap_at_three() {
    let root = std::env::temp_dir().join(format!(
        "aimio-folder-front-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("sub/deep")).expect("temp tree");
    for name in ["a.md", "b.md", "c.md", "z.md"] {
        std::fs::write(root.join("sub").join(name), "# doc\n").expect("write");
    }
    std::fs::write(root.join("sub/deep/only.md"), "# Deep\n").expect("write");
    std::fs::create_dir_all(root.join("onlydeep/deep")).expect("temp tree");
    std::fs::write(root.join("onlydeep/deep/only.md"), "# Deep\n").expect("write");

    let tree = aimio_workspace::scan(&root).entries;
    let sub = tree
        .iter()
        .find(|entry| entry.name == "sub")
        .expect("sub entry");
    let sub_card = GalleryEntry::from(sub);
    let front = sub_card.front.expect("direct markdown front");
    assert!(
        front.path.ends_with("sub/a.md"),
        "front must be the first direct markdown in current order, got {:?}",
        front.path
    );
    assert_eq!(front.title, "a");
    assert_eq!(sub_card.layers, 3);

    let only_deep = tree
        .iter()
        .find(|entry| entry.name == "onlydeep")
        .expect("onlydeep entry");
    let deep_card = GalleryEntry::from(only_deep);
    assert!(deep_card.front.is_none());
    assert_eq!(deep_card.layers, 0);

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn entries_under_prefers_directory_rows_and_finds_nested_dirs() {
    let root = std::env::temp_dir().join(format!(
        "aimio-entries-under-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("sub")).expect("temp tree");
    std::fs::write(root.join("z.md"), "").expect("write");
    std::fs::write(root.join("sub/a.md"), "").expect("write");
    let dir_entry = Entry {
        path: root.join("sub"),
        name: "sub".into(),
        kind: Kind::Directory,
        children: vec![Entry {
            path: root.join("sub/a.md"),
            name: "a.md".into(),
            kind: Kind::File,
            children: Vec::new(),
            modified: None,
            created: None,
            unloaded: false,
        }],
        modified: None,
        created: None,
        unloaded: false,
    };
    let file_entry = Entry {
        path: root.join("z.md"),
        name: "z.md".into(),
        kind: Kind::File,
        children: Vec::new(),
        modified: None,
        created: None,
        unloaded: false,
    };
    let visible = vec![(
        root.clone(),
        ScanOutcome {
            entries: vec![file_entry, dir_entry],
            truncated: false,
        },
    )];
    let entries = entries_under(&visible, &root).expect("root entries");
    assert_eq!(entries.len(), 2);
    assert!(matches!(entries[0].kind, Kind::Directory));
    assert!(matches!(entries[1].kind, Kind::File));

    let nested = entries_under(&visible, &root.join("sub")).expect("nested entries");
    assert_eq!(nested.len(), 1);
    assert_eq!(nested[0].name, "a.md");
    assert!(entries_under(&visible, &root.join("missing")).is_none());
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn entries_from_listing_uses_folder_summary_counts_and_first_doc() {
    let root = std::env::temp_dir().join(format!(
        "aimio-entries-listing-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("sub/deep")).expect("tree");
    std::fs::create_dir_all(root.join("empty")).expect("tree");
    std::fs::create_dir_all(root.join("notes")).expect("tree");
    std::fs::write(root.join("a.md"), "# a").expect("write");
    std::fs::write(root.join("sub/one.md"), "# one").expect("write");
    std::fs::write(root.join("sub/two.md"), "# two").expect("write");
    std::fs::write(root.join("sub/deep/x.md"), "# x").expect("write");
    std::fs::write(root.join("notes/note.txt"), "plain").expect("write");

    let mut listing = aimio_workspace::load_dir_listing(None, &root, &root);
    let none = |_: &Path| None;
    // 未补摘要时文件夹卡先占位：全部目录都出现、项数标签为空、无前纸。
    let pending_entries = entries_from_listing(&root, &listing, SortSpec::default(), &none);
    let pending_names: Vec<&str> = pending_entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(pending_names, ["empty", "notes", "sub", "a.md"]);
    let pending_sub = pending_entries
        .iter()
        .find(|entry| entry.name == "sub")
        .unwrap();
    assert!(!pending_sub.summary_loaded);
    assert!(card_data(pending_sub).count_label.is_empty());

    // 可见文件夹卡补到摘要后：空/不支持目录隐藏，生成了计数与前纸。
    for folder in &mut listing.folders {
        let summary = aimio_workspace::load_folder_summary(&root.join(&folder.name));
        folder.folder_count = summary.folder_count;
        folder.file_count = summary.file_count;
        folder.first_doc = summary.first_doc;
        folder.summary_loaded = true;
    }
    let entries = entries_from_listing(&root, &listing, SortSpec::default(), &none);
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["sub", "a.md"], "empty/support-less dirs are hidden");

    let sub = entries.iter().find(|entry| entry.name == "sub").unwrap();
    assert_eq!(sub.child_count, 3, "deep dir + one.md + two.md");
    assert_eq!(sub.layers, 2, "two direct markdown docs");
    let front = sub.front.as_ref().expect("first doc from summary");
    assert!(front.path.ends_with("sub/one.md"));
    assert_eq!(front.title, "one");
    std::fs::remove_dir_all(&root).ok();
}
