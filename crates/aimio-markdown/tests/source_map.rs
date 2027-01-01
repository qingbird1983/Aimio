//! Phase-29 M1：`SourceMap` 叶文本显示偏移 ↔ 源码字节映射。

mod common;
use common::PlannerSourceBlockExt;

use aimio_markdown::document::{BlockId, DocPos, OBJECT_CHAR, PlacePath, RichDoc, import};

fn top(source: &str) -> RichDoc {
    import(source).expect("import")
}

fn pos(_doc: &RichDoc, block: BlockId, path: PlacePath, offset: usize) -> DocPos {
    DocPos {
        block,
        path,
        offset,
    }
}

#[test]
fn paragraph_text_and_markers_round_trip() {
    let source = "前**粗体**后";
    let doc = top(source);
    let id = doc.blocks[0].id;
    let map = doc.source_map();
    let p = |offset| pos(&doc, id, PlacePath::Text, offset);
    // 段落文本为「前粗体后」：前(3) 粗体(6) 后(3)，共 12 字节。
    assert_eq!(doc.blocks[0].text.text, "前粗体后");
    assert_eq!(map.to_source(&doc, &p(0)), 0);
    assert_eq!(map.to_source(&doc, &p(3)), source.find("粗体").unwrap());
    assert_eq!(map.to_source(&doc, &p(12)), source.len());
    // 标记字节向前吸附到后一个文本（** 位于 3..5，吸附到「粗」起点 5）。
    let at_marker = map.from_source(&doc, 3);
    assert_eq!(at_marker, p(3));
    assert_eq!(map.from_source(&doc, 4), p(3));
    // 文本内部往返。
    let display6 = p(6);
    let byte = map.to_source(&doc, &display6);
    assert_eq!(byte, 8);
    assert_eq!(map.from_source(&doc, byte), display6);
}

#[test]
fn escaped_char_maps_on_char_boundaries() {
    let source = r"a\*b";
    let doc = top(source);
    let id = doc.blocks[0].id;
    assert_eq!(doc.blocks[0].text.text, "a*b");
    let map = doc.source_map();
    let p = |offset| pos(&doc, id, PlacePath::Text, offset);
    assert_eq!(map.to_source(&doc, &p(0)), 0);
    assert_eq!(map.to_source(&doc, &p(1)), 1); // 指向反斜杠前
    assert_eq!(map.to_source(&doc, &p(2)), 3); // `*` 之后、`b` 起始
    assert_eq!(map.to_source(&doc, &p(3)), source.len());
    assert_eq!(map.from_source(&doc, 2), p(2));
}

#[test]
fn escaped_backslash_maps_across_both_source_bytes() {
    let source = r"a\\b";
    let doc = top(source);
    let id = doc.blocks[0].id;
    assert_eq!(doc.blocks[0].text.text, "a\\b");
    let map = doc.source_map();
    let p = |offset| pos(&doc, id, PlacePath::Text, offset);
    // 显示 `a\b`（3 字节）对应源码 `a\\b`（4 字节）；`b` 前在源码 3。
    assert_eq!(map.to_source(&doc, &p(0)), 0);
    assert_eq!(map.to_source(&doc, &p(1)), 1);
    assert_eq!(map.to_source(&doc, &p(2)), 3);
    assert_eq!(map.to_source(&doc, &p(3)), source.len());
    assert_eq!(map.from_source(&doc, 3), p(2));
    assert_eq!(map.from_source(&doc, 4), p(3));
    assert_eq!(map.from_source(&doc, 1), p(1));
}

#[test]
fn code_block_content_matching_language_maps_to_content() {
    for (source, language, content) in [
        ("```rust\nrust\n```\n", "rust", "rust"),
        ("```md\nmd\n```\n", "md", "md"),
    ] {
        let doc = top(source);
        let code_id = doc.blocks[0].id;
        assert_eq!(doc.blocks[0].text.text, content);
        let map = doc.source_map();
        let start = source.find(&format!("\n{content}")).unwrap() + 1;
        assert!(
            start > language.len(),
            "content offset follows the fence line"
        );
        assert_eq!(
            map.to_source(&doc, &pos(&doc, code_id, PlacePath::Text, 0)),
            start
        );
        assert_eq!(
            map.to_source(&doc, &pos(&doc, code_id, PlacePath::Text, content.len())),
            start + content.len()
        );
        assert_eq!(
            map.from_source(&doc, start),
            pos(&doc, code_id, PlacePath::Text, 0)
        );
    }
}

