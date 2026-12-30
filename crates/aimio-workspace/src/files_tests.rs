use super::*;

#[test]
fn names_are_rejected_when_they_could_break_a_path() {
    assert!(valid_component("notes"));
    assert!(valid_component("笔记 2"));
    assert!(!valid_component(""));
    assert!(!valid_component("a/b"));
    assert!(!valid_component("a\\b"));
    assert!(!valid_component("a:b"));
    assert!(!valid_component("name."));
    assert!(!valid_component("name "));
    assert!(!valid_component("a\nb"));
    // Windows 保留设备名（含带扩展名 / 尾空格 / 大写形态）拒绝（审计 43·34）。
    assert!(!valid_component("con"));
    assert!(!valid_component("con.md"));
    assert!(!valid_component("NUL"));
    assert!(!valid_component("Com1.txt"));
    assert!(!valid_component("lpt9 "));
    assert!(valid_component("console"));
    assert!(valid_component("constant.md"));
    assert!(valid_component("nullable.md"));
    assert!(valid_component("notes.md"));
}

#[test]
fn reserved_device_name_catches_multi_dot_forms() {
    // 审计 45 附录：`NUL.tar.gz` / `con.tar.gz` 首段即设备名，同样必须拒绝。
    assert!(!valid_component("NUL.tar.gz"));
    assert!(!valid_component("con.tar.gz"));
    assert!(!valid_component("prn.backup.md"));
}

