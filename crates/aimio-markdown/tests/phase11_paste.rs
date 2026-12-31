//! Phase-11 W0 结构化粘贴测试（Markdown / TSV）。

use aimio_markdown::document::{
    Align, BlockKind, DocPos, DocSelection, EditError, EditKind, PlacePath, RichDoc, RichEditor,
    check_invariants, import, looks_structured_markdown, paste_markdown,
};

fn roundtrip(doc: &RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let exported = doc.export();
    let reimported = import(exported).unwrap_or_else(|error| panic!("{context}: {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: export={exported:?}"
    );
}

fn active(doc: &RichDoc) -> DocSelection {
    DocSelection::caret(doc.start_pos())
}

#[test]
fn structured_detection_is_conservative() {
    assert!(looks_structured_markdown("A\tB\n1\t2"));
    assert!(!looks_structured_markdown("A\tB\tC\n1\t2")); // 列数不一致
    assert!(!looks_structured_markdown("single\tline"));
    assert!(!looks_structured_markdown("# Title")); // 单行
    assert!(!looks_structured_markdown("- item"));
    assert!(looks_structured_markdown("# Title\n\nbody"));
    assert!(looks_structured_markdown("intro\n\n- one\n- two"));
    assert!(looks_structured_markdown("intro\n\n1. one\n2. two"));
    assert!(looks_structured_markdown("intro\n\n> quoted"));
    assert!(looks_structured_markdown(
        "intro\n\n```rust\nfn x() {}\n```"
    ));
    assert!(looks_structured_markdown(
        "| A | B |\n| --- | --- |\n| 1 | 2 |"
    ));
    assert!(!looks_structured_markdown("plain\n\nparagraphs"));
    assert!(!looks_structured_markdown("line one\nline two"));
    assert!(!looks_structured_markdown(""));
    assert!(!looks_structured_markdown("---\n\njust text"));
}

#[test]
fn paste_markdown_into_empty_document_builds_blocks() {
    let empty = import("").unwrap();
    let text = "# 标题\n\n- **粗** 项\n- 第二\n\n> 引用\n\n```rust\nlet x = 1;\n```\n";
    let plan = paste_markdown(&empty, &active(&empty), text).unwrap();
    assert_eq!(plan.kind, EditKind::Paste);
    let after = &plan.doc_after;
    let kinds: Vec<&BlockKind> = after.blocks.iter().map(|b| &b.kind).collect();
    assert!(matches!(kinds[0], BlockKind::Heading { level: 1 }));
    assert!(matches!(kinds[1], BlockKind::List { .. }));
    assert!(matches!(kinds[2], BlockKind::Blockquote { .. }));
    assert!(matches!(kinds[3], BlockKind::CodeBlock { lang: Some(l) } if l == "rust"));
    assert_eq!(after.export(), text.trim_end_matches('\n'));
    roundtrip(after, "paste mixed markdown empty doc");
    // 光标落片段末尾块末尾（代码块文本末尾）
    assert_eq!(
        plan.selection_after.caret,
        DocPos {
            block: after.blocks[3].id,
            path: PlacePath::Text,
            offset: after.blocks[3].text.text.len(),
        }
    );

    // 单行列表片段同样能还原为 List（直接调用）
    let plan = paste_markdown(&empty, &active(&empty), "- only").unwrap();
    assert!(matches!(
        plan.doc_after.blocks[0].kind,
        BlockKind::List { .. }
    ));
    assert_eq!(plan.doc_after.export(), "- only");
    roundtrip(&plan.doc_after, "paste single list line");
}

#[test]
fn paste_markdown_splits_current_paragraph_and_keeps_untouched_bytes() {
    let source = "Setext\n=====\n\nbody text\n\n| Keep | Raw |\n| --- | --- |\n| bytes | here |\n";
    let doc = import(source).unwrap();
    let body = &doc.blocks[1];
    let caret = DocSelection::caret(DocPos {
        block: body.id,
        path: PlacePath::Text,
        offset: "body".len(),
    });
    let plan = paste_markdown(&doc, &caret, "- one\n- two").unwrap();
    let after = &plan.doc_after;
    assert_eq!(
        after.export(),
        "Setext\n=====\n\nbody\n\n- one\n- two\n\n&#32;text\n\n| Keep | Raw |\n| --- | --- |\n| bytes | here |\n"
    );
    assert!(matches!(after.blocks[2].kind, BlockKind::List { .. }));
    assert!(matches!(after.blocks[3].kind, BlockKind::Paragraph));
    // 光标在片段末尾（列表末项段落末尾），不在尾段
    let list_end = plan.selection_after.caret.clone();
    assert_eq!(list_end.block, after.blocks[2].id);
    assert_eq!(list_end.offset, 3); // "two"
    roundtrip(after, "paste markdown splits paragraph");

    // RichEditor façade 一步撤销/重做
    let mut editor = RichEditor::from_source("aa\n\nbb\n").unwrap();
    editor.select_caret(editor.doc.start_pos());
    editor
        .paste_markdown("> quote\n\n> [!NOTE]\n> body")
        .unwrap();
    assert!(
        editor
            .doc
            .blocks
            .iter()
            .any(|block| matches!(block.kind, BlockKind::Blockquote { .. }))
    );
    assert!(editor.export().contains("> quote\n\n> [!NOTE]\n> body"));
    roundtrip(&editor.doc, "paste quote blocks");
    assert!(editor.undo());
    assert_eq!(editor.export(), "aa\n\nbb\n");
    assert!(editor.redo());
    assert!(
        editor
            .doc
            .blocks
            .iter()
            .any(|block| matches!(block.kind, BlockKind::Blockquote { .. }))
    );
}

#[test]
fn paste_tsv_builds_table_with_padding_and_replaces_selection() {
    let doc = import("hello\n").unwrap();
    let id = doc.blocks[0].id;
    let caret = DocSelection::caret(DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 2,
    });
    let plan = paste_markdown(&doc, &caret, "A\tB\r\n1\t2\r\n3\t4").unwrap();
    let after = &plan.doc_after;
    let table = after
        .blocks
        .iter()
        .find(|b| matches!(b.kind, BlockKind::Table { .. }))
        .expect("table");
    let BlockKind::Table {
        align,
        header,
        rows,
    } = &table.kind
    else {
        unreachable!()
    };
    assert_eq!(align, &vec![Align::None; 2]);
    assert_eq!(
        header.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(),
        vec!["A", "B"]
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[1].iter().map(|c| c.text.as_str()).collect::<Vec<_>>(),
        vec!["3", "4"]
    );
    assert_eq!(
        after.export(),
        "he\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |\n\nllo\n"
    );
    roundtrip(after, "paste tsv table");
    assert_eq!(plan.selection_after.caret.block, table.id);
    assert_eq!(plan.selection_after.caret.offset, 1); // 末格 "4" 末尾

    // 缺列补空（ragged）已随审计 27·6 移除：TSV 判定与解析单一真源
    // （列数一致才算 TSV 网格），ragged 走 Markdown 粘贴路径，见
    // `paste_mixed_tsv_with_heading_stays_markdown`。

    // 覆盖整篇文档选区：直接替换全部块
    let doc = import("old\n\nblocks\n").unwrap();
    let plan = paste_markdown(
        &doc,
        &DocSelection::new(doc.start_pos(), doc.end_pos()),
        "A\tB\n1\t2",
    )
    .unwrap();
    assert_eq!(plan.doc_after.blocks.len(), 1);
    assert!(matches!(
        plan.doc_after.blocks[0].kind,
        BlockKind::Table { .. }
    ));
    assert_eq!(
        plan.doc_after.export(),
        "| A | B |\n| --- | --- |\n| 1 | 2 |\n"
    );
    roundtrip(&plan.doc_after, "paste tsv replace all");

    // 空段占位替换：段落回车后空段中粘贴 TSV → 直接用表格替换空段
    let mut editor = RichEditor::from_source("x").unwrap();
    editor.select_caret(DocPos {
        block: editor.doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 1,
    });
    editor.enter(false).unwrap();
    assert_eq!(editor.doc_selection().caret.offset, 0);
    editor.paste_markdown("A\tB\n1\t2").unwrap();
    assert_eq!(editor.doc.blocks.len(), 2);
    assert!(matches!(editor.doc.blocks[1].kind, BlockKind::Table { .. }));
    assert_eq!(editor.export(), "x\n\n| A | B |\n| --- | --- |\n| 1 | 2 |");
    roundtrip(&editor.doc, "paste tsv into blank paragraph");
}

