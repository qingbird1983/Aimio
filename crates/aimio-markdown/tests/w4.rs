//! W4 规则测试：表格行列/对齐、源码框编辑与代码块语言。

use aimio_markdown::document::{
    Align, BlockKind, DocPos, DocSelection, EditError, EditKind, InlineObject, PlacePath, RichDoc,
    RichEditor, TableEdit, check_invariants, edit_table, import, set_code_language,
    set_inline_image, set_inline_math, set_source_block,
};

fn roundtrip(doc: &RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let text = doc.export();
    let reimported = import(text).unwrap_or_else(|error| panic!("{context}: reimport: {error}"));
    check_invariants(&reimported)
        .unwrap_or_else(|error| panic!("{context}: reimport invariants: {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: semantic mismatch\nexport:\n{text}\nblocks: {:#?}",
        doc.blocks
    );
}

fn first_cell(doc: &RichDoc, top: usize) -> DocPos {
    DocPos {
        block: doc.blocks[top].id,
        path: PlacePath::Cell(0),
        offset: 0,
    }
}

#[test]
fn table_rows_columns_and_alignment_roundtrip() {
    let source = "| A | B |\n| :--- | ---: |\n| 1 | 2 |\n\nTail\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    let table_id = editor.doc.blocks[0].id;
    editor.select_caret(first_cell(&editor.doc, 0));

    // 表头下方插入行、上方/下方插入体行。
    editor
        .edit_table(table_id, 0, 1, TableEdit::InsertRowBelow)
        .unwrap();
    assert_eq!(
        editor.export(),
        "| A | B |\n| :--- | ---: |\n|  |  |\n| 1 | 2 |\n\nTail\n"
    );
    assert_eq!(
        editor.doc_selection().caret,
        DocPos {
            block: table_id,
            path: PlacePath::Cell(3),
            offset: 0
        }
    );
    roundtrip(&editor.doc, "insert row below header");
    editor
        .edit_table(table_id, 2, 0, TableEdit::InsertRowAbove)
        .unwrap();
    assert_eq!(
        editor.export(),
        "| A | B |\n| :--- | ---: |\n|  |  |\n|  |  |\n| 1 | 2 |\n\nTail\n"
    );
    roundtrip(&editor.doc, "insert row above body");
    editor
        .edit_table(table_id, 1, 0, TableEdit::InsertRowBelow)
        .unwrap();
    assert_eq!(editor.doc.blocks[0].children.len(), 0);
    assert_eq!(
        editor.export(),
        "| A | B |\n| :--- | ---: |\n|  |  |\n|  |  |\n|  |  |\n| 1 | 2 |\n\nTail\n"
    );
    editor
        .edit_table(table_id, 2, 1, TableEdit::DeleteRow)
        .unwrap();
    assert_eq!(
        editor.export(),
        "| A | B |\n| :--- | ---: |\n|  |  |\n|  |  |\n| 1 | 2 |\n\nTail\n"
    );
    assert!(editor.export().ends_with("\n\nTail\n"));
    roundtrip(&editor.doc, "delete row");

    // 列增删保持每行/对齐列数一致。
    editor
        .edit_table(table_id, 0, 1, TableEdit::InsertColRight)
        .unwrap();
    assert_eq!(
        editor.export(),
        "| A | B |  |\n| :--- | ---: | --- |\n|  |  |  |\n|  |  |  |\n| 1 | 2 |  |\n\nTail\n"
    );
    roundtrip(&editor.doc, "insert column right");
    editor
        .edit_table(table_id, 0, 0, TableEdit::InsertColLeft)
        .unwrap();
    assert_eq!(
        editor.export(),
        "|  | A | B |  |\n| --- | :--- | ---: | --- |\n|  |  |  |  |\n|  |  |  |  |\n|  | 1 | 2 |  |\n\nTail\n"
    );
    roundtrip(&editor.doc, "insert column left");
    editor
        .edit_table(table_id, 1, 2, TableEdit::DeleteCol)
        .unwrap();
    assert_eq!(
        editor.export(),
        "|  | A |  |\n| --- | :--- | --- |\n|  |  |  |\n|  |  |  |\n|  | 1 |  |\n\nTail\n"
    );
    assert!(editor.export().ends_with("\n\nTail\n"));
    roundtrip(&editor.doc, "delete column");

    // 列对齐修改。
    editor
        .edit_table(table_id, 0, 0, TableEdit::SetAlign(Align::Center))
        .unwrap();
    assert!(
        editor
            .export()
            .starts_with("|  | A |  |\n| :---: | :--- | --- |")
    );
    roundtrip(&editor.doc, "set alignment");

    // 撤销/重做精确还原。
    let before = editor.export().to_owned();
    assert!(editor.undo());
    assert_ne!(editor.export(), before);
    assert!(editor.redo());
    assert_eq!(editor.export(), before);
}

#[test]
fn table_edits_reject_invalid_headers_columns_and_ranges() {
    let doc = import("| A | B |\n| --- | --- |\n| 1 | 2 |\n").unwrap();
    let id = doc.blocks[0].id;
    let sel = DocSelection::caret(first_cell(&doc, 0));
    assert!(matches!(
        edit_table(&doc, id, 0, 0, TableEdit::DeleteRow, &sel),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        edit_table(&doc, id, 0, 0, TableEdit::InsertRowAbove, &sel),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        edit_table(&doc, id, 9, 0, TableEdit::DeleteRow, &sel),
        Err(EditError::InvalidPosition(_))
    ));
    assert!(matches!(
        edit_table(&doc, id, 0, 5, TableEdit::SetAlign(Align::Left), &sel),
        Err(EditError::InvalidPosition(_))
    ));
    let single = import("| A |\n| --- |\n").unwrap();
    let sid = single.blocks[0].id;
    let ssel = DocSelection::caret(first_cell(&single, 0));
    assert!(matches!(
        edit_table(&single, sid, 0, 0, TableEdit::DeleteCol, &ssel),
        Err(EditError::Unsupported(_))
    ));
    // 正文块不是表格。
    assert!(matches!(
        edit_table(&doc, 999, 0, 0, TableEdit::DeleteRow, &sel),
        Err(EditError::InvalidPosition(_))
    ));
    check_invariants(&doc).unwrap();
}

#[test]
fn source_block_edits_keep_neighbors_and_undo() {
    let source = "$$\nx^2\n$$\n\n<div>hi</div>\n\nTail\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    let math_id = editor.doc.blocks[0].id;
    let html_id = editor.doc.blocks[1].id;
    let math_len = "x^2".len();
    editor
        .edit_source_block(math_id, "a+b", math_len, EditKind::Typing)
        .unwrap();
    assert!(
        editor
            .export()
            .starts_with("$$\na+b\n$$\n\n<div>hi</div>\n\nTail\n")
    );
    assert_eq!(
        editor.doc_selection().caret,
        DocPos {
            block: math_id,
            path: PlacePath::Text,
            offset: 3
        }
    );
    roundtrip(&editor.doc, "edit math source");
    // 连续源码输入合并为一步 Typing；未编辑 HTML/Tail 原字节保留。
    editor
        .edit_source_block(math_id, "a+bc", 4, EditKind::Typing)
        .unwrap();
    assert!(editor.export().contains("<div>hi</div>"));
    assert!(editor.export().ends_with("\n\nTail\n"));
    roundtrip(&editor.doc, "continue math source");
    assert!(editor.export().starts_with("$$\na+bc\n$$\n"));

    editor
        .edit_source_block(html_id, "<div>hello</div>", 16, EditKind::Paste)
        .unwrap();
    assert!(
        editor
            .export()
            .starts_with("$$\na+bc\n$$\n\n<div>hello</div>\n\nTail\n")
    );
    roundtrip(&editor.doc, "edit html source");
    assert!(editor.undo());
    assert!(editor.export().contains("<div>hi</div>"));
    assert!(editor.export().starts_with("$$\na+bc\n$$\n"));
    // 两次连续 Typing 合并为一步：再撤销回原始文档。
    assert!(editor.undo());
    assert_eq!(editor.export(), source);
    assert!(editor.redo());
    assert!(editor.export().starts_with("$$\na+bc\n$$"));
    assert!(editor.export().contains("<div>hi</div>"));
    assert!(editor.redo());
    assert!(editor.export().contains("<div>hello</div>"));

    // 非字符边界/越界/不支持块类型拒绝。
    let doc = import("$$\nx\n$$\n").unwrap();
    let mid = doc.blocks[0].id;
    assert!(matches!(
        set_source_block(&doc, mid, "中文", 1, EditKind::Typing),
        Err(EditError::InvalidPosition(_))
    ));
    let raw = import("plain\n").unwrap();
    let pid = raw.blocks[0].id;
    assert!(matches!(
        set_source_block(&raw, pid, "x", 0, EditKind::Typing),
        Err(EditError::Unsupported(_))
    ));
}

#[test]
fn inline_image_and_math_objects_edit_and_roundtrip() {
    let source = "Use $x^2$ and ![alt](pic.png \"t\") here.\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    let block = &editor.doc.blocks[0];
    let math = block
        .text
        .runs
        .iter()
        .find(|run| matches!(run.marks.inline, Some(InlineObject::Math(_))))
        .unwrap();
    let math_pos = DocPos {
        block: block.id,
        path: PlacePath::Text,
        offset: math.range.start,
    };
    let image = block
        .text
        .runs
        .iter()
        .find(|run| matches!(run.marks.inline, Some(InlineObject::Image { .. })))
        .unwrap();
    let image_pos = DocPos {
        block: block.id,
        path: PlacePath::Text,
        offset: image.range.end,
    };
    editor.set_inline_math(&math_pos, "a+b").unwrap();
    assert_eq!(editor.doc_selection().caret, math_pos);
    editor
        .set_inline_image(&image_pos, "https://e.test/new.png", "new alt")
        .unwrap();
    let exported = editor.export().to_owned();
    assert_eq!(
        exported,
        "Use $a+b$ and ![new alt](https://e.test/new.png \"t\") here.\n"
    );
    roundtrip(&editor.doc, "inline object edit");
    assert!(editor.undo());
    assert!(editor.export().contains("![alt](pic.png \"t\")"));
    assert!(editor.undo());
    assert_eq!(editor.export(), source);

    // 错误类型/空值/非对象位置拒绝。
    let doc = import(source).unwrap();
    let b = &doc.blocks[0];
    let math_run = b
        .text
        .runs
        .iter()
        .find(|run| matches!(run.marks.inline, Some(InlineObject::Math(_))))
        .unwrap();
    let img_run = b
        .text
        .runs
        .iter()
        .find(|run| matches!(run.marks.inline, Some(InlineObject::Image { .. })))
        .unwrap();
    let math_pos = DocPos {
        block: b.id,
        path: PlacePath::Text,
        offset: math_run.range.start,
    };
    let img_pos = DocPos {
        block: b.id,
        path: PlacePath::Text,
        offset: img_run.range.start,
    };
    assert!(matches!(
        set_inline_image(&doc, &math_pos, "u", "a"),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        set_inline_math(&doc, &img_pos, "x"),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        set_inline_image(&doc, &img_pos, "  ", "a"),
        Err(EditError::InvalidText(_))
    ));
    assert!(matches!(
        set_inline_math(&doc, &math_pos, " "),
        Err(EditError::InvalidText(_))
    ));
    assert!(matches!(
        set_inline_math(&doc, &math_pos, "a\nb"),
        Err(EditError::Unsupported(_))
    ));
    // 裸 `$` 拒绝（审计 27·5）：写入后破坏 `$...$` 定界
    assert!(matches!(
        set_inline_math(&doc, &math_pos, "a$b"),
        Err(EditError::InvalidText(_))
    ));
    assert!(matches!(
        set_inline_math(
            &doc,
            &DocPos {
                block: b.id,
                path: PlacePath::Text,
                offset: 0
            },
            "x"
        ),
        Err(EditError::Unsupported(_))
    ));
}

#[test]
fn code_language_edit_updates_fence_and_rejects_non_code() {
    let source = "```rust\nfn main() {}\n```\n\nTail\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    let code_id = editor.doc.blocks[0].id;
    editor.select_caret(DocPos {
        block: code_id,
        path: PlacePath::Text,
        offset: 2,
    });
    editor.set_code_language(code_id, Some("python")).unwrap();
    assert_eq!(editor.export(), "```python\nfn main() {}\n```\n\nTail\n");
    roundtrip(&editor.doc, "set code language");
    editor.set_code_language(code_id, Some("  ")).unwrap();
    assert_eq!(editor.export(), "```\nfn main() {}\n```\n\nTail\n");
    roundtrip(&editor.doc, "clear code language");
    assert!(editor.undo());
    assert!(editor.export().starts_with("```python\n"));
    // 语言含反引号拒绝（审计 27·5）：写入后破坏代码围栏闭合
    assert!(matches!(
        editor.set_code_language(code_id, Some("py`thon")),
        Err(EditError::InvalidText(_))
    ));

    let doc = import("Tail\n").unwrap();
    let sel = DocSelection::caret(doc.start_pos());
    assert!(matches!(
        set_code_language(&doc, doc.blocks[0].id, Some("rust"), &sel),
        Err(EditError::Unsupported(_))
    ));
    let doc = import("```rust\nx\n```\n").unwrap();
    assert!(matches!(
        set_code_language(
            &doc,
            doc.blocks[0].id,
            Some("rust"),
            &DocSelection::caret(DocPos {
                block: doc.blocks[0].id,
                path: PlacePath::Text,
                offset: 99
            })
        ),
        Err(EditError::InvalidPosition(_))
    ));
    assert!(matches!(doc.blocks[0].kind, BlockKind::CodeBlock { .. }));
}

#[test]
fn nested_blocks_accept_own_ids_for_source_table_and_language() {
    // 嵌套代码块：用子块自身 id 改围栏语言（选择留在顶层路径）。
    let source = "> ```rust\n> fn a() {}\n> ```\n";
    let doc = import(source).unwrap();
    let quote_id = doc.blocks[0].id;
    let code_id = doc.blocks[0].children[0].id;
    let mut editor = RichEditor::new(doc);
    editor.set_code_language(code_id, Some("python")).unwrap();
    assert_eq!(editor.export(), "> ```python\n> fn a() {}\n> ```\n");
    roundtrip(&editor.doc, "nested code language");
    assert_eq!(
        editor.doc_selection().caret,
        DocPos {
            block: quote_id,
            path: PlacePath::child(0, PlacePath::Text),
            offset: 0
        }
    );

    // 嵌套公式/图片/Html 源码框：用子块自身 id 整体替换源字符串，选区为顶层+嵌套路径。
    for (source, initial, updated, offset) in [
        (
            "> $$\n> x^2\n> $$\n",
            "> $$\n> x^2\n> $$\n",
            "> $$\n> y^2 + 1\n> $$\n",
            7usize,
        ),
        (
            "> ![pic](a.png)\n",
            "> ![pic](a.png)\n",
            "> ![pic](b.png)\n",
            12usize,
        ),
        (
            "> <div>x</div>\n",
            "> <div>x</div>\n",
            "> <div>xy</div>\n",
            12usize,
        ),
    ] {
        let doc = import(source).unwrap();
        let quote_id = doc.blocks[0].id;
        let child_id = doc.blocks[0].children[0].id;
        let mut editor = RichEditor::new(doc);
        let next = match source {
            "> $$\n> x^2\n> $$\n" => "y^2 + 1",
            "> ![pic](a.png)\n" => "![pic](b.png)",
            _ => "<div>xy</div>",
        };
        editor
            .edit_source_block(child_id, next, offset.min(next.len()), EditKind::Typing)
            .unwrap();
        assert_eq!(editor.export(), updated, "initial {initial:?}");
        assert_eq!(
            editor.doc_selection().caret.block,
            quote_id,
            "selection uses top-level block id"
        );
        assert_eq!(
            editor.doc_selection().caret.path,
            PlacePath::child(0, PlacePath::Text)
        );
        roundtrip(&editor.doc, "nested source edit");
    }

    // 嵌套表格：用表格块自身 id 改行列/对齐，选区使用顶层 id + 嵌套 Cell 路径。
    let source = "> | A | B |\n> | --- | --- |\n> | 1 | 2 |\n";
    let doc = import(source).unwrap();
    let quote_id = doc.blocks[0].id;
    let table_id = doc.blocks[0].children[0].id;
    let mut editor = RichEditor::new(doc);
    editor
        .edit_table(table_id, 1, 0, TableEdit::InsertRowBelow)
        .unwrap();
    assert_eq!(
        editor.export(),
        "> | A | B |\n> | --- | --- |\n> | 1 | 2 |\n> |  |  |\n"
    );
    assert_eq!(editor.doc_selection().caret.block, quote_id);
    assert_eq!(
        editor.doc_selection().caret.path,
        PlacePath::child(0, PlacePath::Cell(4))
    );
    roundtrip(&editor.doc, "nested table row insert");
    editor
        .edit_table(table_id, 0, 0, TableEdit::SetAlign(Align::Center))
        .unwrap();
    assert!(editor.export().contains("> | :---: | --- |"));
    roundtrip(&editor.doc, "nested table align");

    // 同引用内两张表各自独立 id，均可按自身 id 编辑。
    let source = "> | A | B |\n> | --- | --- |\n> | 1 | 2 |\n>\n> text\n>\n> | X | Y | Z |\n> | --- | --- | --- |\n> | 1 | 2 | 3 |\n";
    let doc = import(source).unwrap();
    let tables: Vec<u64> = doc.blocks[0]
        .children
        .iter()
        .filter(|child| matches!(child.kind, BlockKind::Table { .. }))
        .map(|child| child.id)
        .collect();
    assert_eq!(tables.len(), 2);
    let mut editor = RichEditor::new(doc);
    editor
        .edit_table(tables[1], 1, 1, TableEdit::InsertRowBelow)
        .unwrap();
    assert!(editor.export().contains("> | 1 | 2 | 3 |\n> |  |  |  |\n"));
    roundtrip(&editor.doc, "two nested tables");
}

#[test]
fn multi_line_paste_into_table_cell_is_rejected_and_single_line_roundtrips() {
    let source = "| A | B |\n| --- | --- |\n| 1 | 2 |\n";
    let doc = import(source).unwrap();
    let id = doc.blocks[0].id;
    let selection = DocSelection::caret(DocPos {
        block: id,
        path: PlacePath::Cell(2),
        offset: 1,
    });
    assert!(matches!(
        aimio_markdown::document::paste(&doc, &selection, "x\ny"),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        aimio_markdown::document::paste(&doc, &selection, "x\n\ny"),
        Err(EditError::Unsupported(_))
    ));
    assert_eq!(
        doc.export(),
        source,
        "rejected paste leaves model untouched"
    );
    let plan = aimio_markdown::document::paste(&doc, &selection, "x").unwrap();
    assert_eq!(
        plan.doc_after.export(),
        "| A | B |\n| --- | --- |\n| 1x | 2 |\n"
    );
    roundtrip(&plan.doc_after, "table cell single-line paste");
}
