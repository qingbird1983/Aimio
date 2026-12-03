//! 对照视图与导出的对外契约。

use loommd_i18n::Locale;
use loommd_md::Document;
use loommd_translate::{
    TRANSLATE_LINK_PREFIX, TranslationCache, ViewMode, export_translation, render_view, split_units,
};

const DOC: &str = "\
# 标题

正文段落。

```rust
fn main() {}
```
";

fn setup() -> (
    Document,
    Vec<loommd_translate::TranslationUnit>,
    TranslationCache,
) {
    let doc = Document::parse(DOC).unwrap();
    let units = split_units(&doc);
    (doc, units, TranslationCache::new())
}

#[test]
fn both_mode_shows_source_then_quoted_translation() {
    let (doc, units, mut cache) = setup();
    cache.insert(units[0].key(), "标题译文");
    cache.insert(units[1].key(), "正文译文\n第二行");

    let view = render_view(doc.source(), &units, &cache, ViewMode::Both, Locale::ZhCn);

    assert!(view.contains("# 标题\n\n> 标题译文"));
    assert!(view.contains("正文段落。\n\n> 正文译文\n> 第二行"));
    // 原样保留块不动。
    assert!(view.contains("```rust\nfn main() {}\n```"));
}

#[test]
fn both_mode_offers_translate_link_for_untranslated_unit() {
    let (doc, units, cache) = setup();

    let view = render_view(doc.source(), &units, &cache, ViewMode::Both, Locale::ZhCn);

    assert!(view.contains("未翻译 · [翻译此段]("));
    assert!(view.contains(&format!("{TRANSLATE_LINK_PREFIX}{}", units[0].key())));
    assert!(view.contains(&format!("{TRANSLATE_LINK_PREFIX}{}", units[1].key())));
    // 代码块是原样保留块，不给翻译入口。
    assert!(!view.contains(&format!("{TRANSLATE_LINK_PREFIX}{}", units[2].key())));
}

#[test]
fn translation_only_replaces_translated_units_and_keeps_others() {
    let (doc, units, mut cache) = setup();
    cache.insert(units[1].key(), "正文译文");

    let view = render_view(
        doc.source(),
        &units,
        &cache,
        ViewMode::TranslationOnly,
        Locale::ZhCn,
    );

    assert!(view.contains("正文译文"));
    assert!(!view.contains("正文段落。"), "已译段落不再出现原文");
    assert!(view.contains("# 标题"), "未译段落保留原文");
    assert!(
        view.contains("```rust\nfn main() {}\n```"),
        "代码块原样保留"
    );
}

#[test]
fn source_only_returns_the_document_unchanged() {
    let (doc, units, mut cache) = setup();
    cache.insert(units[0].key(), "标题译文");

    assert_eq!(
        render_view(
            doc.source(),
            &units,
            &cache,
            ViewMode::SourceOnly,
            Locale::ZhCn
        ),
        DOC
    );
}

#[test]
fn gaps_between_units_are_preserved() {
    let (doc, units, mut cache) = setup();
    for unit in &units {
        cache.insert(unit.key(), "译文");
    }

    let view = render_view(
        doc.source(),
        &units,
        &cache,
        ViewMode::TranslationOnly,
        Locale::ZhCn,
    );

    // 单元之间的空行仍在，文档结构不被压平。
    assert!(view.contains("译文\n\n译文"));
    assert!(view.ends_with("```\n"));
}

#[test]
fn export_is_translation_only_and_never_touches_the_source() {
    let (doc, units, mut cache) = setup();
    cache.insert(units[0].key(), "标题译文");

    let exported = export_translation(doc.source(), &units, &cache, Locale::ZhCn);

    assert_eq!(
        exported,
        render_view(
            doc.source(),
            &units,
            &cache,
            ViewMode::TranslationOnly,
            Locale::ZhCn
        )
    );
    assert!(exported.contains("标题译文"));
    // 原文文档本身没有被改写。
    assert_eq!(doc.source(), DOC);
}

#[test]
fn untranslated_hint_follows_the_locale() {
    let (doc, units, cache) = setup();

    let zh = render_view(doc.source(), &units, &cache, ViewMode::Both, Locale::ZhCn);
    let en = render_view(doc.source(), &units, &cache, ViewMode::Both, Locale::EnUs);

    assert!(zh.contains("未翻译 · [翻译此段]("), "{zh}");
    assert!(
        en.contains("Not translated · [Translate this block]("),
        "{en}"
    );
    // 链接前缀与内容键不受语言影响。
    assert!(en.contains(&format!("{TRANSLATE_LINK_PREFIX}{}", units[0].key())));
}