#[cfg(not(windows))]
#[test]
fn case_sensitive_rename_conflict_is_not_overwritten() {
    // 审计 45 附录：大小写敏感目录中纯大小写改名不得绕过冲突检查覆盖另一文件。
    let base = std::env::temp_dir().join(format!("aimio-case-conflict-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let lower = base.join("a.md");
    let upper = base.join("A.md");
    std::fs::write(&lower, "lower").unwrap();
    std::fs::write(&upper, "upper").unwrap();
    assert!(matches!(rename(&lower, "A"), Err(FileError::AlreadyExists)));
    assert_eq!(std::fs::read_to_string(&lower).unwrap(), "lower");
    assert_eq!(std::fs::read_to_string(&upper).unwrap(), "upper");
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn rename_non_ascii_case_change_is_recognised_as_case_only() {
    // 审计 43·10：Windows 大小写折叠是全 Unicode，非 ASCII 纯大小写改名是
    // 「同文件改名」而非「目标已存在」。
    let base = std::env::temp_dir().join(format!("aimio-case-uni-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let doc = base.join("caf\u{e9}.md");
    std::fs::write(&doc, "# hi").unwrap();
    let target = rename(&doc, "CAF\u{c9}").unwrap();
    assert_eq!(target.file_name().unwrap(), "CAF\u{c9}.md");
    assert!(target.exists());
    // 大小写不敏感文件系统上旧名指向同一文件:目录里只有这一个条目,
    // 没有误判「目标已存在」而失败,也没有复制出第二份。
    let entries = std::fs::read_dir(&base).unwrap().count();
    assert_eq!(entries, 1);
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn next_path_skips_taken_names() {
    let dir = std::env::temp_dir().join(format!("aimio-file-ops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let first = next_path(&dir, "未命名", Some("md"));
    assert_eq!(first.file_name().unwrap(), "未命名.md");
    std::fs::write(&first, "").expect("seed");
    let second = next_path(&dir, "未命名", Some("md"));
    assert_eq!(second.file_name().unwrap(), "未命名 2.md");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cross_device_is_recognised_by_os_code() {
    let error = std::io::Error::from_raw_os_error(17);
    assert!(is_cross_device(&error));
    let error = std::io::Error::other("boom");
    assert!(!is_cross_device(&error));
}

#[test]
fn rename_directory_migrates_child_document_caches() {
    let base = std::env::temp_dir().join(format!("aimio-dir-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let old_dir = base.join("old");
    let new_dir = base.join("new");
    let cache_dir = base.join("cache");
    std::fs::create_dir_all(old_dir.join("sub")).unwrap();
    let old_doc = old_dir.join("sub").join("note.md");
    std::fs::write(&old_doc, "# hi").unwrap();
    let old_cache = crate::document::translation_cache_path(
        &cache_dir,
        &old_doc,
        &[],
        crate::document::TranslationDomain::Model,
    );
    // 缓存文件用真实写入路径建（write_atomic 自动建父目录，新布局在
    // translation/<桶>/<域>/ 子目录下）。
    aimio_config::write_atomic(&old_cache, br#"{"version":1,"entries":{}}"#).unwrap();

    std::fs::rename(&old_dir, &new_dir).unwrap();
    migrate_caches_in(Some(&cache_dir), &[], &old_dir, &new_dir);

    let new_doc = new_dir.join("sub").join("note.md");
    let new_cache = crate::document::translation_cache_path(
        &cache_dir,
        &new_doc,
        &[],
        crate::document::TranslationDomain::Model,
    );
    assert!(new_cache.exists(), "child cache should migrate to new path");
    assert!(!old_cache.exists());
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn case_only_rename_rolls_back_when_second_step_fails() {
    let base = std::env::temp_dir().join(format!("aimio-case-rb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let src = base.join("note.md");
    let dst = base.join("Note.md");
    let tmp = base.join(".aimio-rename-test");
    std::fs::write(&src, "hello").unwrap();

    let err = rename_case_only_with(&src, &dst, &tmp, |a, b| {
        if b == dst {
            Err(std::io::Error::other("injected failure"))
        } else {
            std::fs::rename(a, b)
        }
    });
    assert!(err.is_err());
    assert!(src.exists(), "original file must be restored");
    assert!(!tmp.exists(), "temp file must not remain");
    std::fs::remove_dir_all(&base).ok();
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aimio-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn rename_validates_names_keeps_extension_and_avoids_double_extension() {
    let dir = scratch("rename-rules");
    let doc = dir.join("notes.md");
    std::fs::write(&doc, "hi").unwrap();

    assert!(matches!(rename(&doc, "  "), Err(FileError::EmptyName)));
    assert!(matches!(rename(&doc, "a/b"), Err(FileError::InvalidName)));

    // 输入已带扩展名不重复追加；输入无扩展名保留原扩展名。
    let same = rename(&doc, "notes.md").unwrap();
    assert_eq!(same, doc, "unchanged name is a no-op");
    let renamed = rename(&doc, "Memo").unwrap();
    assert_eq!(renamed.file_name().unwrap(), "Memo.md");
    let kept = rename(&renamed, "Memo.md").unwrap();
    assert_eq!(kept.file_name().unwrap(), "Memo.md");

    // 目标已存在时拒绝，原文件不动。
    let other = dir.join("other.md");
    std::fs::write(&other, "x").unwrap();
    assert!(matches!(
        rename(&kept, "other"),
        Err(FileError::AlreadyExists)
    ));
    assert!(kept.exists());

    // 目录重命名不追加扩展名。
    let folder = dir.join("old");
    std::fs::create_dir(&folder).unwrap();
    let moved = rename(&folder, "new").unwrap();
    assert_eq!(moved.file_name().unwrap(), "new");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn create_duplicate_and_move_pick_free_names_and_refuse_overwrite() {
    let dir = scratch("file-actions");
    // 与生产同款：`next_path` 选名 + `create_new` 落盘（内存草稿语义，
    // 审计 43·11 删除了「立即写盘」的 create_document）。
    let created = next_path(&dir, "untitled", Some("md"));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&created)
        .unwrap();
    assert_eq!(created.file_name().unwrap(), "untitled.md");
    let second = next_path(&dir, "untitled", Some("md"));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&second)
        .unwrap();
    assert_eq!(second.file_name().unwrap(), "untitled 2.md");

    let folder = create_folder(&dir, "new folder").unwrap();
    assert!(folder.is_dir());
    let folder2 = create_folder(&dir, "new folder").unwrap();
    assert_eq!(folder2.file_name().unwrap(), "new folder 2");

    std::fs::write(&created, "body").unwrap();
    let copy = duplicate(&created, "copy").unwrap();
    assert_eq!(copy.file_name().unwrap(), "untitled copy.md");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "body");

    let moved = move_to(&copy, &folder).unwrap();
    assert_eq!(moved, folder.join("untitled copy.md"));
    assert!(moved.exists());
    assert!(!copy.exists());

    // 目标目录已有同名文件：拒绝覆盖。
    std::fs::write(folder.join("untitled.md"), "old").unwrap();
    assert!(matches!(
        move_to(&created, &folder),
        Err(FileError::AlreadyExists)
    ));
    assert!(created.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn delete_with_maps_success_and_failure_without_touching_trash() {
    let dir = scratch("delete-with");
    let target = dir.join("a.md");
    std::fs::write(&target, "x").unwrap();
    delete_with(&target, |_| Ok(())).unwrap();
    assert!(
        target.exists(),
        "injected delete keeps the file for the test"
    );
    let err = delete_with(&target, |_| Err("boom".into())).unwrap_err();
    assert!(matches!(err, FileError::Delete(message) if message == "boom"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn dir_count_and_move_targets_cover_workspaces_and_subdirectories() {
    let root = PathBuf::from("ws");
    let sub = Entry {
        path: root.join("sub"),
        name: "sub".into(),
        kind: Kind::Directory,
        children: vec![Entry {
            path: root.join("sub").join("deep"),
            name: "deep".into(),
            kind: Kind::Directory,
            children: Vec::new(),
            modified: None,
            created: None,
            unloaded: false,
        }],
        modified: None,
        created: None,
        unloaded: false,
    };
    let scanned = vec![(
        root.clone(),
        ScanOutcome {
            entries: vec![sub],
            truncated: false,
        },
    )];
    let roots = std::slice::from_ref(&root);
    assert_eq!(dir_count(roots, &scanned), 3);
    let targets = move_targets(roots, &scanned, None);
    assert_eq!(targets.len(), 3);
    let excluded = move_targets(roots, &scanned, Some(&root.join("sub")));
    assert_eq!(excluded, vec![root]);
}
