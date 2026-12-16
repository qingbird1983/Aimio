//! `md_view` 单元测试（自主文件拆出，源文件 600 行上限，standards/08 §4）。

use super::*;

#[test]
fn row_spacing_reads_first_and_last_block() {
    let doc = Document::parse("# 标题\n\n正文。\n").expect("parse");
    let typo = ReadingStyle::with_defaults(false).typo;
    let spacing = row_spacing(&doc, &typo);
    // 首块 H1 使用页面标题规格，上间距为 0（页首留白由阅读容器给）。
    assert_eq!(spacing.before, 0.);
    assert_eq!(spacing.after, typo.block_gap);

    let empty = Document::parse("").expect("parse");
    assert_eq!(row_spacing(&empty, &typo), RowSpacing::default());
}
