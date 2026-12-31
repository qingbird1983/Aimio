//! Phase-20 M3：顶层块移动/删除事务与块 Markdown 导出。

use aimio_markdown::document::{
    BlockMove, DocPos, DocSelection, EditError, EditKind, PlacePath, RichDoc, RichEditor,
    block_markdown, can_move_block, check_invariants, delete_block, import, move_block,
    move_block_to,
};

fn roundtrip(doc: &RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let export = doc.export().to_owned();
    let reimported = import(&export).unwrap_or_else(|error| panic!("{context}: reimport {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: semantic mismatch\nexport={export:?}"
    );
}

fn caret_in(doc: &RichDoc, top: usize, offset: usize) -> DocSelection {
    DocSelection::caret(DocPos {
        block: doc.blocks[top].id,
        path: PlacePath::Text,
        offset,
    })
}

#[test]
fn move_block_reorders_keeps_caret_and_undoes_in_one_step() {
    let doc = import("First\n\nSecond\n\nThird\n").unwrap();
    let first = doc.blocks[0].id;
    let second = doc.blocks[1].id;
    let third = doc.blocks[2].id;
    assert!(!can_move_block(&doc, first, BlockMove::Up));
    assert!(can_move_block(&doc, first, BlockMove::Down));
    assert!(!can_move_block(&doc, third, BlockMove::Down));
    assert!(matches!(
        move_block(&doc, &caret_in(&doc, 0, 0), first, BlockMove::Up),
        Err(EditError::Unsupported(_))
    ));

    let selection = caret_in(&doc, 1, 2);
    let plan = move_block(&doc, &selection, second, BlockMove::Up).expect("move up");
    assert_eq!(plan.kind, EditKind::Structure);
    let after = plan.doc_after;
    assert_eq!(after.export(), "Second\n\nFirst\n\nThird\n");
    assert_eq!(plan.selection_after.caret.block, second);
    assert_eq!(plan.selection_after.caret.offset, 2);
    assert_eq!(plan.selection_after.anchor, plan.selection_after.caret);
    roundtrip(&after, "move up");

    let plan =
        move_block(&after, &plan.selection_after, second, BlockMove::Down).expect("move back down");
    assert_eq!(plan.doc_after.export(), "First\n\nSecond\n\nThird\n");
    roundtrip(&plan.doc_after, "move down");

    // RichEditor façade：一步撤销/重做。
    let mut editor = RichEditor::new(doc.clone());
    editor.set_selection(selection.clone());
    editor
        .move_block(second, BlockMove::Up)
        .expect("facade move");
    assert_eq!(editor.export(), "Second\n\nFirst\n\nThird\n");
    assert!(editor.undo());
    assert_eq!(editor.export(), "First\n\nSecond\n\nThird\n");
    assert_eq!(editor.doc_selection().caret.block, second);
    assert_eq!(editor.doc_selection().caret.offset, 2);
    assert!(editor.redo());
    assert_eq!(editor.export(), "Second\n\nFirst\n\nThird\n");
}

#[test]
fn move_block_keeps_inner_selection_and_collapses_cross_block_selection() {
    let doc = import("Alpha beta\n\nGamma delta\n\nEpsilon\n").unwrap();
    let alpha = doc.blocks[0].id;
    let gamma = doc.blocks[1].id;
    let epsilon = doc.blocks[2].id;

    // 选区两端都在被移动块内：保持原选区与相对 offset。
    let inner = DocSelection::new(
        DocPos {
            block: gamma,
            path: PlacePath::Text,
            offset: 0,
        },
        DocPos {
            block: gamma,
            path: PlacePath::Text,
            offset: 5,
        },
    );
    let plan = move_block(&doc, &inner, gamma, BlockMove::Up).expect("move with inner selection");
    assert_eq!(plan.doc_after.blocks[0].id, gamma);
    assert_eq!(plan.selection_after, inner);
    roundtrip(&plan.doc_after, "inner selection move");

    // 选区跨越被移动块与外部块：折叠到 caret（被移动块内位置保持）。
    let cross = DocSelection::new(
        DocPos {
            block: alpha,
            path: PlacePath::Text,
            offset: 1,
        },
        DocPos {
            block: gamma,
            path: PlacePath::Text,
            offset: 4,
        },
    );
    let plan = move_block(&doc, &cross, gamma, BlockMove::Down).expect("move cross selection");
    assert!(plan.selection_after.is_empty());
    assert_eq!(plan.selection_after.caret.block, gamma);
    assert_eq!(plan.selection_after.caret.offset, 4);
    assert_eq!(plan.doc_after.blocks[2].id, gamma);
    roundtrip(&plan.doc_after, "cross selection move");

    // 跨多块移动（M4 拖拽同口径）：末块移到首位。
    let plan = move_block_to(&doc, &caret_in(&doc, 0, 0), epsilon, 0).expect("move to front");
    assert_eq!(plan.doc_after.blocks[0].id, epsilon);
    assert_eq!(plan.doc_after.blocks[1].id, alpha);
    assert_eq!(plan.doc_after.blocks[2].id, gamma);
    roundtrip(&plan.doc_after, "move to front");
    assert!(matches!(
        move_block_to(&doc, &caret_in(&doc, 0, 0), alpha, 9),
        Err(EditError::InvalidPosition(_))
    ));
}

#[test]
fn delete_block_lands_on_neighbor_start_and_can_empty_document() {
    let doc = import("A\n\nB\n\nC\n").unwrap();
    let b = doc.blocks[1].id;
    let c = doc.blocks[2].id;
    let plan = delete_block(&doc, b, &caret_in(&doc, 1, 1)).expect("delete middle");
    assert_eq!(plan.kind, EditKind::Structure);
    assert_eq!(plan.doc_after.export(), "A\n\nC\n");
    assert_eq!(plan.selection_after.caret.block, c);
    assert_eq!(plan.selection_after.caret.offset, 0);
    roundtrip(&plan.doc_after, "delete middle");

    // 删除末块：落上一块起点。
    let plan = delete_block(&doc, c, &caret_in(&doc, 2, 1)).expect("delete last");
    assert_eq!(plan.selection_after.caret.block, b);
    assert_eq!(plan.selection_after.caret.offset, 0);
    assert_eq!(plan.doc_after.export(), "A\n\nB\n");

    // 删除唯一块：空文档 + 占位选区；一步撤销恢复。
    let single = import("Only\n").unwrap();
    let id = single.blocks[0].id;
    let mut editor = RichEditor::new(single);
    editor.delete_block(id).expect("delete only");
    assert!(editor.doc.blocks.is_empty());
    assert_eq!(editor.export(), "");
    assert_eq!(editor.doc_selection(), DocSelection::caret(DocPos::start()));
    assert!(editor.undo());
    assert_eq!(editor.export(), "Only\n");
    assert_eq!(editor.doc.blocks.len(), 1);
    assert_eq!(editor.doc.blocks[0].id, id);

    // 删除源码框邻块后落在其可编辑 Text 起点（Definition 阅读隐藏但编辑态可编辑）。
    let doc = import("[ref]: https://e.com\n\nBody\n").unwrap();
    let body = doc.blocks[1].id;
    let plan = delete_block(&doc, body, &caret_in(&doc, 1, 2)).expect("delete body");
    assert_eq!(plan.doc_after.export(), "[ref]: https://e.com\n");
    assert_eq!(plan.selection_after.caret.block, doc.blocks[0].id);
    assert_eq!(plan.selection_after.caret.path, PlacePath::Text);
}

#[test]
fn block_markdown_exports_single_top_level_block() {
    let doc = import("# Title\n\n- a\n- b\n\n```rust\nfn x() {}\n```\n").unwrap();
    assert_eq!(block_markdown(&doc, doc.blocks[0].id).unwrap(), "# Title");
    assert_eq!(block_markdown(&doc, doc.blocks[1].id).unwrap(), "- a\n- b");
    assert_eq!(
        block_markdown(&doc, doc.blocks[2].id).unwrap(),
        "```rust\nfn x() {}\n```"
    );
    // 嵌套块 id 不是顶层块：拒绝；未知 id 拒绝。
    let nested = doc.blocks[1].children[0].id;
    assert!(block_markdown(&doc, nested).is_err());
    assert!(block_markdown(&doc, 999_999).is_err());
}

#[test]
fn move_preserves_original_block_bytes() {
    // 原文非规范写法 `__bold__`：重排后块内原文保持，不被规范化为 `**bold**`。
    let doc = import("__bold__\n\nplain\n\ntail\n").unwrap();
    let bold = doc.blocks[0].id;
    let selection = caret_in(&doc, 0, 2);
    let plan = move_block(&doc, &selection, bold, BlockMove::Down).expect("move bold down");
    assert_eq!(
        plan.doc_after.export(),
        "plain\n\n__bold__\n\ntail\n",
        "original block bytes should be preserved"
    );
    roundtrip(&plan.doc_after, "byte preservation");

    // 跨多块移动同样保持各块原文。
    let doc = import("*one* and _two_\n\n`code`\n\nlast\n").unwrap();
    let last = doc.blocks[2].id;
    let plan = move_block_to(&doc, &caret_in(&doc, 0, 0), last, 0).expect("move last to front");
    assert_eq!(
        plan.doc_after.export(),
        "last\n\n*one* and _two_\n\n`code`\n"
    );
    roundtrip(&plan.doc_after, "byte preservation cross-block");
}
