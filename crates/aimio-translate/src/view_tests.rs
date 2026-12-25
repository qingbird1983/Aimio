use super::*;

#[test]
fn export_path_replaces_extension() {
    assert_eq!(
        export_path(Path::new("docs/readme.md")),
        PathBuf::from("docs/readme.zh.md")
    );
    assert_eq!(
        export_path(Path::new("readme")),
        PathBuf::from("readme.zh.md")
    );
}

#[test]
fn cache_path_lives_in_the_translation_bucket_and_domain_directories() {
    let path = cache_path(
        Path::new("cache"),
        "ws-0123456789abcdef",
        DOMAIN_FREE,
        Path::new("docs/readme.md"),
    );
    // 分类布局：`cache/translation/<工作区桶>/<free|model>/<文档哈希>.json`。
    assert_eq!(
        path.parent(),
        Some(Path::new("cache/translation/ws-0123456789abcdef/free"))
    );
    let name = path.file_name().and_then(|name| name.to_str()).unwrap();
    assert_eq!(name.len(), 21);
    assert!(name.ends_with(".json"));
    let free = cache_path(
        Path::new("cache"),
        LOOSE_BUCKET,
        DOMAIN_FREE,
        Path::new("a.md"),
    );
    let model = cache_path(
        Path::new("cache"),
        LOOSE_BUCKET,
        DOMAIN_MODEL,
        Path::new("a.md"),
    );
    assert_ne!(free, model, "免费源与大模型缓存不能共用文件");
}

#[test]
fn normalized_path_text_folds_relative_parent_components() {
    assert_eq!(
        normalized_path_text(Path::new("docs/sub/../a.md")),
        normalized_path_text(Path::new("docs/a.md"))
    );
}

#[cfg(windows)]
#[test]
fn normalized_path_text_unifies_separators_dots_and_case() {
    let expected = normalized_path_text(Path::new(r"E:\Docs\readme.md"));
    for variant in [
        r"E:\Docs\sub\..\Readme.MD",
        "e:/docs/./readme.md",
        r"\\?\E:\Docs\readme.md",
        r"E:\Docs\readme.md\",
    ] {
        assert_eq!(
            normalized_path_text(Path::new(variant)),
            expected,
            "{variant}"
        );
    }
    assert_eq!(
        normalized_path_text(Path::new(r"\\?\UNC\Server\Share\Docs\a.md")),
        normalized_path_text(Path::new(r"\\server\share\docs\a.md"))
    );
    assert_eq!(
        normalized_path_text(Path::new(r"E:\Docs\É.MD")),
        normalized_path_text(Path::new(r"e:\docs\é.md"))
    );
}

