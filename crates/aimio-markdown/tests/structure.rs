//! W3 结构编辑规则测试：段尾/空段回车、跨块退格合并、多行粘贴与链接命令。

use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, EditError, EditKind, FormatMark, InlineObject, PlacePath,
    RichDoc, RichEditor, check_invariants, import, paste, set_link, split_block,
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

fn text_pos(doc: &RichDoc, top: usize, offset: usize) -> DocPos {
    DocPos {
        block: doc.blocks[top].id,
        path: PlacePath::Text,
        offset,
    }
}

fn leaf_sel(doc: &RichDoc, top: usize, range: std::ops::Range<usize>) -> DocSelection {
    DocSelection::new(
        text_pos(doc, top, range.start),
        text_pos(doc, top, range.end),
    )
}

fn is_blank(block: &aimio_markdown::document::Block) -> bool {
    matches!(block.kind, BlockKind::Paragraph) && block.text.is_empty()
}

#[test]
fn split_at_paragraph_end_creates_blank_paragraph_without_touching_projection() {
    let source = "# Title\n\nAlpha\n\nTail\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    let alpha_end = text_pos(&editor.doc, 1, 5);
    editor.select_caret(alpha_end);
    editor.split_at_caret().unwrap();
    assert_eq!(editor.export(), source);
    assert_eq!(editor.doc.blocks.len(), 4);
    assert!(is_blank(&editor.doc.blocks[2]));
    let blank = editor.doc.blocks[2].id;
    assert_eq!(
        editor.doc_selection().caret,
        DocPos {
            block: blank,
            path: PlacePath::Text,
            offset: 0
        }
    );
    roundtrip(&editor.doc, "split paragraph end");
    check_invariants(&editor.doc).unwrap();

    // 空段再回车：再拆一个空段，投影仍不变、选区落新空段。
    editor.split_at_caret().unwrap();
    assert_eq!(editor.export(), source);
    assert_eq!(editor.doc.blocks.len(), 5);
    assert!(is_blank(&editor.doc.blocks[2]) && is_blank(&editor.doc.blocks[3]));
    let second_blank = editor.doc.blocks[3].id;
    assert_eq!(editor.doc_selection().caret.block, second_blank);
    roundtrip(&editor.doc, "empty paragraph enter");

    // 在空段输入文字：只在投影里插入新段，原块与邻块字节保留。
    editor.type_text("Beta").unwrap();
    assert_eq!(editor.export(), "# Title\n\nAlpha\n\nBeta\n\nTail\n");
    assert!(
        editor
            .doc
            .blocks
            .iter()
            .any(|block| block.text.text == "Beta")
    );
    roundtrip(&editor.doc, "type into blank paragraph");

    // 撤销链：打字 -> 空格 -> 空格。
    assert!(editor.undo());
    assert_eq!(editor.export(), source);
    assert_eq!(editor.doc.blocks.len(), 5);
    assert!(editor.undo());
    assert_eq!(editor.doc.blocks.len(), 4);
    assert!(editor.undo());
    assert_eq!(editor.doc.blocks.len(), 3);
    assert_eq!(editor.export(), source);
    assert!(editor.redo() && editor.redo() && editor.redo());
    assert_eq!(editor.export(), "# Title\n\nAlpha\n\nBeta\n\nTail\n");
}

