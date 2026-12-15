//! W4 回归：`==高亮==` / 脚注 / 引用式链接的解析扩展不改变块切分与缓存键。

use aimio_i18n::Locale;
use aimio_md::Document;
use aimio_translate::{TranslationCache, ViewMode, content_key, render_view, split_units};

const SOURCE: &str = "\
前 ==重点高亮== 与 [示例][ref] 和脚注[^note]。

[ref]: https://example.com

[^note]: 脚注内容
";

#[test]
fn extended_inline_nodes_keep_unit_split_and_cache_keys() {
    let doc = Document::parse(SOURCE).expect("parses");
    let units = split_units(&doc);
    let first = &units[0];
    assert_eq!(
        first.source(),
        "前 ==重点高亮== 与 [示例][ref] 和脚注[^note]。"
    );
    assert_eq!(first.key(), content_key(first.source()));
    assert_eq!(doc.slice(&doc.blocks()[0]), first.source());

    let footnote = units
        .iter()
        .find(|unit| unit.source() == "脚注内容")
        .expect("footnote paragraph stays its own unit");
    assert_eq!(footnote.key(), content_key("脚注内容"));

    // 仅原文视图逐字节不变。
    let view = render_view(
        SOURCE,
        &units,
        &TranslationCache::new(),
        ViewMode::SourceOnly,
        Locale::ZhCn,
    );
    assert_eq!(view, SOURCE);

    // 对照视图保留原文标记，译文按块回填。
    let mut cache = TranslationCache::new();
    cache.insert(first.key(), "译文");
    let both = render_view(SOURCE, &units, &cache, ViewMode::Both, Locale::ZhCn);
    assert!(both.contains("==重点高亮=="), "{both}");
    assert!(both.contains("> 译文"), "{both}");
}
