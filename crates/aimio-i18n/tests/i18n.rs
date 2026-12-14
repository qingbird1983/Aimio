//! `aimio-i18n` 对外契约：两语言齐全、占位符一致、`fill` 替换语义。

use aimio_i18n::{ALL, Locale, Text, fill, placeholders, tr};

#[test]
fn every_text_has_both_languages() {
    for text in ALL {
        for locale in [Locale::ZhCn, Locale::EnUs] {
            let value = tr(locale, *text);
            assert!(
                !value.trim().is_empty(),
                "{text:?} in {locale:?} must not be empty"
            );
        }
    }
}

#[test]
fn translations_differ_between_languages() {
    // 品牌名 / 纯符号 / 技术术语类文案可以相同，但整表逐条相同说明英文表没接上。
    const SHARED_TERMS: &[Text] = &[
        Text::SettingsApiKey,
        Text::ProviderDeepSeek,
        Text::ProviderOpenCodeGo,
    ];
    let same: Vec<Text> = ALL
        .iter()
        .copied()
        .filter(|text| !SHARED_TERMS.contains(text))
        .filter(|text| tr(Locale::ZhCn, *text) == tr(Locale::EnUs, *text))
        .collect();
    assert!(
        same.is_empty(),
        "unexpectedly identical across locales: {same:?}"
    );
}

#[test]
fn placeholders_match_across_languages() {
    for text in ALL {
        let zh = placeholders(tr(Locale::ZhCn, *text));
        let en = placeholders(tr(Locale::EnUs, *text));
        assert_eq!(zh, en, "{text:?} placeholder mismatch: zh={zh:?} en={en:?}");
    }
}

#[test]
fn fill_replaces_named_placeholders() {
    let filled = fill(
        tr(Locale::ZhCn, Text::TranslateDone),
        &[("done", "3"), ("total", "16")],
    );
    assert_eq!(filled, "翻译完成 3/16 段");

    let filled = fill(
        "{count} failed: {reason}",
        &[("count", "2"), ("reason", "timeout")],
    );
    assert_eq!(filled, "2 failed: timeout");
}

#[test]
fn fill_keeps_placeholders_without_arguments() {
    let filled = fill(
        tr(Locale::EnUs, Text::Exported),
        &[("path", "/tmp/a.zh.md")],
    );
    assert_eq!(filled, "Exported /tmp/a.zh.md");

    let untouched = fill(tr(Locale::ZhCn, Text::Exported), &[]);
    assert_eq!(untouched, "已导出 {path}");
}

#[test]
fn fill_does_not_let_arguments_inject_later_placeholders() {
    // 实参值必须原样落下:它里面的 `{b}` 不能被后面的实参替换(一次性扫描语义)。
    let filled = fill("{a}{b}", &[("a", "{b}"), ("b", "X")]);
    assert_eq!(filled, "{b}X");
}

#[test]
fn placeholders_are_listed_in_order_without_duplicates() {
    assert_eq!(
        placeholders("{a} 与 {b}，再看 {a}"),
        vec!["a".to_owned(), "b".to_owned()]
    );
    assert_eq!(placeholders("无占位符"), Vec::<String>::new());
    assert_eq!(placeholders("未闭合 {name"), Vec::<String>::new());
}

#[test]
fn every_template_placeholder_is_fillable() {
    // 占位符名只用字母数字与下划线，避免 `fill` 的 `{name}` 拼接出意外模式。
    for text in ALL {
        for locale in [Locale::ZhCn, Locale::EnUs] {
            for name in placeholders(tr(locale, *text)) {
                assert!(
                    name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
                    "{text:?} in {locale:?} has a non-identifier placeholder: {name}"
                );
            }
        }
    }
}
