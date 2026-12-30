//! `parse` 对外契约：CommonMark + GFM 解析、AST 结构与节点 ↔ 原文偏移（slice 方向）。

use aimio_markdown::parse::{Align, Document, Node, NodeKind};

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
fn dialect_subscript_superscript() {
    // Q-241·T6:单波浪下标 / 尖号上标(Obsidian 口径);双波浪仍为标准删除线。
    let doc = Document::parse("H~2~O 与 x^2^ 与 ~~del~~ 与 ~未配").unwrap();
    let sub = all_nodes(&doc)
        .into_iter()
        .find(|node| node.kind() == &NodeKind::Subscript)
        .expect("subscript node");
    assert_eq!(doc.slice(sub), "~2~");
    let sup = all_nodes(&doc)
        .into_iter()
        .find(|node| node.kind() == &NodeKind::Superscript)
        .expect("superscript node");
    assert_eq!(doc.slice(sup), "^2^");
    assert!(
        all_nodes(&doc)
            .iter()
            .any(|node| node.kind() == &NodeKind::Delete),
        "double tilde stays strikethrough"
    );
    assert_eq!(
        all_nodes(&doc)
            .iter()
            .filter(|node| node.kind() == &NodeKind::Subscript)
            .count(),
        1,
        "unpaired tilde stays literal"
    );
}

#[test]
fn dialect_subscript_rejects_blank_edges() {
    // 内容首尾空白不触发;未配对的字面保留。
    let doc = Document::parse("a~ 不配对 ~b 与 ~好~").unwrap();
    let subs: Vec<&Node> = all_nodes(&doc)
        .into_iter()
        .filter(|node| node.kind() == &NodeKind::Subscript)
        .collect();
    assert_eq!(subs.len(), 1, "only the clean pair matches");
    assert_eq!(doc.slice(subs[0]), "~好~");
}

#[test]
fn dialect_escaped_text_stays_whole() {
    // 转义定界符让 Text 值与原文切片不一致(markdown-rs 已解转义),整段保守字面、
    // 不进方言拆分——切片错位比漏一个方言标记严重。
    let doc = Document::parse("\\~真~转义\\~ 与 ~好~").unwrap();
    assert!(
        !all_nodes(&doc)
            .iter()
            .any(|node| node.kind() == &NodeKind::Subscript),
        "escaped segment must not be dialect-split"
    );
}

#[test]
fn dialect_unpaired_delimiters_parse_in_linear_time() {
    // 审计 45·2:大量未配对定界符不得退化为 O(n²)(4KB 单行旧实现 ~5.4s,8KB 可卡死数分钟)。
    let line = "~ ".repeat(4_000);
    let started = std::time::Instant::now();
    let doc = Document::parse(&line).expect("long unpaired delimiter line parses");
    let elapsed = started.elapsed();
    assert!(
        !all_nodes(&doc)
            .iter()
            .any(|node| node.kind() == &NodeKind::Subscript),
        "no pair on alternating delimiter/space line"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "unpaired delimiters must parse linearly, took {elapsed:?}"
    );
    // 配对规则不变:首个候选因边空白失败后不再误配更晚的候选。
    let doc = Document::parse("~a ~b~ 与 x^ y^ 与 ~好~").unwrap();
    let subs: Vec<&Node> = all_nodes(&doc)
        .into_iter()
        .filter(|node| node.kind() == &NodeKind::Subscript)
        .collect();
    assert_eq!(
        subs.iter().map(|node| doc.slice(node)).collect::<Vec<_>>(),
        vec!["~b~", "~好~"],
        "first valid close still pairs; no backtracking to later closes"
    );
}

#[test]
fn dialect_cjk_emphasis_rescues_punctuation_boundary() {
    // Q-241·T5:CommonMark flanking 对 CJK 标点失效场景的方言补判。
    let doc = Document::parse("**《女人啊》**MV 拉片总档\n\n:*“中文引号紧贴斜体”*测试。").unwrap();
    let strong = all_nodes(&doc)
        .into_iter()
        .find(|node| node.kind() == &NodeKind::Strong)
        .expect("dialect strong");
    assert_eq!(doc.slice(strong), "**《女人啊》**");
    let em = all_nodes(&doc)
        .into_iter()
        .find(|node| node.kind() == &NodeKind::Emphasis)
        .expect("dialect emphasis");
    assert_eq!(doc.slice(em), "*“中文引号紧贴斜体”*");
}