#[test]
fn inline_objects_map_to_source_range() {
    let source = "看![图](a.png)完";
    let doc = top(source);
    let id = doc.blocks[0].id;
    let text = &doc.blocks[0].text.text;
    assert!(text.contains(OBJECT_CHAR));
    let map = doc.source_map();
    let obj_at = text.find(OBJECT_CHAR).unwrap();
    let start = map.to_source(&doc, &pos(&doc, id, PlacePath::Text, obj_at));
    let end = map.to_source(
        &doc,
        &pos(&doc, id, PlacePath::Text, obj_at + OBJECT_CHAR.len_utf8()),
    );
    assert_eq!(start, source.find("![图]").unwrap());
    assert_eq!(end, source.find("(a.png)").unwrap() + "(a.png)".len());
    // 对象后文本继续对应。
    assert_eq!(
        map.to_source(
            &doc,
            &pos(&doc, id, PlacePath::Text, obj_at + OBJECT_CHAR.len_utf8())
        ),
        end
    );
}

#[test]
fn code_block_and_inline_code_use_inner_source() {
    let source = "```rust\nlet x = 1;\n```\n\n前 `code` 后";
    let doc = top(source);
    let code_id = doc.blocks[0].id;
    let map = doc.source_map();
    let code_text = &doc.blocks[0].text.text;
    let at = code_text.find("x").unwrap();
    assert_eq!(
        map.to_source(&doc, &pos(&doc, code_id, PlacePath::Text, at)),
        source.find("x = 1").unwrap()
    );
    assert_eq!(
        map.block_range(&doc, code_id),
        Some(0..source.find("\n\n前").unwrap())
    );

    let para = &doc.blocks[1];
    let text = &para.text.text;
    let at = text.find("code").unwrap();
    assert_eq!(
        map.to_source(&doc, &pos(&doc, para.id, PlacePath::Text, at)),
        source.find("`code`").unwrap() + 1
    );
}

#[test]
fn table_cells_map_independently() {
    let source = "| A | B |\n| --- | --- |\n| C | D |";
    let doc = top(source);
    let id = doc.blocks[0].id;
    let map = doc.source_map();
    let cell = |index: u32, offset: usize| pos(&doc, id, PlacePath::Cell(index), offset);
    assert_eq!(map.to_source(&doc, &cell(0, 0)), source.find('A').unwrap());
    assert_eq!(map.to_source(&doc, &cell(1, 0)), source.find('B').unwrap());
    assert_eq!(map.to_source(&doc, &cell(2, 0)), source.find('C').unwrap());
    assert_eq!(map.to_source(&doc, &cell(3, 0)), source.find('D').unwrap());
    assert_eq!(map.from_source(&doc, source.find('D').unwrap()), cell(3, 0));
}

#[test]
fn block_range_and_block_at_source() {
    let source = "# 标题\n\n正文 A\n\n正文 B\n";
    let doc = top(source);
    let map = doc.source_map();
    let a = doc.blocks[1].id;
    let b = doc.blocks[2].id;
    assert_eq!(map.block_range(&doc, a), Some(doc.blocks[1].source.clone()));
    assert_eq!(
        map.block_at_source(&doc, source.find('A').unwrap())
            .unwrap()
            .0,
        a
    );
    assert_eq!(
        map.block_at_source(&doc, source.find('B').unwrap())
            .unwrap()
            .0,
        b
    );
    // 块间空行吸附到下一个块。
    assert_eq!(
        map.block_at_source(&doc, source.find("\n\n正文 B").unwrap() + 1)
            .unwrap()
            .0,
        b
    );
    // 嵌套路径解析（引用内段落）不 panic。
    let nested = top("> 引用 **粗** 文本");
    let nid = nested.blocks[0].id;
    let p = nested.source_map().to_source(
        &nested,
        &pos(&nested, nid, PlacePath::child(0, PlacePath::Text), 0),
    );
    assert!(p <= "> 引用 **粗** 文本".len());
}

#[test]
fn callout_body_lines_map_back_to_original_quote_lines() {
    let source = "> [!NOTE] 标题\n> 第一行**粗**文本\n> 第二行";
    let doc = top(source);
    let top_id = doc.blocks[0].id;
    let path = PlacePath::child(0, PlacePath::Text);
    let text = doc
        .text_at(&DocPos {
            block: top_id,
            path: path.clone(),
            offset: 0,
        })
        .expect("callout body paragraph")
        .text
        .clone();
    let map = doc.source_map();
    let bold = text.find("粗").unwrap();
    let p = pos(&doc, top_id, path.clone(), bold);
    assert_eq!(map.to_source(&doc, &p), source.find("粗").unwrap());
    assert_eq!(map.from_source(&doc, source.find("粗").unwrap()), p);
    let second = text.find("第二行").unwrap();
    let p2 = pos(&doc, top_id, path, second);
    assert_eq!(map.to_source(&doc, &p2), source.find("第二行").unwrap());
    assert_eq!(map.from_source(&doc, source.find("第二行").unwrap()), p2);
}

