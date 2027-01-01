//! Phase-30 M5：CJK 括号边界强调（调研 44 A3）重切契约。

use aimio_markdown::parse::{Document, Node, NodeKind};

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

fn slices(doc: &Document, kind: NodeKind) -> Vec<String> {
    all_nodes(doc)
        .into_iter()
        .filter(|node| node.kind() == &kind)
        .map(|node| doc.slice(node).to_owned())
        .collect()
}

fn assert_consistent(doc: &Document, source: &str) {
    for node in all_nodes(doc) {
        let range = node.range();
        assert_eq!(
            doc.slice(node),
            &source[range.clone()],
            "node {:?} range {range:?} must slice back to source",
            node.kind()
        );
        for pair in node.children().windows(2) {
            assert!(
                pair[0].range().end <= pair[1].range().start,
                "children must not overlap: {:?} {:?}",
                pair[0].range(),
                pair[1].range()
            );
        }
        for child in node.children() {
            assert!(
                child.range().start >= node.range().start && child.range().end <= node.range().end,
                "child {:?} escapes parent {:?}",
                child.range(),
                node.range()
            );
        }
    }
}

#[test]
fn a3_splits_adjacent_cjk_bracket_groups() {
    for source in [
        "**（括号边界）**与**【方括号边界】**",
        "**（括号边界）**与**【方括号边界】**后文",
        "前文**（括号边界）**与**【方括号边界】**后文",
        "**（括号边界）** 与 **【方括号边界】**",
    ] {
        let doc = Document::parse(source).unwrap();
        assert_eq!(
            slices(&doc, NodeKind::Strong),
            vec!["**（括号边界）**", "**【方括号边界】**"],
            "source: {source}"
        );
        assert!(
            all_nodes(&doc)
                .iter()
                .all(|node| !matches!(node.kind(), NodeKind::Strong)
                    || node
                        .children()
                        .iter()
                        .all(|child| !matches!(child.kind(), NodeKind::Strong))),
            "no nested Strong should remain for {source}"
        );
        assert_consistent(&doc, source);
    }
}

#[test]
fn a3_resplits_three_groups_and_trailing_chain() {
    for source in [
        "**（括号边界）**与**【方括号边界】**和**「第三组」**",
        "**（括号边界）**与**【方括号边界】**和**「第三组」**后文",
        "**（括号边界）**与**【方括号边界】**和**「第三组」**。",
    ] {
        let doc = Document::parse(source).unwrap();
        assert_eq!(
            slices(&doc, NodeKind::Strong),
            vec!["**（括号边界）**", "**【方括号边界】**", "**「第三组」**"],
            "source: {source}"
        );
        assert_consistent(&doc, source);
    }
    let doc =
        Document::parse("前文**（括号边界）**与**【方括号边界】**和**「第三组」**后文").unwrap();
    assert_eq!(
        slices(&doc, NodeKind::Strong),
        vec!["**（括号边界）**", "**【方括号边界】**", "**「第三组」**"]
    );
}

#[test]
fn a3_handles_emphasis_and_formatted_group_content() {
    let doc = Document::parse("*（括号边界）*与*【方括号边界】*").unwrap();
    assert_eq!(
        slices(&doc, NodeKind::Emphasis),
        vec!["*（括号边界）*", "*【方括号边界】*"]
    );
    let source = "*（A）*与*【B】*后文";
    let doc = Document::parse(source).unwrap();
    assert_eq!(slices(&doc, NodeKind::Emphasis), vec!["*（A）*", "*【B】*"]);
    assert_consistent(&doc, source);

    let source = "**（A *x* B）**与**【C】**";
    let doc = Document::parse(source).unwrap();
    assert_eq!(
        slices(&doc, NodeKind::Strong),
        vec!["**（A *x* B）**", "**【C】**"]
    );
    assert_eq!(slices(&doc, NodeKind::Emphasis), vec!["*x*"]);
    assert_consistent(&doc, source);
}

#[test]
fn a3_keeps_standard_and_unmatched_forms() {
    let source = "**a **b** c**";
    let doc = Document::parse(source).unwrap();
    assert_eq!(
        slices(&doc, NodeKind::Strong),
        vec!["**a **b** c**", "**b**"]
    );
    assert_consistent(&doc, source);

    let source = "a **b *c* d** e";
    let doc = Document::parse(source).unwrap();
    assert_eq!(slices(&doc, NodeKind::Strong), vec!["**b *c* d**"]);
    assert_eq!(slices(&doc, NodeKind::Emphasis), vec!["*c*"]);

    let source = "**《女人啊》**MV 拉片总档";
    let doc = Document::parse(source).unwrap();
    assert_eq!(slices(&doc, NodeKind::Strong), vec!["**《女人啊》**"]);
    assert_consistent(&doc, source);

    // `****` 标准未配对写法不被 A3 重切卷入（保持标准结果）。
    let source = "**（A）**与**【B】****（C）**";
    let doc = Document::parse(source).unwrap();
    assert_eq!(
        slices(&doc, NodeKind::Strong),
        vec!["**（A）**与**【B】****（C）**", "**与**"]
    );
    assert_consistent(&doc, source);
}
