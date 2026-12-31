//! 独占图片块源码编辑：导入/导出保真、源字符串事务编辑、撤销重做与语义往返。

mod common;
use common::PlannerSourceBlockExt;

use aimio_markdown::document::{
    BlockKind, EditKind, EditPlanner, check_invariants, import, set_source_block,
};

fn roundtrip(doc: &aimio_markdown::document::RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let text = doc.export();
    let reimported = import(text).unwrap_or_else(|error| panic!("{context}: reimport: {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: semantic mismatch\nexport:\n{text}"
    );
}

#[test]
fn exclusive_image_imports_as_source_block_and_keeps_bytes() {
    let source = "# T\n\n![alt](pic.png \"title\")\n\nInline ![x](y.png) text.\n";
    let doc = import(source).unwrap();
    check_invariants(&doc).unwrap();
    assert!(matches!(
        &doc.blocks[1].kind,
        BlockKind::Image { source } if source == "![alt](pic.png \"title\")"
    ));
    assert!(
        matches!(&doc.blocks[2].kind, BlockKind::Paragraph),
        "inline image stays an inline object"
    );
    assert_eq!(doc.export(), source, "unedited blocks keep exact bytes");
    roundtrip(&doc, "imported image");
}

#[test]
fn image_source_edit_projects_undoes_and_reimports() {
    let source = "# T\n\n![alt](pic.png)\n\nTail\n";
    let mut editor = EditPlanner::from_markdown(source).unwrap();
    let id = editor.doc.blocks[1].id;
    editor
        .apply_source_block(id, "![新图](https://e.test/a.png)", 8, EditKind::Typing)
        .unwrap();
    assert_eq!(
        editor.source(),
        "# T\n\n![新图](https://e.test/a.png)\n\nTail\n"
    );
    assert!(matches!(
        &editor.doc.blocks[1].kind,
        BlockKind::Image { source } if source == "![新图](https://e.test/a.png)"
    ));
    roundtrip(&editor.doc, "edited image source");
    assert_eq!(
        editor.take_pending_edits().len(),
        1,
        "image source edit is one TextEdit"
    );

    // 引用式图片与链接包裹图片：前者为图片源码块，后者保留行内对象段落。
    let ref_doc = import("![图][img]\n\n[img]: /a.png\n").unwrap();
    assert!(matches!(&ref_doc.blocks[0].kind, BlockKind::Image { .. }));
    assert_eq!(ref_doc.export(), "![图][img]\n\n[img]: /a.png\n");
    let linked = import("[![图](a.png)](https://e.com)\n").unwrap();
    assert!(matches!(&linked.blocks[0].kind, BlockKind::Paragraph));
    roundtrip(&linked, "linked image paragraph");

    // 源字符串为空时拒绝（不静默写出空块）。
    let doc = import("![a](b.png)\n").unwrap();
    let id = doc.blocks[0].id;
    assert!(set_source_block(&doc, id, "   ", 0, EditKind::Typing).is_err());
}

#[test]
fn trailing_newlines_in_source_blocks_do_not_accumulate_blank_lines() {
    let cases = [
        ("![a](b.png)\n\nTail\n", "![a](b.png)"),
        ("<div>x</div>\n\nTail\n", "<div>x</div>"),
    ];
    for (source, template) in cases {
        let mut editor = EditPlanner::from_markdown(source).unwrap();
        let id = editor.doc.blocks[0].id;
        for count in 1..=3 {
            let text = format!("{template}{}", "\n".repeat(count));
            editor
                .apply_source_block(id, &text, text.len(), EditKind::Typing)
                .unwrap();
            assert_eq!(editor.source(), source, "trailing newlines {count}");
            let stored = match &editor.doc.blocks[0].kind {
                BlockKind::Image { source } | BlockKind::HtmlBlock { raw: source } => source,
                other => panic!("unexpected block {other:?}"),
            };
            assert_eq!(stored, &text, "source field keeps trailing newlines");
        }
    }
}