#[test]
fn paste_markdown_preserves_inline_marks_and_definitions_and_rejects_non_structured() {
    // 多块 Markdown 内的行内样式/公式对象保留
    let doc = import("").unwrap();
    let plan = paste_markdown(
        &doc,
        &active(&doc),
        "# Head\n\n**bold** and [link](https://e.com) and $x^2$\n\n[label]: https://def.test",
    )
    .unwrap();
    let after = &plan.doc_after;
    assert_eq!(after.blocks.len(), 3);
    assert!(matches!(after.blocks[2].kind, BlockKind::Definition { .. }));
    let para = &after.blocks[1].text;
    assert!(para.runs.iter().any(|run| run.marks.bold));
    assert!(para.runs.iter().any(|run| run.marks.link.is_some()));
    assert!(para.runs.iter().any(|run| matches!(
        run.marks.inline,
        Some(aimio_markdown::document::InlineObject::Math(_))
    )));
    roundtrip(after, "paste markdown inline + definition");

    let doc = import("abc\n").unwrap();
    let sel = active(&doc);
    // 纯文本/无结构 Markdown → Unsupported 回退普通粘贴
    assert!(matches!(
        paste_markdown(&doc, &sel, "just plain text"),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        paste_markdown(&doc, &sel, "**only bold**"),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        paste_markdown(&doc, &sel, "line one\nline two\nline three"),
        Err(EditError::Unsupported(_))
    ));
    // Frontmatter 拒绝
    assert!(matches!(
        paste_markdown(&doc, &sel, "---\ntitle: x\n---\n\nbody"),
        Err(EditError::Unsupported(_))
    ));
    // 空文本/U+FFFC 拒绝
    assert!(matches!(
        paste_markdown(&doc, &sel, ""),
        Err(EditError::InvalidText(_))
    ));
    assert!(matches!(
        paste_markdown(&doc, &sel, "# T\n\n\u{FFFC}"),
        Err(EditError::InvalidText(_))
    ));
    // 非顶层文本块位置拒绝
    let list = import("- item\n").unwrap();
    let list_caret = DocSelection::caret(DocPos {
        block: list.blocks[0].id,
        path: PlacePath::Child(0, Box::new(PlacePath::Child(0, Box::new(PlacePath::Text)))),
        offset: 0,
    });
    assert!(matches!(
        paste_markdown(&list, &list_caret, "- x\n- y"),
        Err(EditError::Unsupported(_))
    ));
    let table = import("| a |\n| --- |\n| x |\n").unwrap();
    let cell = DocSelection::caret(DocPos {
        block: table.blocks[0].id,
        path: PlacePath::Cell(1),
        offset: 0,
    });
    assert!(matches!(
        paste_markdown(&table, &cell, "A\tB\n1\t2"),
        Err(EditError::Unsupported(_))
    ));
    let code = import("```\ncode\n```\n").unwrap();
    assert!(matches!(
        paste_markdown(
            &code,
            &DocSelection::caret(DocPos {
                block: code.blocks[0].id,
                path: PlacePath::Text,
                offset: 0
            }),
            "- x\n- y"
        ),
        Err(EditError::Unsupported(_))
    ));
    let math = import("$$\nx\n$$\n").unwrap();
    assert!(matches!(
        paste_markdown(
            &math,
            &DocSelection::caret(DocPos {
                block: math.blocks[0].id,
                path: PlacePath::Text,
                offset: 0
            }),
            "- x\n- y"
        ),
        Err(EditError::Unsupported(_))
    ));
}