#[test]
fn split_at_heading_end_and_document_end_creates_paragraph() {
    let mut editor = RichEditor::from_source("# Head\n\nBody\n").unwrap();
    let head_len = editor.doc.blocks[0].text.text.len();
    editor.select_caret(text_pos(&editor.doc, 0, head_len));
    editor.split_at_caret().unwrap();
    assert_eq!(editor.export(), "# Head\n\nBody\n");
    assert!(matches!(
        editor.doc.blocks[0].kind,
        BlockKind::Heading { level: 1 }
    ));
    assert!(is_blank(&editor.doc.blocks[1]));
    editor.type_text("After head").unwrap();
    assert_eq!(editor.export(), "# Head\n\nAfter head\n\nBody\n");
    assert!(editor.export().ends_with("\n\nBody\n"));
    roundtrip(&editor.doc, "heading end split");

    // 末段段尾（原文件无尾换行）：新段插入在投影末尾。
    let mut editor = RichEditor::from_source("Alpha").unwrap();
    editor.select_caret(text_pos(&editor.doc, 0, 5));
    editor.split_at_caret().unwrap();
    assert_eq!(editor.export(), "Alpha");
    editor.type_text("Beta").unwrap();
    assert_eq!(editor.export(), "Alpha\n\nBeta");
    roundtrip(&editor.doc, "doc end split");

    // CRLF 文档沿用 CRLF 分隔。
    let mut editor = RichEditor::from_source("# Head\r\n\r\nBody\r\n").unwrap();
    let head_len = editor.doc.blocks[0].text.text.len();
    editor.select_caret(text_pos(&editor.doc, 0, head_len));
    editor.split_at_caret().unwrap();
    editor.type_text("Next").unwrap();
    assert_eq!(editor.export(), "# Head\r\n\r\nNext\r\n\r\nBody\r\n");
    roundtrip(&editor.doc, "crlf end split");

    // 空文档虚拟空段回车：建两个空段落占位，投影保持空；在第二段输入只产出新段文本。
    let mut editor = RichEditor::from_source("").unwrap();
    editor.split_at_caret().unwrap();
    assert_eq!(editor.doc.blocks.len(), 2);
    assert!(editor.doc.blocks.iter().all(is_blank));
    assert_eq!(editor.export(), "");
    assert_eq!(editor.doc_selection().caret.block, editor.doc.blocks[1].id);
    editor.type_text("Hello").unwrap();
    assert_eq!(editor.export(), "Hello");
    assert_eq!(editor.doc.blocks.len(), 2);
    assert!(editor.undo());
    assert_eq!(editor.export(), "");
    assert!(editor.undo());
    assert!(editor.doc.blocks.is_empty());
    roundtrip(&editor.doc, "empty doc split");

    // 非空段段首拆分 = 上方插空段（审计 27·16）：空段落 + 原段，光标落空段首。
    let doc = import("Alpha\n").unwrap();
    let head = split_block(&doc, &text_pos(&doc, 0, 0)).unwrap();
    assert!(matches!(
        head.doc_after.blocks[0].kind,
        BlockKind::Paragraph
    ));
    assert!(head.doc_after.blocks[0].text.is_empty());
    assert_eq!(
        head.selection_after.caret.block,
        head.doc_after.blocks[0].id
    );
    roundtrip(&head.doc_after, "head split inserts blank above");
}

#[test]
fn backspace_merges_previous_block_and_removes_blank_paragraph() {
    let source = "First\n\nSecond\n\n# Head\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    editor.select_caret(text_pos(&editor.doc, 1, 0));
    editor.delete_backward().unwrap();
    assert_eq!(editor.export(), "FirstSecond\n\n# Head\n");
    assert_eq!(editor.doc.blocks.len(), 2);
    assert_eq!(editor.doc_selection().caret, text_pos(&editor.doc, 0, 5));
    roundtrip(&editor.doc, "merge paragraphs");
    assert!(editor.undo());
    assert_eq!(editor.export(), source);
    assert!(editor.redo());
    assert_eq!(editor.export(), "FirstSecond\n\n# Head\n");

    // 段首退格并入前段落；标题文本一并并入前块（W1 跨块删除口径）。
    editor.select_caret(text_pos(&editor.doc, 1, 0));
    editor.delete_backward().unwrap();
    assert_eq!(editor.export(), "FirstSecondHead\n");
    roundtrip(&editor.doc, "merge heading back");
    assert!(editor.undo());

    // 段尾回车生成空段，空段段首退格直接删掉空段、光标回前段尾。
    let mut editor = RichEditor::from_source("Alpha\n\nTail\n").unwrap();
    editor.select_caret(text_pos(&editor.doc, 0, 5));
    editor.split_at_caret().unwrap();
    assert!(is_blank(&editor.doc.blocks[1]));
    editor.delete_backward().unwrap();
    assert_eq!(editor.export(), "Alpha\n\nTail\n");
    assert_eq!(editor.doc.blocks.len(), 2);
    assert_eq!(editor.doc_selection().caret, text_pos(&editor.doc, 0, 5));
    roundtrip(&editor.doc, "backspace blank paragraph");

    // 嵌套列表项段首退格并入前项文本（跨叶选区通用删除；审计 25·2）。
    let mut editor = RichEditor::from_source("- one\n- two\n").unwrap();
    editor.select_caret(text_pos(&editor.doc, 0, 0));
    assert!(editor.delete_backward().is_err());
    let leaves = editor.doc.editable_leaves();
    let second = leaves[1].0.clone();
    editor.select_caret(second);
    editor.delete_backward().unwrap();
    assert_eq!(editor.export(), "- onetwo\n");
    roundtrip(&editor.doc, "merge nested list items");
    assert!(editor.undo());
    assert_eq!(editor.export(), "- one\n- two\n");
    check_invariants(&editor.doc).unwrap();
}

