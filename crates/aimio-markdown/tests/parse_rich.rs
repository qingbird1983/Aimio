use aimio_markdown::document::parse_rich;

#[test]
fn parse_rich_returns_document_and_footnote_index() {
    let (rich, footnotes) = parse_rich("正文[^b] 引用[^a]\n\n[^a]: A\n\n[^b]: B\n").expect("parse");
    assert_eq!(rich.blocks.len(), 3);
    assert_eq!(footnotes.number("b"), Some(1));
    assert_eq!(footnotes.number("a"), Some(2));
    assert_eq!(footnotes.def_block(1), Some(2));
}

#[test]
fn parse_rich_rejects_nothing_for_plain_markdown() {
    let (rich, footnotes) = parse_rich("普通正文").expect("parse");
    assert_eq!(rich.blocks.len(), 1);
    assert!(footnotes.is_empty());
}
