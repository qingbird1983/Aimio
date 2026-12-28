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
fn same_path_never_matches_two_missing_paths() {
    // 审计 36·19:两侧 canonicalize 都失败时 `None == None` 曾判真。
    assert!(!same_path(Path::new(r"Z:\gone\a"), Path::new(r"Z:\gone\b")));
    assert!(!same_path(
        Path::new(r"\\offline\share\a"),
        Path::new(r"\\offline\share\b")
    ));
}

#[test]
fn same_spelling_restores_unc_prefix_and_folds_spelling() {
    assert!(same_spelling(
        Path::new(r"\\?\UNC\server\share\Docs"),
        Path::new(r"\\server\share\docs")
    ));
    assert!(same_spelling(
        Path::new(r"\\?\F:\Docs\notes"),
        Path::new(r"F:\Docs\notes")
    ));
    assert!(same_spelling(
        Path::new(r"\\?\UNC\server\share\Docs"),
        Path::new(r"\\?\UNC\SERVER\share\Docs")
    ));
    #[cfg(windows)]
    {
        assert!(same_spelling(
            Path::new(r"F:\Docs\sub\..\notes"),
            Path::new("f:/docs/notes")
        ));
        assert!(same_path(
            Path::new(r"F:\Docs\SUB\..\notes"),
            Path::new("f:/docs/notes")
        ));
    }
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
    assert_eq!(
        sub_card.child_count, 4,
        "direct support-format file count only"
    );

    let only_deep = tree
        .iter()
        .find(|entry| entry.name == "onlydeep")
        .expect("onlydeep entry");
    let deep_card = GalleryEntry::from(only_deep);
    assert!(deep_card.front.is_none());
    assert_eq!(deep_card.layers, 0);
    assert_eq!(
        deep_card.child_count, 0,
        "no direct file: deeper docs are not counted"
    );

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
    std::fs::create_dir_all(root.join("deeponly/deep")).expect("tree");
    std::fs::write(root.join("a.md"), "# a").expect("write");
    std::fs::write(root.join("sub/one.md"), "# one").expect("write");
    std::fs::write(root.join("sub/two.md"), "# two").expect("write");
    std::fs::write(root.join("sub/deep/x.md"), "# x").expect("write");
    std::fs::write(root.join("deeponly/deep/only.md"), "# only").expect("write");
    std::fs::write(root.join("notes/note.txt"), "plain").expect("write");

    let mut listing = aimio_workspace::load_dir_listing(None, &root, &root);
    let none = |_: &Path| None;
    // 未补摘要时文件夹卡先占位：全部目录都出现、项数标签为空、无前纸。
    let md = [aimio_config::ContentFormat::Md];
    let pending_entries =
        entries_from_listing(&root, &listing, SortSpec::default(), &none, &[], &md);
    let pending_names: Vec<&str> = pending_entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(pending_names, ["deeponly", "empty", "notes", "sub", "a.md"]);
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
        folder.by_format = summary.by_format;
        folder.first_doc = summary.first_doc;
        folder.summary_loaded = true;
    }
    let entries = entries_from_listing(&root, &listing, SortSpec::default(), &none, &[], &md);
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(
        names,
        ["deeponly", "sub", "a.md"],
        "empty/support-less dirs are hidden"
    );

    let sub = entries.iter().find(|entry| entry.name == "sub").unwrap();
    assert_eq!(sub.child_count, 2, "one.md + two.md direct files only");
    assert_eq!(sub.layers, 2, "two direct markdown docs");
    let front = sub.front.as_ref().expect("first doc from summary");
    assert!(front.path.ends_with("sub/one.md"));
    assert_eq!(front.title, "one");

    // 当前层没有文件、只有子目录（子目录里有文件）→ 卡片仍显示，项数为 0。
    let deeponly = entries
        .iter()
        .find(|entry| entry.name == "deeponly")
        .unwrap();
    assert_eq!(deeponly.child_count, 0, "deeper docs are not counted");
    assert_eq!(
        card_data(deeponly).count_label,
        t!("workspace-gallery-item-count", count = 0).to_string()
    );

    // 审计 35·5:本会话新建目录例外(keep)——摘要回填判空后卡片不能消失,
    // 否则新建空文件夹"出现几秒后消失",回归 Q-052。
    let kept = vec![root.join("empty")];
    let kept_entries =
        entries_from_listing(&root, &listing, SortSpec::default(), &none, &kept, &md);
    let kept_names: Vec<&str> = kept_entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(
        kept_names,
        ["deeponly", "empty", "sub", "a.md"],
        "kept empty dir stays"
    );
    let empty = kept_entries
        .iter()
        .find(|entry| entry.name == "empty")
        .unwrap();
    assert!(empty.summary_loaded, "summary confirmed it is empty");
    assert_eq!(empty.child_count, 0);

    // Phase-28：勾选文本类后，只含 txt 的 notes 目录出现且计数为 1，纸源仍只取 .md（无前纸/层数）。
    let md_txt = [
        aimio_config::ContentFormat::Md,
        aimio_config::ContentFormat::Txt,
    ];
    let entries = entries_from_listing(&root, &listing, SortSpec::default(), &none, &[], &md_txt);
    let notes = entries
        .iter()
        .find(|entry| entry.name == "notes")
        .expect("txt-only folder appears when text formats are selected");
    assert_eq!(notes.child_count, 1, "one direct .txt file");
    assert!(notes.front.is_none(), "paper front still only takes .md");
    assert_eq!(notes.layers, 0, "paper layers still only count .md");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn list_rows_from_listing_maps_cache_without_summaries_and_keeps_empty_dirs() {
    use aimio_workspace::{FileKind, ShallowFile, ShallowFolder};

    let dir = PathBuf::from(r"F:\docs");
    let loaded_folder = |name: &str, modified: u64, created: u64| ShallowFolder {
        name: name.into(),
        modified: Some(modified),
        created: Some(created),
        folder_count: 1,
        file_count: 1,
        by_format: [1, 0, 0, 0],
        first_doc: None,
        summary_loaded: true,
    };
    let listing = DirListing {
        dir: dir.clone(),
        folders: vec![
            // 空目录占位（摘要尚未加载）在列表里仍按目录缓存映射出来。
            ShallowFolder {
                name: "empty".into(),
                modified: Some(5),
                created: Some(4),
                folder_count: 0,
                file_count: 0,
                by_format: [0; 4],
                first_doc: None,
                summary_loaded: false,
            },
            loaded_folder("zeta", 10, 1),
            loaded_folder("Alpha", 20, 2),
        ],
        files: vec![
            ShallowFile {
                name: "b.md".into(),
                modified: Some(30),
                created: Some(12),
            },
            ShallowFile {
                name: "A.md".into(),
                modified: Some(40),
                created: Some(11),
            },
        ],
        truncated: false,
    };
    let accessed = |path: &Path| {
        if path.ends_with("Alpha") {
            Some(70)
        } else if path.ends_with("A.md") {
            Some(90)
        } else {
            None
        }
    };
    let rows = list_rows_from_listing(
        &listing,
        SortSpec::default(),
        &accessed,
        &[aimio_config::ContentFormat::Md],
    );
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(
        names,
        ["Alpha", "empty", "zeta", "A", "b"],
        "folders first by title; empty directory stays; file display name drops .md"
    );
    let alpha = &rows[0];
    assert!(alpha.dir);
    assert_eq!(alpha.file_kind, FileKind::Folder);
    assert_eq!(alpha.modified, Some(20));
    assert_eq!(alpha.created, Some(2));
    assert_eq!(alpha.accessed, Some(70));
    let empty = &rows[1];
    assert!(empty.dir && empty.file_kind == FileKind::Folder);
    assert_eq!(empty.modified, Some(5));
    assert_eq!(empty.created, Some(4));
    assert_eq!(empty.accessed, None);
    let a = &rows[3];
    assert!(!a.dir);
    assert_eq!(a.file_kind, FileKind::Markdown);
    assert_eq!(a.modified, Some(40));
    assert_eq!(a.created, Some(11));
    assert_eq!(a.accessed, Some(90));
    assert_eq!(a.path, dir.join("A.md"));
    assert_eq!(rows[4].accessed, None);
    assert_eq!(rows[4].file_kind, FileKind::Markdown);

    assert!(
        list_rows_from_listing(&listing, SortSpec::default(), &accessed, &[]).is_empty(),
        "no selected format means the list is empty"
    );
}

