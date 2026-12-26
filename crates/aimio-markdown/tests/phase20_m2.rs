//! Phase-20 M2：嵌套容器内块转换/插入与 Definition 编辑入口。

use aimio_markdown::document::{
    BlockKind, BlockTarget, DocPos, DocSelection, EditError, EditKind, InsertBlock, PlacePath,
    RichDoc, RichEditor, can_convert_target, can_insert_block, import, insert_block,
    set_block_kind,
};
use aimio_markdown::query;
use aimio_markdown::typeset::UiState;

mod common;

use common::MockText;

fn path(indices: &[u32]) -> PlacePath {
    let mut out = PlacePath::Text;
    for &index in indices.iter().rev() {
        out = PlacePath::Child(index, Box::new(out));
    }
    out
}

fn pos_in(doc: &RichDoc, top: usize, indices: &[u32], offset: usize) -> DocPos {
    DocPos {
        block: doc.blocks[top].id,
        path: path(indices),
        offset,
    }
}

fn roundtrip(doc: &RichDoc, context: &str) {
    aimio_markdown::document::check_invariants(doc)
        .unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let export = doc.export().to_owned();
    let reimported = import(&export).unwrap_or_else(|error| panic!("{context}: reimport {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: semantic mismatch\nexport={export:?}\ndoc={:#?}\nnew={:#?}",
        doc.blocks,
        reimported.blocks
    );
}

fn convert_nested(doc: &RichDoc, pos: &DocPos, target: BlockTarget) -> RichDoc {
    let selection = DocSelection::caret(pos.clone());
    assert!(
        can_convert_target(doc, &selection, target),
        "availability should allow {target:?}"
    );
    let plan = set_block_kind(doc, &selection, None, target)
        .unwrap_or_else(|error| panic!("convert {target:?}: {error}"));
    let after = plan.doc_after;
    roundtrip(&after, &format!("nested convert {target:?}"));
    after
}

#[test]
fn nested_conversion_stays_in_container() {
    // 列表项内段落：非控目标局部转换（不脱出列表）；控目标保持容器级行为。
    let list = import("- alpha\n- beta\n").unwrap();
    let item = pos_in(&list, 0, &[0, 0], 1);
    assert_eq!(
        convert_nested(&list, &item, BlockTarget::Heading(2)).export(),
        "-\n  ## alpha\n- beta\n"
    );
    assert_eq!(
        convert_nested(&list, &item, BlockTarget::Blockquote).export(),
        "-\n  > alpha\n- beta\n"
    );
    assert_eq!(
        convert_nested(&list, &item, BlockTarget::CodeBlock).export(),
        "-\n  ```\n  alpha\n  ```\n- beta\n"
    );
    assert_eq!(
        convert_nested(&list, &item, BlockTarget::OrderedList).export(),
        "1. alpha\n2. beta\n"
    );
    assert_eq!(
        convert_nested(&list, &item, BlockTarget::Paragraph).export(),
        "alpha\n\nbeta\n"
    );

    // 引用正文段：标题/列表/代码局部转换；段落/引用仍为容器级。
    let quote = import("> alpha\n>\n> beta\n").unwrap();
    let body = pos_in(&quote, 0, &[0], 1);
    assert_eq!(
        convert_nested(&quote, &body, BlockTarget::Heading(2)).export(),
        "> ## alpha\n>\n> beta\n"
    );
    assert_eq!(
        convert_nested(&quote, &body, BlockTarget::BulletList).export(),
        "> - alpha\n>\n> beta\n"
    );
    assert_eq!(
        convert_nested(&quote, &body, BlockTarget::CodeBlock).export(),
        "> ```\n> alpha\n> ```\n>\n> beta\n"
    );
    assert_eq!(
        convert_nested(&quote, &body, BlockTarget::Paragraph).export(),
        "alpha\n\nbeta\n"
    );

    // callout 正文段：局部转换保留 callout 头。
    let callout = import("> [!NOTE] 标题\n> body\n\nTail\n").unwrap();
    let callout_body = pos_in(&callout, 0, &[0], 2);
    assert_eq!(
        convert_nested(&callout, &callout_body, BlockTarget::Heading(3)).export(),
        "> [!NOTE] 标题\n> ### body\n\nTail\n"
    );
    assert_eq!(
        convert_nested(&callout, &callout_body, BlockTarget::CodeBlock).export(),
        "> [!NOTE] 标题\n> ```\n> body\n> ```\n\nTail\n"
    );

    // 脚注正文段：局部转换为代码块/标题。
    let foot = import("Text[^1]\n\n[^1]: foot body\n").unwrap();
    let foot_body = pos_in(&foot, 1, &[0], 2);
    let as_code = convert_nested(&foot, &foot_body, BlockTarget::CodeBlock);
    assert!(
        as_code.export().contains("    ```"),
        "footnote code stays in footnote: {:?}",
        as_code.export()
    );
    let as_heading = convert_nested(&foot, &foot_body, BlockTarget::Heading(2));
    assert!(
        as_heading.export().contains("    ##"),
        "footnote heading stays in footnote: {:?}",
        as_heading.export()
    );
}

#[test]
fn nested_insert_stays_in_container() {
    // 列表项段落中间插入表格：结果留在项内，光标落新表格单元格。
    let list = import("- abc\n").unwrap();
    let item = pos_in(&list, 0, &[0, 0], 1);
    let selection = DocSelection::caret(item);
    assert!(can_insert_block(&list, &selection));
    let plan = insert_block(&list, &selection, None, InsertBlock::Table { cols: 2 })
        .expect("nested table insert");
    let after = plan.doc_after;
    assert!(
        after.blocks[0].children[0]
            .children
            .iter()
            .any(|child| matches!(child.kind, BlockKind::Table { .. })),
        "table nested inside list item"
    );
    roundtrip(&after, "nested insert table");
    assert_eq!(plan.selection_after.caret.block, after.blocks[0].id);
    assert!(matches!(
        plan.selection_after.caret.path,
        PlacePath::Child(_, _)
    ));

    // 引用正文段插入代码块。
    let quote = import("> abc\n").unwrap();
    let body = pos_in(&quote, 0, &[0], 1);
    let plan = insert_block(
        &quote,
        &DocSelection::caret(body),
        None,
        InsertBlock::CodeBlock,
    )
    .expect("nested code insert in quote");
    let after = plan.doc_after;
    assert!(
        after.blocks[0]
            .children
            .iter()
            .any(|child| matches!(child.kind, BlockKind::CodeBlock { .. })),
        "code block nested inside quote"
    );
    roundtrip(&after, "nested insert code in quote");

    // callout 正文段插入公式块。
    let callout = import("> [!NOTE]\n> abc\n").unwrap();
    let body = pos_in(&callout, 0, &[0], 1);
    let plan = insert_block(
        &callout,
        &DocSelection::caret(body),
        None,
        InsertBlock::MathBlock,
    )
    .expect("nested math insert in callout");
    let after = plan.doc_after;
    assert!(
        after.blocks[0]
            .children
            .iter()
            .any(|child| matches!(child.kind, BlockKind::MathBlock { .. })),
        "math block nested inside callout"
    );
    roundtrip(&after, "nested insert math in callout");

    // 脚注正文段插入代码块。
    let foot = import("Text[^1]\n\n[^1]: body\n").unwrap();
    let body = pos_in(&foot, 1, &[0], 2);
    let plan = insert_block(
        &foot,
        &DocSelection::caret(body),
        None,
        InsertBlock::CodeBlock,
    )
    .expect("nested code insert in footnote");
    let after = plan.doc_after;
    assert!(
        after.blocks[1]
            .children
            .iter()
            .any(|child| matches!(child.kind, BlockKind::CodeBlock { .. })),
        "code block nested inside footnote"
    );
    roundtrip(&after, "nested insert code in footnote");

    // 嵌套表格单元格：不允许转换/插入。
    let table = import("| A |\n| --- |\n| x |\n").unwrap();
    let cell = DocPos {
        block: table.blocks[0].id,
        path: PlacePath::Cell(0),
        offset: 0,
    };
    assert!(!can_insert_block(
        &table,
        &DocSelection::caret(cell.clone())
    ));
    assert!(!can_convert_target(
        &table,
        &DocSelection::caret(cell),
        BlockTarget::Paragraph
    ));
}

#[test]
fn definition_source_box_visible_in_both_modes() {
    let doc = import("[ref]: https://e.com \"Title\"\n\nSee [ref][ref].\n").unwrap();
    assert!(matches!(doc.blocks[0].kind, BlockKind::Definition { .. }));
    let def_pos = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&doc, &def_pos));
    assert!(query::caret::editable_selection(
        &doc,
        &DocSelection::caret(def_pos.clone())
    ));

    // 编辑态：按原文位置显示可编辑源码框，可点击命中。
    let editing = common::lay(&doc, 700.0, true, &UiState::default());
    let laid_def = editing
        .blocks
        .iter()
        .find(|block| block.text.contains("[ref]: https://e.com"))
        .expect("definition source box in editing layout");
    assert!(!laid_def.text.contains("See"));
    let rect = query::caret_rect(&editing, &MockText, &def_pos).expect("definition caret rect");
    assert!(rect.height > 1.0);
    let hit = query::caret::hit_editable_pos(
        &editing,
        &doc,
        &MockText,
        aimio_markdown::scene::Point::new(rect.x + 4.0, rect.y + rect.height * 0.5),
    )
    .expect("click definition source");
    assert_eq!(hit.block, doc.blocks[0].id);
    assert_eq!(hit.path, PlacePath::Text);

    // 阅读态与编辑态同一几何：定义块同样排成基线源码框（不随页面模式增删块）。
    let reading = common::lay(&doc, 700.0, false, &UiState::default());
    let reading_def = reading
        .blocks
        .iter()
        .find(|block| block.text.contains("[ref]: https://e.com"))
        .expect("definition source box in reading layout");
    assert!(!reading_def.text.contains("See"));
    assert_eq!(reading_def.id, laid_def.id);
    assert_eq!(reading.blocks.len(), editing.blocks.len());

    // 源码事务：编辑/撤销/空源拒绝。
    let mut editor = RichEditor::new(import("[ref]: https://e.com\n\nbody\n").unwrap());
    let id = editor.doc.blocks[0].id;
    editor
        .edit_source_block(id, "[ref]: https://changed.test", 0, EditKind::Structure)
        .expect("edit definition");
    assert!(editor.export().starts_with("[ref]: https://changed.test"));
    assert!(editor.undo());
    assert!(editor.export().starts_with("[ref]: https://e.com"));
    let before = editor.export().to_owned();
    assert!(matches!(
        editor.edit_source_block(id, "   ", 0, EditKind::Structure),
        Err(EditError::InvalidText(_))
    ));
    assert_eq!(editor.export(), before);
}
