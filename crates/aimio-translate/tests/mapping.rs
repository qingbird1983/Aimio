//! `aimio-translate` 对外契约：块切分、内容哈希键、失效判定、译文缓存。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use aimio_markdown::parse::Document;
use aimio_translate::{CacheError, TranslationCache, UnitKind, content_key, plan, split_units};

const DOC: &str = "\
# 标题

正文段落，含 **粗体**。

- 列表项一
- 列表项二

> 引用里的段落。

| 列一 | 列二 |
| --- | --- |
| 单元格 | 内容 |

```rust
fn main() {}
```

---

[ref]: https://example.com
";

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "aimio-translate-{}-{name}-{nanos}.json",
        std::process::id()
    ))
}

#[test]
fn splits_into_leaf_blocks_in_source_order() {
    let doc = Document::parse(DOC).unwrap();
    let units = split_units(&doc);

    let kinds: Vec<UnitKind> = units.iter().map(|unit| unit.kind()).collect();
    assert_eq!(
        kinds,
        vec![
            UnitKind::Heading,
            UnitKind::Paragraph, // 正文段落
            UnitKind::Paragraph, // 列表项一
            UnitKind::Paragraph, // 列表项二
            UnitKind::Paragraph, // 引用里的段落
            UnitKind::Table,     // 整张表格是一个单元
            UnitKind::Verbatim,  // 围栏代码块
            UnitKind::Verbatim,  // 分隔线
            UnitKind::Verbatim,  // 链接定义
        ]
    );
    assert_eq!(units[0].source(), "# 标题");
    assert_eq!(units[1].source(), "正文段落，含 **粗体**。");
    assert_eq!(units[2].source(), "列表项一");
    assert_eq!(units[4].source(), "引用里的段落。");
    // 表格整块进单元：管道符与对齐行完整保留，译文才能拼回合法表格。
    assert_eq!(
        units[5].source(),
        "| 列一 | 列二 |\n| --- | --- |\n| 单元格 | 内容 |"
    );
    assert_eq!(units[6].source(), "```rust\nfn main() {}\n```");
}

#[test]
fn translatable_flag_matches_kind() {
    let doc = Document::parse(DOC).unwrap();
    let units = split_units(&doc);

    let translatable: Vec<bool> = units.iter().map(|unit| unit.is_translatable()).collect();
    assert_eq!(
        translatable,
        vec![true, true, true, true, true, true, false, false, false]
    );
}

#[test]
fn units_slice_back_to_source_and_stay_ordered() {
    let doc = Document::parse(DOC).unwrap();
    let units = split_units(&doc);

    let mut previous_end = 0;
    for unit in &units {
        let range = unit.range();
        assert!(range.start >= previous_end, "units must not overlap");
        assert_eq!(unit.source(), &DOC[range.clone()]);
        assert_eq!(unit.key(), content_key(unit.source()));
        previous_end = range.end;
    }
    assert!(previous_end <= DOC.len());
}

#[test]
fn identical_content_shares_one_key() {
    let doc = Document::parse("重复段落\n\n重复段落\n").unwrap();
    let units = split_units(&doc);

    assert_eq!(units.len(), 2);
    assert_eq!(units[0].key(), units[1].key());
    assert_ne!(units[0].key(), content_key("别的内容"));
}

#[test]
fn empty_cache_marks_every_translatable_unit_missing() {
    let doc = Document::parse(DOC).unwrap();
    let units = split_units(&doc);

    let first = plan(&units, &TranslationCache::new());
    assert_eq!(first.missing, (0..6).collect::<Vec<_>>());
    assert!(first.hits.is_empty());
}

#[test]
fn cached_units_become_hits() {
    let doc = Document::parse(DOC).unwrap();
    let units = split_units(&doc);
    let mut cache = TranslationCache::new();
    cache.insert(units[0].key(), "标题的译文");
    cache.insert(units[1].key(), "正文段落的译文");

    let plan = plan(&units, &cache);
    assert_eq!(plan.hits, vec![0, 1]);
    assert_eq!(plan.missing, (2..6).collect::<Vec<_>>());
    assert_eq!(cache.get(units[0].key()), Some("标题的译文"));
}