#[cfg(windows)]
#[test]
fn cache_path_is_stable_across_path_spellings() {
    let cache = Path::new("cache");
    let canonical = cache_path(
        cache,
        "ws-1",
        DOMAIN_FREE,
        Path::new(r"E:\Docs\sub\..\Readme.MD"),
    );
    let slashed = cache_path(cache, "ws-1", DOMAIN_FREE, Path::new("e:/docs/readme.md"));
    assert_eq!(
        canonical, slashed,
        "same document must share one cache file"
    );
    assert_eq!(
        workspace_cache_bucket(Path::new(r"E:\Docs\Notes\")),
        workspace_cache_bucket(Path::new("e:/docs/./notes"))
    );
    assert_eq!(
        directory_cache_bucket(Path::new(r"E:\Docs\sub\..\Notes")),
        directory_cache_bucket(Path::new("e:/docs/notes"))
    );
}

#[test]
fn workspace_bucket_is_stable_and_distinct() {
    let a = workspace_cache_bucket(Path::new("E:\\Docs\\Notes"));
    let b = workspace_cache_bucket(Path::new("E:\\Docs\\Other"));
    assert!(a.starts_with("ws-") && a.len() == 19, "{a}");
    assert_eq!(a, workspace_cache_bucket(Path::new("E:\\Docs\\Notes")));
    assert_ne!(a, b);
}

#[cfg(windows)]
#[test]
fn cache_path_folds_path_case_on_windows() {
    // Windows 大小写不敏感:同一文档不同入口的大小写差异必须落到同一缓存文件,
    // 否则缓存按大小写分裂成多份(发现 18b)。
    let a = cache_path(
        Path::new("cache"),
        "ws-1",
        DOMAIN_MODEL,
        Path::new("D:\\Docs\\Readme.MD"),
    );
    let b = cache_path(
        Path::new("cache"),
        "ws-1",
        DOMAIN_MODEL,
        Path::new("d:\\docs\\readme.md"),
    );
    assert_eq!(a.file_name(), b.file_name());
}

#[cfg(windows)]
#[test]
fn bucket_and_cache_path_fold_non_ascii_case_consistently() {
    // 审计 35·15②:重音字母等非 ASCII 的大小写差异也要折叠——path_hash(桶名)
    // 与 cache_path(文件名)必须同口径,否则同一工作区/文档按入口分裂缓存。
    let upper = workspace_cache_bucket(Path::new("E:\\Docs\\ÉÀ"));
    let lower = workspace_cache_bucket(Path::new("e:\\docs\\éà"));
    assert_eq!(upper, lower, "workspace bucket must fold non-ascii case");
    let a = cache_path(
        Path::new("cache"),
        "ws-1",
        DOMAIN_MODEL,
        Path::new("D:\\Docs\\É.MD"),
    );
    let b = cache_path(
        Path::new("cache"),
        "ws-1",
        DOMAIN_MODEL,
        Path::new("d:\\docs\\é.md"),
    );
    assert_eq!(a.file_name(), b.file_name());
}

#[test]
fn legacy_cache_path_sits_next_to_document() {
    assert_eq!(
        legacy_cache_path(Path::new("docs/readme.md")),
        PathBuf::from("docs/readme.zh.cache.json")
    );
}

/// 新测试用的独立临时目录（pid + 纳秒，避免并行冲突）。
fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("aimio-view-{tag}-{}-{nanos}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn corrupt_cache_file_is_quarantined_as_bad_and_loads_empty() {
    let dir = temp_dir("corrupt");
    let document = dir.join("doc.md");
    let cache_dir = dir.join("cache");
    let path = cache_path(&cache_dir, LOOSE_BUCKET, DOMAIN_MODEL, &document);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(&path, "{not json").expect("seed");

    let (cache, returned) = load_cache(&cache_dir, LOOSE_BUCKET, DOMAIN_MODEL, &document);
    assert!(cache.is_empty());
    assert_eq!(returned, path);
    // 坏文件改名留档：损坏可诊断，不会被下次保存静默覆盖。
    let bad = path.with_extension("json.bad");
    assert!(bad.exists(), "missing quarantine file {}", bad.display());
    assert!(
        !path.exists(),
        "original corrupt file should be renamed away"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn version_mismatched_cache_file_is_quarantined_as_bad() {
    let dir = temp_dir("version");
    let document = dir.join("doc.md");
    let cache_dir = dir.join("cache");
    let path = cache_path(&cache_dir, LOOSE_BUCKET, DOMAIN_MODEL, &document);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    std::fs::write(&path, r#"{"version":99,"entries":{"k":"v"}}"#).expect("seed");

    let (cache, _) = load_cache(&cache_dir, LOOSE_BUCKET, DOMAIN_MODEL, &document);
    assert!(cache.is_empty());
    assert!(path.with_extension("json.bad").exists());
    assert!(!path.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn corrupt_legacy_cache_file_is_quarantined_as_bad() {
    let dir = temp_dir("legacy");
    let document = dir.join("doc.md");
    let cache_dir = dir.join("cache");
    let legacy = legacy_cache_path(&document);
    std::fs::write(&legacy, "truncated{").expect("seed");

    let (cache, _) = load_cache(&cache_dir, LOOSE_BUCKET, DOMAIN_MODEL, &document);
    assert!(cache.is_empty());
    assert!(legacy.with_extension("json.bad").exists());
    assert!(!legacy.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn load_cache_prefers_new_location_and_falls_back_to_legacy() {
    let dir = std::env::temp_dir().join(format!(
        "aimio-cache-move-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let document = dir.join("doc.md");
    let cache_dir = dir.join("cache");

    let mut legacy = TranslationCache::new();
    legacy.insert("k", "旧译文");
    legacy
        .save(&legacy_cache_path(&document))
        .expect("save legacy");

    let (cache, path) = load_cache(&cache_dir, LOOSE_BUCKET, DOMAIN_MODEL, &document);
    assert_eq!(cache.get("k"), Some("旧译文"));
    assert_eq!(
        path,
        cache_path(&cache_dir, LOOSE_BUCKET, DOMAIN_MODEL, &document)
    );

    std::fs::create_dir_all(&cache_dir).expect("cache dir");
    let mut new = TranslationCache::new();
    new.insert("k", "新译文");
    new.save(&path).expect("save new");

    let (cache, _) = load_cache(&cache_dir, LOOSE_BUCKET, DOMAIN_MODEL, &document);
    assert_eq!(cache.get("k"), Some("新译文"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn quote_prefixes_every_line() {
    let mut out = String::new();
    push_quote(&mut out, "第一行\n第二行");
    assert_eq!(out, "> 第一行\n> 第二行");
}

#[test]
fn table_translation_is_rendered_as_a_table_not_a_quote() {
    let source = "| Name | Value |\n|---|---|\n| a | 1 |\n";
    let doc = aimio_markdown::parse::Document::parse(source).expect("parse table");
    let units = crate::unit::split_units(&doc);
    let mut cache = TranslationCache::new();
    for unit in &units {
        if unit.kind() == UnitKind::Table {
            cache.insert(unit.key(), "| 名称 | 数值 |\n|---|---|\n| 甲 | 一 |");
        }
    }

    let out = render_view(source, &units, &cache, ViewMode::Both);
    assert!(out.contains("| 名称 | 数值 |"), "{out}");
    assert!(
        !out.lines().any(|line| line.starts_with("> |")),
        "table must not be quoted:\n{out}"
    );
}

#[test]
fn render_blocks_keeps_one_row_per_top_level_block() {
    let source = "# 标题\n\n第一段。\n\n第二段。\n";
    let doc = aimio_markdown::parse::Document::parse(source).expect("parse");
    let units = crate::unit::split_units(&doc);
    let blocks: Vec<Range<usize>> = doc.blocks().iter().map(|block| block.range()).collect();
    let rows = render_blocks(
        source,
        &units,
        &blocks,
        &TranslationCache::new(),
        ViewMode::Both,
        None,
    );
    assert_eq!(rows.len(), blocks.len());
    assert!(rows[0].starts_with("# 标题"), "{:?}", rows[0]);
    assert!(rows[1].starts_with("第一段。"), "{:?}", rows[1]);
    assert!(rows[2].starts_with("第二段。"), "{:?}", rows[2]);
}

#[test]
fn render_blocks_replaces_only_the_streaming_unit() {
    let source = "第一段。\n\n第二段。\n";
    let doc = aimio_markdown::parse::Document::parse(source).expect("parse");
    let units = crate::unit::split_units(&doc);
    let blocks: Vec<Range<usize>> = doc.blocks().iter().map(|block| block.range()).collect();
    let mut cache = TranslationCache::new();
    let first = &units[0];
    cache.insert(first.key(), "第一段译文。");
    let streaming = units[1].key();

    let rows = render_blocks(
        source,
        &units,
        &blocks,
        &cache,
        ViewMode::TranslationOnly,
        Some((streaming, "第二段正在")),
    );
    assert_eq!(rows[0], "第一段译文。");
    assert_eq!(rows[1], "第二段正在");

    let partial = render_blocks_for_key(
        source,
        &units,
        &blocks,
        &cache,
        ViewMode::TranslationOnly,
        streaming,
        Some("第二段正在"),
    );
    assert_eq!(partial, vec![(1, "第二段正在".to_owned())]);
}

#[test]
fn partial_none_renders_from_the_cache() {
    let source = "第一段。\n\n第二段。\n";
    let doc = aimio_markdown::parse::Document::parse(source).expect("parse");
    let units = crate::unit::split_units(&doc);
    let blocks: Vec<Range<usize>> = doc.blocks().iter().map(|block| block.range()).collect();
    let mut cache = TranslationCache::new();
    cache.insert(units[0].key(), "第一段译文。");
    let pending = units[1].key();

    // 已入缓存的段:partial=None 显译文;未入缓存的段:回落「未译 · 翻译此段」。
    let rows = render_blocks_for_key(
        source,
        &units,
        &blocks,
        &cache,
        ViewMode::Both,
        pending,
        None,
    );
    assert_eq!(rows.len(), 1);
    let (ix, rendered) = &rows[0];
    assert_eq!(*ix, 1);
    assert!(rendered.starts_with("第二段。"), "{rendered}");
    assert!(rendered.contains("aimio://translate/"), "{rendered}");
}