#[test]
fn paste_single_and_soft_multiline_inserts_break_marks() {
    let mut editor = RichEditor::from_source("Hello world\n").unwrap();
    editor.select_caret(text_pos(&editor.doc, 0, 5));
    editor.paste(" brave").unwrap();
    assert_eq!(editor.export(), "Hello brave world\n");
    assert_eq!(editor.doc_selection().caret, text_pos(&editor.doc, 0, 11));
    roundtrip(&editor.doc, "single-line paste");

    // 打字合并步与粘贴独立撤销步互不吞并。
    editor.type_text("!").unwrap();
    editor.paste("?").unwrap();
    assert_eq!(editor.export(), "Hello brave!? world\n");
    assert!(editor.undo());
    assert_eq!(editor.export(), "Hello brave! world\n");
    assert!(editor.undo());
    assert_eq!(editor.export(), "Hello brave world\n");
    assert!(editor.undo());
    assert_eq!(editor.export(), "Hello world\n");
    assert!(editor.redo() && editor.redo());

    // 单换行在段内转硬换行（Break 占位对象），导出为两空格 + 换行并可往返。
    let mut editor = RichEditor::from_source("AB\n").unwrap();
    editor.select_caret(text_pos(&editor.doc, 0, 1));
    editor.paste("x\r\ny\n").unwrap();
    assert_eq!(editor.doc_selection().caret, text_pos(&editor.doc, 0, 6));
    let block = &editor.doc.blocks[0];
    assert!(
        block
            .text
            .text
            .contains(aimio_markdown::document::OBJECT_CHAR)
    );
    let marks = block.text.marks_at(2);
    assert!(matches!(
        marks.inline,
        Some(InlineObject::Break { hard: true })
    ));
    assert!(marks.link.is_none() && !marks.has_text_style());
    assert_eq!(editor.export(), "Ax  \nyB\n");
    roundtrip(&editor.doc, "soft multiline paste");
    assert!(editor.undo());
    assert_eq!(editor.export(), "AB\n");
    assert!(editor.redo());
    assert_eq!(editor.export(), "Ax  \nyB\n");

    // 空行分段：首段并入当前段，后续段新建段落，末段承接原文尾部。
    let source = "Head\n\nTail\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    editor.select_caret(text_pos(&editor.doc, 0, 4));
    editor.paste("one\n\nTWO\nthree").unwrap();
    assert_eq!(editor.export(), "Headone\n\nTWO  \nthree\n\nTail\n");
    assert!(editor.export().ends_with("\n\nTail\n"));
    let paragraph_count = editor.doc.blocks.len();
    assert_eq!(paragraph_count, 3);
    roundtrip(&editor.doc, "paragraph paste");
    assert!(editor.undo());
    assert_eq!(editor.export(), source);

    // 粘贴替换选区（跨块选区先删除并合并，再按段插入）。
    let source = "A x\n\nB y\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    let selection = DocSelection::new(text_pos(&editor.doc, 0, 1), text_pos(&editor.doc, 1, 2));
    editor.set_selection(selection);
    editor.paste("1\n\n2").unwrap();
    assert_eq!(editor.export(), "A1\n\n2y\n");
    roundtrip(&editor.doc, "paste over cross-block selection");
    assert!(editor.undo());
    assert_eq!(editor.export(), source);

    // 空文档粘贴多段建段。
    let mut editor = RichEditor::from_source("").unwrap();
    editor.paste("one\n\nTWO").unwrap();
    assert_eq!(editor.export(), "one\n\nTWO");
    assert_eq!(editor.doc.blocks.len(), 2);
    roundtrip(&editor.doc, "paste into empty doc");
}