#[test]
fn dialect_cjk_emphasis_does_not_touch_plain_english() {
    // 标准已能解析的写法(含内容带 `*` 的)全部来自标准,方言不重复配对也不多产;
    // 内容尾空白不配对。
    let doc = Document::parse("a *plain* b 与 *混合*text 与 *star * 内* 与 *空 * 白*").unwrap();
    let slices: Vec<String> = all_nodes(&doc)
        .into_iter()
        .filter(|node| node.kind() == &NodeKind::Emphasis)
        .map(|node| doc.slice(node).to_owned())
        .collect();
    assert_eq!(
        slices,
        vec!["*plain*", "*混合*", "*star * 内*", "*空 * 白*"],
        "exactly the standard-parseable emphases, got {slices:?}"
    );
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
    assert!(matches!(kinds[0], NodeKind::Html { .. }));
}

#[test]
fn math_flow_and_text_parse_with_ranges() {
    let source = "$$\n\\frac{1}{2}\n$$\n\n行内 $E=mc^2$ 公式\n";
    let doc = Document::parse(source).unwrap();
    assert!(matches!(
        doc.blocks()[0].kind(),
        NodeKind::Math { value } if value.contains("\\frac{1}{2}")
    ));
    let inline = all_nodes(&doc)
        .into_iter()
        .find(|node| matches!(node.kind(), NodeKind::InlineMath { .. }))
        .expect("inline math");
    assert!(matches!(
        inline.kind(),
        NodeKind::InlineMath { value } if value == "E=mc^2"
    ));
    for node in all_nodes(&doc) {
        assert_eq!(doc.slice(node), &source[node.range()]);
    }
}

#[test]
fn inline_math_with_blank_edge_falls_back_to_literal_text() {
    // research 44·A1：解析库 math(text) 无边界规则，价格文本两侧 `$` 之间的
    // 空白边界会把中间中文吞进公式。按 GitHub 数学语法收紧：`$` 与内容紧贴
    // 才成公式，否则字面保留。
    let source = "午饭花了 $10 ,晚饭花了 $20 ,不应变斜体。\n";
    let doc = Document::parse(source).unwrap();
    assert!(
        !all_nodes(&doc)
            .iter()
            .any(|node| matches!(node.kind(), NodeKind::InlineMath { .. })),
        "loose edges must not form inline math"
    );
    assert_eq!(doc.slice(&doc.blocks()[0]), source.trim_end());
}

#[test]
fn inline_math_boundary_rules() {
    // 开边界空白 → 字面。
    let doc = Document::parse("前 $ x$ 后\n").unwrap();
    assert!(
        !all_nodes(&doc)
            .iter()
            .any(|node| matches!(node.kind(), NodeKind::InlineMath { .. }))
    );
    // 闭边界空白 → 字面。
    let doc = Document::parse("前 $x $ 后\n").unwrap();
    assert!(
        !all_nodes(&doc)
            .iter()
            .any(|node| matches!(node.kind(), NodeKind::InlineMath { .. }))
    );
    // 紧贴边界 → 正常公式。
    let doc = Document::parse("前 $E=mc^2$ 后\n").unwrap();
    assert!(
        all_nodes(&doc)
            .iter()
            .any(|node| matches!(node.kind(), NodeKind::InlineMath { value } if value == "E=mc^2"))
    );
    // 双美元行内公式定界显式，不受校验影响。
    let doc = Document::parse("前 $$ x $$ 后\n").unwrap();
    assert!(
        all_nodes(&doc).iter().any(
            |node| matches!(node.kind(), NodeKind::InlineMath { value } if value.trim() == "x")
        )
    );
}

#[test]
fn highlight_splits_text_and_keeps_offsets() {
    let source = "前 ==重点== 后 与 ==未闭合\n\n另一段 ==二== 结束\n";
    let doc = Document::parse(source).unwrap();
    let highlights: Vec<_> = all_nodes(&doc)
        .into_iter()
        .filter(|node| matches!(node.kind(), NodeKind::Highlight))
        .collect();
    assert_eq!(highlights.len(), 2);
    assert_eq!(doc.slice(highlights[0]), "==重点==");
    assert_eq!(doc.slice(&highlights[0].children()[0]), "重点");
    assert_eq!(doc.slice(highlights[1]), "==二==");
    assert!(doc.source().contains("==未闭合"));
    // 顶层块切片与拆分前一致，块切分/缓存键不受行内扩展影响。
    assert_eq!(doc.slice(&doc.blocks()[0]), "前 ==重点== 后 与 ==未闭合");
    for node in all_nodes(&doc) {
        let range = node.range();
        assert_eq!(
            doc.slice(node),
            &source[range.clone()],
            "range must slice back for {:?}",
            node.kind()
        );
    }
}