#[test]
fn editing_one_block_invalidates_only_that_block() {
    let doc = Document::parse(DOC).unwrap();
    let units = split_units(&doc);
    let mut cache = TranslationCache::new();
    for unit in units.iter().filter(|unit| unit.is_translatable()) {
        cache.insert(unit.key(), format!("译文：{}", unit.source()));
    }
    assert!(plan(&units, &cache).missing.is_empty(), "全量翻译后无待译");

    // 只改一个段落：其余块键不变 → 仍命中缓存。
    let edited = Document::parse(&DOC.replace("正文段落", "改过的段落")).unwrap();
    let edited_units = split_units(&edited);
    let plan = plan(&edited_units, &cache);

    assert_eq!(plan.missing, vec![1]);
    assert_eq!(edited_units[1].source(), "改过的段落，含 **粗体**。");
    assert_eq!(plan.hits, vec![0, 2, 3, 4, 5]);
}

#[test]
fn reordering_blocks_keeps_translations_valid() {
    let doc = Document::parse("第一段\n\n第二段\n").unwrap();
    let units = split_units(&doc);
    let mut cache = TranslationCache::new();
    for unit in &units {
        cache.insert(unit.key(), "译文");
    }

    let reordered = Document::parse("第二段\n\n第一段\n").unwrap();
    let reordered_units = split_units(&reordered);
    let plan = plan(&reordered_units, &cache);

    assert!(plan.missing.is_empty(), "内容没变只是换了位置，译文仍有效");
    assert_eq!(plan.hits, vec![0, 1]);
}

#[test]
fn duplicate_blocks_are_queued_once() {
    let doc = Document::parse("重复段落\n\n重复段落\n\n别的段落\n").unwrap();
    let units = split_units(&doc);

    let plan = plan(&units, &TranslationCache::new());
    assert_eq!(plan.missing, vec![0, 2], "同内容只送译一次");
}

#[test]
fn cache_round_trips_through_disk() {
    let path = temp_path("round-trip");
    let mut cache = TranslationCache::new();
    cache.insert("键一", "译文一");
    cache.insert("键二", "译文二");
    cache.save(&path).unwrap();

    let loaded = TranslationCache::load(&path).unwrap();
    assert_eq!(loaded, cache);
    assert_eq!(loaded.get("键一"), Some("译文一"));
    assert_eq!(loaded.get("键二"), Some("译文二"));
    assert!(!loaded.is_empty());

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn missing_cache_file_loads_as_empty() {
    let path = temp_path("absent");
    let loaded = TranslationCache::load(&path).unwrap();

    assert!(loaded.is_empty());
    assert_eq!(loaded.get("任何键"), None);
}

#[test]
fn unknown_format_version_is_rejected() {
    let path = temp_path("version");
    std::fs::write(&path, r#"{"version":99,"entries":{}}"#).unwrap();

    let error = TranslationCache::load(&path).unwrap_err();
    assert!(
        matches!(
            error,
            CacheError::Version {
                found: 99,
                expected: 1
            }
        ),
        "{error}"
    );

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn corrupted_cache_file_is_rejected() {
    let path = temp_path("corrupt");
    std::fs::write(&path, "{ not json").unwrap();

    let error = TranslationCache::load(&path).unwrap_err();
    assert!(matches!(error, CacheError::Json(_)), "{error}");

    std::fs::remove_file(&path).unwrap();
}

#[test]
fn inline_extensions_keep_block_source_and_key() {
    let source = "段落含 ==高亮== 与 $x^2$ 公式。\n";
    let doc = Document::parse(source).unwrap();
    let units = split_units(&doc);
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].source(), "段落含 ==高亮== 与 $x^2$ 公式。");
    assert_eq!(
        units[0].key(),
        content_key("段落含 ==高亮== 与 $x^2$ 公式。")
    );
}