#[test]
fn paste_code_keeps_newlines_and_unsupported_forms_are_rejected() {
    let source = "```rust\nlet a;\n```\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    let code_len = editor.doc.blocks[0].text.text.len();
    editor.select_caret(text_pos(&editor.doc, 0, code_len));
    editor.paste("\nlet b;").unwrap();
    assert_eq!(editor.export(), "```rust\nlet a;\nlet b;\n```\n");
    assert!(
        !editor.doc.blocks[0]
            .text
            .text
            .contains(aimio_markdown::document::OBJECT_CHAR)
    );
    roundtrip(&editor.doc, "paste in code block");
    assert!(editor.undo());
    assert_eq!(editor.export(), source);

    let doc = import("# Title\n").unwrap();
    let pos = DocSelection::caret(text_pos(&doc, 0, 1));
    assert!(matches!(
        paste(&doc, &pos, "a\nb",),
        Err(EditError::Unsupported(_))
    ));
    assert!(matches!(
        paste(&doc, &pos, "\n\n"),
        Err(EditError::InvalidText(_))
    ));
    assert!(matches!(
        paste(&doc, &pos, "x\u{FFFC}y"),
        Err(EditError::InvalidText(_))
    ));

    let list = import("- one\n").unwrap();
    let leaf = list.editable_leaves();
    let nested = &leaf[0].0;
    assert!(matches!(
        paste(&list, &DocSelection::caret(nested.clone()), "a\n\nb"),
        Err(EditError::Unsupported(_))
    ));
    let ok = paste(&list, &DocSelection::caret(nested.clone()), "xy\nz");
    assert!(ok.is_ok(), "soft break inside nested paragraph allowed");
}

#[test]
fn set_link_marks_roundtrip_and_rejects_invalid_ranges() {
    let source = "say hello now\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    editor.select(text_pos(&editor.doc, 0, 3), text_pos(&editor.doc, 0, 10));
    editor.set_link(Some(" https://example.com ")).unwrap();
    assert_eq!(editor.export(), "say [hello](https://example.com) now\n");
    let marks = editor.doc.blocks[0].text.marks_at(5);
    assert!(matches!(
        marks.link,
        Some(aimio_markdown::document::LinkTarget::Inline { ref url, .. }) if url == "https://example.com"
    ));
    roundtrip(&editor.doc, "set link");
    assert!(editor.undo());
    assert_eq!(editor.export(), source);
    assert!(editor.redo());
    editor.set_link(None).unwrap();
    assert_eq!(editor.export(), source);
    roundtrip(&editor.doc, "clear link");

    // 链接写在格式内部（叠加加粗）并可切换。
    let mut editor = RichEditor::from_source("hello\n").unwrap();
    editor.select(text_pos(&editor.doc, 0, 0), text_pos(&editor.doc, 0, 5));
    editor.set_link(Some("https://a.test")).unwrap();
    editor.toggle_format(FormatMark::Bold).unwrap();
    assert_eq!(editor.export(), "[**hello**](https://a.test)\n");
    roundtrip(&editor.doc, "link and bold");

    let doc = import("say hello now\n").unwrap();
    assert!(matches!(
        set_link(&doc, &leaf_sel(&doc, 0, 0..0), Some("u")),
        Err(EditError::EmptySelection)
    ));
    assert!(matches!(
        set_link(&doc, &leaf_sel(&doc, 0, 3..4), Some("u")),
        Err(EditError::Unsupported(_))
    ));
    let code = import("```\ncode\n```\n").unwrap();
    assert!(matches!(
        set_link(&code, &leaf_sel(&code, 0, 0..2), Some("u")),
        Err(EditError::Unsupported(_))
    ));
    // 跨行内对象拒绝。
    let br = import("a  \nb\n").unwrap();
    assert!(matches!(
        set_link(
            &br,
            &leaf_sel(&br, 0, 0..br.blocks[0].text.text.len()),
            Some("u")
        ),
        Err(EditError::Unsupported(_))
    ));
    // 空白 URL 等价清除链接。
    let mut editor = RichEditor::from_source("hello\n").unwrap();
    editor.set_selection(leaf_sel(&editor.doc, 0, 0..5));
    editor.set_link(Some("https://x.test")).unwrap();
    editor.set_link(Some("   ")).unwrap();
    assert_eq!(editor.export(), "hello\n");
    assert!(!EditKind::Paste.mergeable());
    assert!(!EditKind::Format.mergeable());
}

