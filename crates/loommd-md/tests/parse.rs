//! `loommd-md` 对外契约：CommonMark + GFM 解析与偏移双向定位。

use loommd_md::{Align, Document, Node, NodeKind};

fn walk<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
    out.push(node);
    for child in node.children() {
        walk(child, out);
    }
}

fn all_nodes(doc: &Document) -> Vec<&Node> {
    let mut out = Vec::new();
    walk(doc.root(), &mut out);
    out
}

fn has_kind(doc: &Document, expected: &NodeKind) -> bool {
    all_nodes(doc).iter().any(|node| node.kind() == expected)
}

const COMMONMARK: &str = "\
# 一级标题

段落含 **粗体**、*斜体*、`行内代码`、[链接](https://example.com) 与 ![图](img.png)。

- 无序项
- 另一项

1. 有序项

> 引用

```rust
fn main() {}
```

---

<div>html</div>

[ref]: https://example.com \"标题\"
";

#[test]
fn commonmark_block_sequence() {
    let doc = Document::parse(COMMONMARK).unwrap();
    let kinds: Vec<&NodeKind> = doc.blocks().iter().map(Node::kind).collect();

    assert!(matches!(kinds[0], NodeKind::Heading { depth: 1 }));
    assert_eq!(kinds[1], &NodeKind::Paragraph);
    assert!(matches!(
        kinds[2],
        NodeKind::List {
            ordered: false,
            start: None,
            ..
        }
    ));
    assert!(matches!(
        kinds[3],
        NodeKind::List {
            ordered: true,
            start: Some(1),
            ..
        }
    ));
    assert_eq!(kinds[4], &NodeKind::Blockquote);
    assert!(matches!(kinds[5], NodeKind::Code { lang: Some(_), .. }));
    assert_eq!(kinds[6], &NodeKind::ThematicBreak);
    assert!(matches!(kinds[7], NodeKind::Html { .. }));
    assert!(matches!(kinds[8], NodeKind::Definition { .. }));
    assert_eq!(kinds.len(), 9);
}

#[test]
fn commonmark_inline_nodes() {
    let doc = Document::parse(COMMONMARK).unwrap();

    assert!(has_kind(&doc, &NodeKind::Strong));
    assert!(has_kind(&doc, &NodeKind::Emphasis));
    assert!(has_kind(
        &doc,
        &NodeKind::InlineCode {
            value: "行内代码".to_owned()
        }
    ));
    assert!(has_kind(
        &doc,
        &NodeKind::Link {
            url: "https://example.com".to_owned(),
            title: None
        }
    ));
    assert!(has_kind(
        &doc,
        &NodeKind::Image {
            alt: "图".to_owned(),
            url: "img.png".to_owned(),
            title: None
        }
    ));
}

#[test]
fn code_block_keeps_language_and_content() {
    let doc = Document::parse(COMMONMARK).unwrap();
    let code = doc
        .blocks()
        .iter()
        .find_map(|block| match block.kind() {
            NodeKind::Code { lang, value } => Some((lang.clone(), value.clone())),
            _ => None,
        })
        .expect("fenced code block");

    assert_eq!(code.0.as_deref(), Some("rust"));
    // 解析库的 value 不带结尾换行。
    assert_eq!(code.1, "fn main() {}");
}

#[test]
fn gfm_table_alignment_and_shape() {
    let source = "| 左 | 中 | 右 |\n| :-- | :-: | --: |\n| a | b | c |\n";
    let doc = Document::parse(source).unwrap();

    let table = &doc.blocks()[0];
    assert_eq!(
        table.kind(),
        &NodeKind::Table {
            align: vec![Align::Left, Align::Center, Align::Right]
        }
    );
    assert_eq!(table.children().len(), 2, "表头行 + 数据行");
    assert_eq!(table.children()[0].kind(), &NodeKind::TableRow);
    assert_eq!(table.children()[0].children().len(), 3);
    assert_eq!(
        table.children()[0].children()[0].kind(),
        &NodeKind::TableCell
    );
    // 单元格范围含管道符与空格；纯内容范围取其文本子节点。
    let cell = &table.children()[1].children()[2];
    assert_eq!(doc.slice(cell), "| c |");
    assert_eq!(doc.slice(&cell.children()[0]), "c");
}

#[test]
fn gfm_task_list_items() {
    let source = "- [x] 完成\n- [ ] 未完成\n- 普通项\n";
    let doc = Document::parse(source).unwrap();

    let items: Vec<Option<bool>> = doc.blocks()[0]
        .children()
        .iter()
        .map(|item| match item.kind() {
            NodeKind::ListItem { checked, .. } => *checked,
            other => panic!("expected list item, got {other:?}"),
        })
        .collect();
    assert_eq!(items, vec![Some(true), Some(false), None]);
}

#[test]
fn gfm_strikethrough() {
    let doc = Document::parse("~~删除~~ 保留").unwrap();
    let delete = all_nodes(&doc)
        .into_iter()
        .find(|node| node.kind() == &NodeKind::Delete)
        .expect("delete node");

    assert_eq!(doc.slice(delete), "~~删除~~");
}

#[test]
fn gfm_footnote_definition_and_reference() {
    let source = "正文带脚注[^note]。\n\n[^note]: 脚注内容\n";
    let doc = Document::parse(source).unwrap();

    let reference = all_nodes(&doc)
        .into_iter()
        .find(|node| matches!(node.kind(), NodeKind::FootnoteReference { .. }))
        .expect("footnote reference");
    assert!(matches!(
        reference.kind(),
        NodeKind::FootnoteReference { identifier, .. } if identifier == "note"
    ));

    let definition = doc
        .blocks()
        .iter()
        .find(|block| matches!(block.kind(), NodeKind::FootnoteDefinition { .. }))
        .expect("footnote definition");
    assert!(matches!(
        definition.kind(),
        NodeKind::FootnoteDefinition { identifier, .. } if identifier == "note"
    ));
    assert_eq!(doc.slice(definition), "[^note]: 脚注内容");
}

#[test]
fn gfm_autolink_literal() {
    let doc = Document::parse("见 https://example.com 了解").unwrap();
    assert!(has_kind(
        &doc,
        &NodeKind::Link {
            url: "https://example.com".to_owned(),
            title: None
        }
    ));
}

#[test]
fn every_node_range_slices_back_to_source() {
    let source = format!("{COMMONMARK}\n| a | b |\n| - | - |\n| 1 | 2 |\n");
    let doc = Document::parse(&source).unwrap();

    for node in all_nodes(&doc) {
        let range = node.range();
        assert!(range.end <= source.len(), "{:?} {range:?}", node.kind());
        assert_eq!(
            doc.slice(node),
            &source[range],
            "range must slice back to source for {:?}",
            node.kind()
        );
    }
}

#[test]
fn offset_resolves_to_enclosing_nodes() {
    let source = "前缀 **中文粗体** 后缀\n";
    let doc = Document::parse(source).unwrap();

    // 原文偏移 → 最深节点：落在「中文粗体」内部。
    let bold = all_nodes(&doc)
        .into_iter()
        .find(|node| node.kind() == &NodeKind::Strong)
        .expect("strong node");
    let inside = bold.range().start + 3;
    let resolved = doc.node_at(inside).expect("node at offset");
    assert!(matches!(resolved.kind(), NodeKind::Text { .. }));
    assert!(resolved.range().contains(&inside));

    // 原文偏移 → 顶层块：同一偏移落在唯一段落里。
    assert_eq!(doc.block_at(inside), Some(&doc.blocks()[0]));

    // 双向：节点范围的两端都能反查回该节点或其后代。
    for node in all_nodes(&doc) {
        let range = node.range();
        if range.is_empty() {
            continue;
        }
        let resolved = doc.node_at(range.start).expect("node at range start");
        assert!(
            resolved.range().start >= range.start && resolved.range().end <= range.end,
            "{:?} must resolve inside its own range",
            node.kind()
        );
    }
}

#[test]
fn multibyte_offsets_are_byte_based() {
    let source = "标题\n\n中文段落与 emoji 🚀 混排\n";
    let doc = Document::parse(source).unwrap();
    let paragraph = &doc.blocks()[1];

    assert_eq!(doc.slice(paragraph), "中文段落与 emoji 🚀 混排");
    // 「中」占 3 字节：偏移 4 是段落起点，偏移 5 落在「中」内部，仍应命中同一文本节点。
    let text = doc.node_at(paragraph.range().start + 1).expect("text node");
    assert!(matches!(text.kind(), NodeKind::Text { .. }));
    assert_eq!(text.range(), paragraph.range());
    // 越界与末尾偏移不归属任何节点。
    assert!(doc.node_at(source.len()).is_none());
    assert!(doc.block_at(source.len()).is_none());
}

#[test]
fn empty_source_has_no_blocks() {
    let doc = Document::parse("").unwrap();
    assert!(doc.blocks().is_empty());
    assert_eq!(doc.root().range(), 0..0);
}

#[test]
fn crlf_source_keeps_offsets_on_source_bytes() {
    let source = "# 标题\r\n\r\n正文\r\n";
    let doc = Document::parse(source).unwrap();

    assert_eq!(doc.blocks().len(), 2);
    assert_eq!(doc.slice(&doc.blocks()[1]), "正文");
}

#[test]
fn frontmatter_is_its_own_block() {
    let source = "---\ntitle: 示例\ntags: a, b\n---\n\n# 标题\n";
    let doc = Document::parse(source).unwrap();

    assert!(matches!(
        doc.blocks()[0].kind(),
        NodeKind::Yaml { value } if value == "title: 示例\ntags: a, b"
    ));
    assert_eq!(
        doc.slice(&doc.blocks()[0]),
        "---\ntitle: 示例\ntags: a, b\n---"
    );
    assert!(matches!(
        doc.blocks()[1].kind(),
        NodeKind::Heading { depth: 1 }
    ));
}

#[test]
fn html_img_parses_as_html_block() {
    let doc = Document::parse("<img src=\"Icon.png\" alt=\"图标\" width=\"240\">").unwrap();
    let kinds: Vec<_> = doc.blocks().iter().map(Node::kind).collect();
    println!("{kinds:?}");
    assert!(matches!(kinds[0], NodeKind::Html { .. }));
}