/// 审计 27·6：TSV 判定（`is_tsv_grid`）与解析（`parse_tsv_rows`）单一真源——
/// 带标题行 / 不齐整（ragged）内容不再整段误变表格，走 Markdown 粘贴路径。
#[test]
fn paste_mixed_tsv_with_heading_stays_markdown() {
    let doc = import("hello\n").unwrap();
    let id = doc.blocks[0].id;
    let caret = DocSelection::caret(DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 2,
    });

    // 标题行 + 不齐整 TSV：标题保持标题，tab 行保持文本段落
    let plan = paste_markdown(&doc, &caret, "# T\nA\tB\tC\n1\t2").unwrap();
    let after = &plan.doc_after;
    assert!(
        !after
            .blocks
            .iter()
            .any(|b| matches!(b.kind, BlockKind::Table { .. })),
        "mixed content must not become a table"
    );
    assert!(
        after
            .blocks
            .iter()
            .any(|b| matches!(b.kind, BlockKind::Heading { level: 1 })),
        "heading line stays a heading"
    );
    roundtrip(after, "mixed tsv with heading stays markdown");

    // 纯 ragged TSV（列数不一致）：与判定同源不再视为 TSV，且无 Markdown
    // 结构 → Unsupported，调用方回退普通纯文本粘贴
    assert!(matches!(
        paste_markdown(&doc, &caret, "A\tB\tC\n1\t2"),
        Err(EditError::Unsupported(_))
    ));
}