#[test]
fn source_selection_round_trips_doc_selection_and_snaps() {
    use aimio_markdown::document::{DocSelection, SourceSelection};
    let source = "第一段 **粗** 尾\n\n第二段";
    let doc = top(source);
    let a = doc.blocks[0].id;
    let b = doc.blocks[1].id;
    let start = pos(&doc, a, PlacePath::Text, 0);
    let end = pos(&doc, b, PlacePath::Text, "第二段".len());
    let sel = DocSelection::new(start.clone(), end.clone());
    let src = doc.source_selection(&sel);
    assert_eq!(src.anchor, 0);
    assert_eq!(src.caret, source.len());
    assert_eq!(doc.doc_selection(src), sel);
    // 单光标与方向保留。
    let caret = doc.source_selection(&DocSelection::caret(start.clone()));
    assert_eq!(caret, SourceSelection::caret(0));
    assert!(caret.is_empty());
    let reversed = SourceSelection::new(src.caret, src.anchor);
    let back = doc.doc_selection(reversed);
    assert_eq!(back.anchor, end);
    assert_eq!(back.caret, start);
    // 非字符边界/越界钳制。
    let snapped = SourceSelection::new(1, source.len() + 99).snapped(source);
    assert!(source.is_char_boundary(snapped.anchor));
    assert_eq!(snapped.caret, source.len());
}

#[test]
fn source_selection_tracks_edits_with_fresh_source_map() {
    use aimio_markdown::document::EditPlanner;
    let mut editor = EditPlanner::from_markdown("para **bold**\n").unwrap();
    let id = editor.doc.blocks[0].id;
    let end = pos(&editor.doc, id, PlacePath::Text, "para bold".len());
    editor.select_caret(end);
    editor.type_text("!").unwrap();
    assert_eq!(editor.doc.blocks[0].text.text, "para bold!");
    assert_eq!(editor.doc_selection().caret.offset, "para bold!".len());
    assert!(editor.selection.caret <= editor.doc.source.len());

    let mut editor =
        EditPlanner::from_markdown("| H1 | H2 |\n| --- | --- |\n| ab | cd |\n").unwrap();
    let id = editor.doc.blocks[0].id;
    editor.select_caret(pos(&editor.doc, id, PlacePath::Cell(0), 2));
    editor.type_text(" ").unwrap();
    assert_eq!(editor.doc_selection().caret.path, PlacePath::Cell(0));
    assert_eq!(editor.doc_selection().caret.offset, 3);

    let mut editor =
        EditPlanner::from_markdown("| H1 | H2 |\n| --- | --- |\n| ab | cd |\n").unwrap();
    let id = editor.doc.blocks[0].id;
    editor.select_caret(pos(&editor.doc, id, PlacePath::Cell(2), 2));
    editor.type_text(" ").unwrap();
    let caret = editor.doc_selection().caret;
    assert_eq!(caret.path, PlacePath::Cell(2));
    assert_eq!(caret.offset, 3);

    let mut editor = EditPlanner::from_markdown("<div>x</div>\n").unwrap();
    let id = editor.doc.blocks[0].id;
    let source = "<div>x</div> ";
    editor
        .apply_source_block(
            id,
            source,
            source.len(),
            aimio_markdown::document::EditKind::Typing,
        )
        .unwrap();
    assert_eq!(
        editor.selection,
        aimio_markdown::document::SourceSelection::caret(13)
    );
    assert_eq!(editor.doc_selection().caret.path, PlacePath::Text);
    assert_eq!(editor.doc_selection().caret.offset, 13);

    let mut editor = EditPlanner::from_markdown("> [!NOTE] 标题\n> 正文段落\n\nTail\n").unwrap();
    let top_id = editor.doc.blocks[0].id;
    let path = PlacePath::child(0, PlacePath::Text);
    let body = editor.doc.blocks[0].children[0].text.text.len();
    editor.select_caret(pos(&editor.doc, top_id, path.clone(), body));
    editor.type_text("!").unwrap();
    assert_eq!(editor.doc_selection().caret.path, path);
    assert_eq!(editor.doc_selection().caret.offset, body + 1);
    assert!(editor.source().contains("> 正文段落!"));
}

#[test]
fn from_source_maps_to_nearby_editable_position() {
    let source = "第一段\n\n第二段";
    let doc = top(source);
    let map = doc.source_map();
    let second = doc.blocks[1].id;
    let at = map.from_source(&doc, source.find("第二段").unwrap());
    assert_eq!(at.block, second);
    assert_eq!(at.path, PlacePath::Text);
    assert_eq!(at.offset, 0);
    // 越界字节钳制到最后位置。
    let end = map.from_source(&doc, source.len() + 100);
    assert_eq!(end.block, second);
    assert_eq!(end.offset, "第二段".len());
}