#[test]
fn highlight_does_not_cross_lines_or_escaped_text() {
    let doc = Document::parse("a ==x\ny== b").unwrap();
    assert!(!has_kind(&doc, &NodeKind::Highlight));

    let escaped = Document::parse("\\==x==").unwrap();
    assert!(!has_kind(&escaped, &NodeKind::Highlight));
    for node in all_nodes(&escaped) {
        assert_eq!(escaped.slice(node), &escaped.source()[node.range()]);
    }
}

#[test]
fn highlight_keeps_nested_inline_markup() {
    let source = "前 ==**粗体里的 加粗**== 后\n\n==*斜体* 与 `code`== 尾\n";
    let doc = Document::parse(source).unwrap();
    let highlights: Vec<_> = all_nodes(&doc)
        .into_iter()
        .filter(|node| matches!(node.kind(), NodeKind::Highlight))
        .collect();
    assert_eq!(highlights.len(), 2);
    assert_eq!(doc.slice(highlights[0]), "==**粗体里的 加粗**==");
    let strong = &highlights[0].children()[0];
    assert!(matches!(strong.kind(), NodeKind::Strong));
    assert_eq!(doc.slice(strong), "**粗体里的 加粗**");
    assert_eq!(doc.slice(&strong.children()[0]), "粗体里的 加粗");

    assert_eq!(doc.slice(highlights[1]), "==*斜体* 与 `code`==");
    assert!(
        highlights[1]
            .children()
            .iter()
            .any(|node| matches!(node.kind(), NodeKind::Emphasis))
    );
    assert!(
        highlights[1]
            .children()
            .iter()
            .any(|node| matches!(node.kind(), NodeKind::InlineCode { value } if value == "code"))
    );
    // 高亮外的普通文本切片仍正确；块切片与原文一致。
    let first_paragraph = doc.blocks()[0].children();
    assert!(matches!(
        first_paragraph[0].kind(),
        NodeKind::Text { value } if value == "前 "
    ));
    assert!(matches!(
        first_paragraph[2].kind(),
        NodeKind::Text { value } if value == " 后"
    ));
    for node in all_nodes(&doc) {
        assert_eq!(doc.slice(node), &source[node.range()]);
    }
}

#[test]
fn reference_definitions_resolve() {
    let source = "\
[链接][Ref] 和 ![图][IMG]。

[ref]: https://example.com \"标题\"
[img]: img.png
";
    let doc = Document::parse(source).unwrap();
    let link = doc.link_definition(" REF ").expect("link definition");
    assert_eq!(link.url, "https://example.com");
    assert_eq!(link.title.as_deref(), Some("标题"));
    let image = doc.link_definition("img").expect("image definition");
    assert_eq!(image.url, "img.png");
    assert!(doc.link_definition("missing").is_none());
}

/// 递归数树深(修复后树深有界,此递归安全)。
fn tree_depth(node: &aimio_markdown::parse::Node) -> usize {
    1 + node.children().iter().map(tree_depth).max().unwrap_or(0)
}

/// 超深嵌套不再栈溢出杀进程,子树折叠后所有节点范围仍切回原文(审计 18·1)。
#[test]
fn deeply_nested_document_folds_instead_of_overflowing() {
    let source = format!("{}x", "> ".repeat(1500));
    let doc = Document::parse(&source).expect("deep document parses");
    assert_eq!(doc.blocks().len(), 1);
    assert!(tree_depth(doc.root()) <= 300, "tree depth must be bounded");
    let mut stack = vec![doc.root()];
    while let Some(node) = stack.pop() {
        assert_eq!(doc.slice(node), &source[node.range()]);
        stack.extend(node.children().iter());
    }
}

/// 原始崩溃条件复现:2MiB 后台线程(宫格扫描的口径)解析 20k 层 blockquote。
/// 修复前此测试让测试进程直接 `STATUS_STACK_OVERFLOW`(栈溢出不是 panic)。
/// 20k 层才能在 2MiB 栈上压出上限处 mdast 子树的递归 drop(审计 20·1)。
#[test]
fn deep_parse_survives_a_small_stack_thread() {
    let source = format!("{}x", "> ".repeat(20_000));
    let handle = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || Document::parse(&source).is_ok())
        .expect("spawn");
    assert!(handle.join().expect("worker must not crash the process"));
}
