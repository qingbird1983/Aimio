//! 审计 45·16 免费源 markup 回归（自 markup.rs 拆出守 600 行门禁）。

use super::*;

#[test]
fn long_segment_split_keeps_boundary_whitespace_in_identity_restore() {
    // 审计 45·16：切点空白抽成 Keep，identity 往返不得丢空格（此前 200 词丢 1 字节）。
    let source = format!("{}\n", "word ".repeat(200));
    let prepared = prepare(&source);
    assert!(prepared.texts().len() > 1);
    assert!(
        prepared
            .texts()
            .iter()
            .all(|text| !text.ends_with(' ') && !text.starts_with(' ')),
        "boundary whitespace hoisted to Keep: {:?}",
        prepared.texts()
    );
    let identity: Vec<String> = prepared.texts().to_vec();
    let restored = prepared.restore(&identity).expect("restore");
    assert_eq!(
        restored, source,
        "identity translation must not drop spaces"
    );
}

#[test]
fn nested_and_badge_link_targets_are_not_translated() {
    let badge = "Click [![Build](badge.svg)](other.md) now.\n";
    let prepared = prepare(badge);
    assert!(
        prepared
            .texts()
            .iter()
            .all(|text| !text.contains("other.md") && !text.contains("badge.svg")),
        "link targets must not be translated: {:?}",
        prepared.texts()
    );
    let filled: Vec<String> = prepared.texts().iter().map(|_| "译".to_owned()).collect();
    let restored = prepared.restore(&filled).expect("restore");
    assert!(restored.contains("](badge.svg)](other.md)"), "{restored}");

    let nested = "See [foo [bar]](other.md) here.\n";
    let prepared = prepare(nested);
    assert!(
        prepared
            .texts()
            .iter()
            .all(|text| !text.contains("other.md")),
        "nested link target must not be translated: {:?}",
        prepared.texts()
    );
    assert!(
        prepared.texts().iter().any(|text| text.contains("bar")),
        "label text stays translatable: {:?}",
        prepared.texts()
    );
    let filled: Vec<String> = prepared.texts().iter().map(|_| "译".to_owned()).collect();
    let restored = prepared.restore(&filled).expect("restore");
    assert!(restored.contains("](other.md)"), "{restored}");
}