#[test]
fn cross_leaf_selection_edits_lists_quotes_and_select_all() {
    // 列表项跨选替换（delete + insert 走通用跨叶路径）与只删除。
    let source = "- item one\n- item two\n";
    let mut editor = RichEditor::from_source(source).unwrap();
    let leaves = editor.doc.editable_leaves();
    assert_eq!(leaves.len(), 2);
    let selection = DocSelection::new(
        DocPos {
            offset: 2,
            ..leaves[0].0.clone()
        },
        DocPos {
            offset: 3,
            ..leaves[1].0.clone()
        },
    );
    let plan =
        aimio_markdown::document::delete_selection(&editor.doc, &selection, EditKind::Deleting)
            .unwrap();
    assert_eq!(plan.doc_after.export(), "- itm two\n");
    roundtrip(&plan.doc_after, "cross-leaf list delete");
    editor.set_selection(selection.clone());
    editor.type_text("X").unwrap();
    assert_eq!(editor.export(), "- itXm two\n");
    roundtrip(&editor.doc, "cross-leaf list replace");
    assert!(editor.undo());
    assert_eq!(editor.export(), source);

    // 引用内两段跨选：末段后缀并入首段、空段与空引用子树清理。
    let quote = "> first para\n>\n> second para\n";
    let editor = RichEditor::from_source(quote).unwrap();
    let leaves = editor.doc.editable_leaves();
    assert_eq!(leaves.len(), 2);
    let selection = DocSelection::new(
        DocPos {
            offset: 2,
            ..leaves[0].0.clone()
        },
        DocPos {
            offset: 3,
            ..leaves[1].0.clone()
        },
    );
    let plan =
        aimio_markdown::document::delete_selection(&editor.doc, &selection, EditKind::Deleting)
            .unwrap();
    assert_eq!(plan.doc_after.export(), "> fiond para\n");
    roundtrip(&plan.doc_after, "cross-leaf quote delete");

    // 首/末块为列表的 Ctrl+A 删除清空文档，随后输入可重新建段。
    for source in ["# T\n\n- a\n- b\n", "- a\n- b\n\nTail\n"] {
        let mut editor = RichEditor::from_source(source).unwrap();
        editor.select_all();
        editor.delete_selection(EditKind::Deleting).unwrap();
        assert!(editor.doc.blocks.is_empty(), "{source:?}");
        assert_eq!(editor.export(), "");
        roundtrip(&editor.doc, "select all with list");
        editor.type_text("New").unwrap();
        assert_eq!(editor.export(), "New");
        roundtrip(&editor.doc, "type after select all with list");
    }

    // 首/末块为代码块的 Ctrl+A 删除与再输入。
    for source in [
        "```rust\nlet a;\n```\n\nTail\n",
        "Head\n\n```rust\nlet a;\n```\n",
        "```rust\nlet a;\n```\n\n- b\n",
    ] {
        let mut editor = RichEditor::from_source(source).unwrap();
        editor.select_all();
        editor.delete_selection(EditKind::Deleting).unwrap();
        assert!(editor.doc.blocks.is_empty(), "{source:?}");
        editor.type_text("X").unwrap();
        assert_eq!(editor.export(), "X");
        roundtrip(&editor.doc, "select all with code");
    }

    // 跨叶剪切等价的 delete + 撤销恢复。
    let mut editor = RichEditor::from_source("> alpha\n>\n> beta\n").unwrap();
    let leaves = editor.doc.editable_leaves();
    let selection = DocSelection::new(
        leaves[0].1.clone(),
        DocPos {
            offset: 2,
            ..leaves[1].0.clone()
        },
    );
    editor.set_selection(selection);
    editor.delete_selection(EditKind::Deleting).unwrap();
    assert_eq!(editor.export(), "> alphata\n");
    roundtrip(&editor.doc, "cross-leaf nested cut");
    assert!(editor.undo());
    assert_eq!(editor.export(), "> alpha\n>\n> beta\n");
}