#[test]
fn list_rows_from_listing_matches_gallery_sort_order() {
    use crate::sort::{SortField, SortOrder};
    use aimio_workspace::{ShallowFile, ShallowFolder};

    let dir = PathBuf::from(r"F:\docs");
    let folder = |name: &str, modified: u64, created: u64| ShallowFolder {
        name: name.into(),
        modified: Some(modified),
        created: Some(created),
        folder_count: 1,
        file_count: 1,
        by_format: [1, 0, 0, 0],
        first_doc: None,
        summary_loaded: true,
    };
    let listing = DirListing {
        dir: dir.clone(),
        folders: vec![folder("b-dir", 10, 30), folder("A-dir", 20, 10)],
        files: vec![
            ShallowFile {
                name: "c.md".into(),
                modified: Some(5),
                created: Some(40),
            },
            ShallowFile {
                name: "B.md".into(),
                modified: Some(20),
                created: Some(10),
            },
        ],
        truncated: false,
    };
    let accessed = |path: &Path| (path.ends_with("A-dir") || path.ends_with("B.md")).then_some(9);
    let sorts = [
        SortSpec::default(),
        SortSpec {
            field: SortField::Title,
            order: SortOrder::Desc,
            folders_first: true,
        },
        SortSpec {
            field: SortField::Modified,
            order: SortOrder::Asc,
            folders_first: false,
        },
        SortSpec {
            field: SortField::Created,
            order: SortOrder::Desc,
            folders_first: true,
        },
        SortSpec {
            field: SortField::Accessed,
            order: SortOrder::Asc,
            folders_first: false,
        },
    ];
    let key = |rows: &[ListRow]| {
        rows.iter()
            .map(|row| {
                (
                    row.name.clone(),
                    row.dir,
                    row.created,
                    row.modified,
                    row.accessed,
                    row.file_kind,
                )
            })
            .collect::<Vec<_>>()
    };
    for sort in sorts {
        let expected = list_rows(&entries_from_listing(
            &dir,
            &listing,
            sort,
            &accessed,
            &[],
            &[aimio_config::ContentFormat::Md],
        ));
        let actual = list_rows_from_listing(
            &listing,
            sort,
            &accessed,
            &[aimio_config::ContentFormat::Md],
        );
        assert_eq!(key(&actual), key(&expected), "{sort:?}");
    }
}
