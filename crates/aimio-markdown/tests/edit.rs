//! W1 事务 / 选区 / 撤销重做 / 合法性拒绝测试。

use std::ops::Range;

use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, EditError, EditKind, EditPlanner, FormatMark, InlineObject,
    PlacePath, RichDoc, check_invariants, delete_selection, import, insert_text, split_block,
    toggle_format, toggle_task,
};

fn roundtrip(doc: &RichDoc, context: &str) {
    check_invariants(doc).unwrap_or_else(|error| panic!("{context}: invariants: {error}"));
    let text = doc.export();
    let reimported = import(text).unwrap_or_else(|error| panic!("{context}: reimport: {error}"));
    check_invariants(&reimported)
        .unwrap_or_else(|error| panic!("{context}: re-import invariants: {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        doc.semantic_hash(),
        "{context}: semantic mismatch\nexport:\n{text}\nblocks orig: {:#?}\nblocks new: {:#?}",
        doc.blocks,
        reimported.blocks
    );
}

fn text_pos(doc: &RichDoc, top: usize, offset: usize) -> DocPos {
    DocPos {
        block: doc.blocks[top].id,
        path: PlacePath::Text,
        offset,
    }
}

fn leaf_sel(doc: &RichDoc, top: usize, range: Range<usize>) -> DocSelection {
    DocSelection::new(
        text_pos(doc, top, range.start),
        text_pos(doc, top, range.end),
    )
}

fn source_of(doc: &RichDoc) -> String {
    doc.export().to_owned()
}

#[test]
fn corpus_docs_satisfy_invariants() {
    let sources = [
        "",
        "# 标题\n\n段落 **粗体** 与 *斜体*\n",
        "- [x] 完成\n- [ ] 待办\n  - 嵌套\n",
        "> [!NOTE] 标题\n> 正文 **粗体**\n>\n> 第二段\n",
        "```rust\nfn main() {}\n```\n",
        "| a | b |\n| :-- | :-: |\n| c \\| d | **e** |\n",
        "| a | b |\n| --- | --- |\n| c |\n",
        "行内 $x^2$ 与 ==高亮== 与 `code` 与 [链接](https://e.com)\n",
        "正文[^n]\n\n[^n]: 脚注\n",
        "[^n]:\n",
        "-\n\n>\n",
        "[x][ref]\n\n[ref]: https://e.com\n",
        "[![图](a.png)](https://e.com) 与 **<kbd>Ctrl</kbd>**\n",
        "---\ntitle: hi\n---\n\n# H\n",
    ];
    for source in sources {
        let doc = import(source).unwrap();
        check_invariants(&doc).unwrap_or_else(|error| panic!("source {source:?}: {error}"));
        roundtrip(&doc, source);
    }
}

#[test]
fn typing_emits_typing_edits_and_roundtrips() {
    let mut editor = EditPlanner::from_markdown("hello").unwrap();
    let end = text_pos(&editor.doc, 0, 5);
    editor.select_caret(end);
    editor.type_text(" ").unwrap();
    editor.type_text("world").unwrap();
    assert_eq!(editor.source(), "hello world");
    let edits = editor.take_pending_edits();
    assert_eq!(edits.len(), 2);
    assert!(edits.iter().all(|edit| edit.kind == EditKind::Typing));
    assert_eq!(edits[0].range, 5..5);
    assert!(!edits[0].insert.is_empty());
    assert!(edits[1].insert.contains("world"));
    roundtrip(&editor.doc, "typing");
}

#[test]
fn ime_commit_and_typing_emit_distinct_edit_kinds() {
    let mut editor = EditPlanner::from_markdown("a").unwrap();
    let end = text_pos(&editor.doc, 0, 1);
    editor.select_caret(end);
    editor.ime_commit("中文").unwrap();
    editor.type_text("b").unwrap();
    assert_eq!(editor.source(), "a中文b");
    let edits = editor.take_pending_edits();
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[0].kind, EditKind::Ime);
    assert_eq!(edits[1].kind, EditKind::Typing);
    roundtrip(&editor.doc, "ime");
}

#[test]
fn backspace_and_delete_forward_edit_text() {
    let mut editor = EditPlanner::from_markdown("abcd").unwrap();
    let end = text_pos(&editor.doc, 0, 4);
    editor.select_caret(end);
    editor.delete_backward().unwrap();
    editor.delete_backward().unwrap();
    assert_eq!(editor.source(), "ab");
    editor.type_text("X").unwrap();
    assert_eq!(editor.source(), "abX");
    assert_eq!(
        editor
            .take_pending_edits()
            .iter()
            .filter(|edit| edit.kind == EditKind::Deleting)
            .count(),
        2
    );
    roundtrip(&editor.doc, "delete");

    let mut editor = EditPlanner::from_markdown("abcd").unwrap();
    editor.select_caret(text_pos(&editor.doc, 0, 0));
    editor.delete_forward().unwrap();
    editor.delete_forward().unwrap();
    assert_eq!(editor.source(), "cd");
    assert_eq!(editor.doc_selection().caret, text_pos(&editor.doc, 0, 0));
}

#[test]
fn split_block_keeps_untouched_bytes() {
    let source = "# Head\n\nHello world\n\nTail **bold**\n";
    let mut editor = EditPlanner::from_markdown(source).unwrap();
    let block1 = editor.doc.blocks[1].id;
    let split_at = DocPos {
        block: block1,
        path: PlacePath::Text,
        offset: 5,
    };
    editor.select_caret(split_at.clone());
    editor.split_at_caret().unwrap();
    assert_eq!(editor.doc.blocks.len(), 4);
    assert_eq!(editor.doc.blocks[1].text.text, "Hello");
    assert_eq!(editor.doc.blocks[2].text.text, " world");
    let exported = editor.source().to_owned();
    assert!(
        exported.starts_with("# Head\n\nHello\n\n&#32;world\n\n"),
        "{exported:?}"
    );
    assert!(exported.ends_with("\n\nTail **bold**\n"), "{exported:?}");
    assert_eq!(editor.doc_selection().caret.block, editor.doc.blocks[2].id);
    assert_eq!(editor.doc_selection().caret.offset, 0);
    roundtrip(&editor.doc, "split");

    // 跨块选区并入首块：末块后缀并入首块、删中间顶层块；尾块字节不变。
    let b1 = editor.doc.blocks[1].id;
    let b2 = editor.doc.blocks[2].id;
    let start = DocPos {
        block: b1,
        path: PlacePath::Text,
        offset: 3,
    };
    let end = DocPos {
        block: b2,
        path: PlacePath::Text,
        offset: 3,
    };
    editor.select(start, end);
    let plan = delete_selection(&editor.doc, &editor.doc_selection(), EditKind::Deleting).unwrap();
    editor.apply(plan);
    assert_eq!(editor.doc.blocks[1].text.text, "Helrld");
    assert_eq!(editor.doc.blocks.len(), 3);
    assert_eq!(editor.source(), "# Head\n\nHelrld\n\nTail **bold**\n");
    roundtrip(&editor.doc, "cross-block delete");
}

#[test]
fn deleting_all_text_prunes_paragraphs_and_can_revive() {
    let source = "Alpha\n\nBeta\n\nGamma\n";
    let mut editor = EditPlanner::from_markdown(source).unwrap();
    let beta = editor.doc.blocks[1].id;
    let beta_len = editor.doc.blocks[1].text.text.len();
    editor.select(
        DocPos {
            block: beta,
            path: PlacePath::Text,
            offset: 0,
        },
        DocPos {
            block: beta,
            path: PlacePath::Text,
            offset: beta_len,
        },
    );
    editor.delete_selection(EditKind::Deleting).unwrap();
    assert_eq!(editor.source(), "Alpha\n\nGamma\n");
    assert_eq!(editor.doc.blocks.len(), 2);
    assert_eq!(editor.doc_selection().caret.block, editor.doc.blocks[1].id);
    assert_eq!(editor.doc_selection().caret.offset, 0);
    roundtrip(&editor.doc, "prune middle paragraph");

    // 全选删除清空文档 → 再输入自动建段。
    let mut editor = EditPlanner::from_markdown("First\n\nSecond **bold**\n").unwrap();
    editor.select_all();
    editor.delete_selection(EditKind::Deleting).unwrap();
    assert!(editor.doc.blocks.is_empty());
    assert_eq!(editor.source(), "");
    assert_eq!(editor.doc_selection(), DocSelection::caret(DocPos::start()));
    roundtrip(&editor.doc, "empty doc");
    editor.type_text("New").unwrap();
    assert_eq!(editor.source(), "New");
    roundtrip(&editor.doc, "revived doc");
}

#[test]
fn replacing_or_deleting_last_editable_paragraph_keeps_edit_anchor() {
    for tail in ["---", "<div>raw</div>", "![alt](pic.png)"] {
        let source = format!("Hello\n\n{tail}\n");
        let mut editor = EditPlanner::from_markdown(&source).unwrap();
        editor.select(text_pos(&editor.doc, 0, 0), text_pos(&editor.doc, 0, 5));
        editor.type_text("X").unwrap();
        assert_eq!(
            editor.source(),
            format!("X\n\n{tail}\n"),
            "replace with {tail}"
        );
        roundtrip(&editor.doc, tail);

        // 先删选区（只剩不可编辑块）再键入：不能落到 block id 0 哨兵。
        let mut editor = EditPlanner::from_markdown(&source).unwrap();
        editor.select(text_pos(&editor.doc, 0, 0), text_pos(&editor.doc, 0, 5));
        editor.delete_selection(EditKind::Deleting).unwrap();
        assert_eq!(editor.source(), format!("{tail}\n"), "delete with {tail}");
        assert_ne!(editor.doc_selection().caret.block, 0);
        editor.type_text("X").unwrap();
        assert_eq!(
            editor.source(),
            format!("X\n\n{tail}\n"),
            "type after delete with {tail}"
        );
        roundtrip(&editor.doc, tail);
    }

    // 全选多段（结尾是不可编辑块）后键入。
    let mut editor = EditPlanner::from_markdown("A\n\nB\n\n---\n").unwrap();
    editor.select_all();
    editor.type_text("X").unwrap();
    assert_eq!(editor.source(), "X\n\n---\n");
    roundtrip(&editor.doc, "select all with trailing rule");
}

#[test]
fn format_toggle_marks_roundtrip_and_mixed_selection_normalizes() {
    let mut editor = EditPlanner::from_markdown("hello world").unwrap();
    editor.select(
        leaf_sel(&editor.doc, 0, 0..5).anchor,
        leaf_sel(&editor.doc, 0, 0..5).caret,
    );
    editor.toggle_format(FormatMark::Bold).unwrap();
    assert_eq!(editor.source(), "**hello** world");
    roundtrip(&editor.doc, "bold");
    assert_eq!(editor.take_pending_edits().len(), 1);

    // 与已有加粗相交的斜体选区：跨 run 编解码仍语义一致。
    editor.select(
        leaf_sel(&editor.doc, 0, 3..8).anchor,
        leaf_sel(&editor.doc, 0, 3..8).caret,
    );
    editor.toggle_format(FormatMark::Italic).unwrap();
    roundtrip(&editor.doc, "bold+italic overlap");
    let text = &editor.doc.blocks[0].text;
    assert!(text.marks_at(0).bold && !text.marks_at(0).italic);
    assert!(text.marks_at(4).bold && text.marks_at(4).italic);
    assert!(text.marks_at(6).italic && !text.marks_at(6).bold);
    assert_eq!(editor.take_pending_edits().len(), 1);

    // 混合选区切换粗体：归一到全开；再切一次全关。
    editor.select(
        leaf_sel(&editor.doc, 0, 0..11).anchor,
        leaf_sel(&editor.doc, 0, 0..11).caret,
    );
    editor.toggle_format(FormatMark::Bold).unwrap();
    roundtrip(&editor.doc, "mixed bold on");
    let text = &editor.doc.blocks[0].text;
    assert!(text.runs.iter().all(|run| run.marks.bold));
    editor.toggle_format(FormatMark::Bold).unwrap();
    roundtrip(&editor.doc, "mixed bold off");
    assert!(
        editor.doc.blocks[0]
            .text
            .runs
            .iter()
            .all(|run| !run.marks.bold)
    );

    // 选区含空白边界：空白外移，样式落在非空白字符上。
    let mut editor = EditPlanner::from_markdown("a b c").unwrap();
    let range = leaf_sel(&editor.doc, 0, 1..3);
    editor.select(range.anchor, range.caret);
    editor.toggle_format(FormatMark::Bold).unwrap();
    roundtrip(&editor.doc, "bold with leading space");
    assert_eq!(editor.source(), "a **b** c");
    assert!(!editor.doc.blocks[0].text.marks_at(1).bold);
    assert!(editor.doc.blocks[0].text.marks_at(2).bold);

    // 代码块无 marks；格式切换拒绝。
    let mut editor = EditPlanner::from_markdown("```\ncode\n```\n").unwrap();
    editor.select(
        leaf_sel(&editor.doc, 0, 0..4).anchor,
        leaf_sel(&editor.doc, 0, 0..4).caret,
    );
    assert!(matches!(
        editor.toggle_format(FormatMark::Bold),
        Err(EditError::Unsupported(_))
    ));
    // 跨行选区不能切 code；含行内对象的选区拒绝。
    let mut editor = EditPlanner::from_markdown("para\nline").unwrap();
    editor.select(
        leaf_sel(&editor.doc, 0, 0..3).anchor,
        leaf_sel(&editor.doc, 0, 4..8).caret,
    );
    assert!(matches!(
        editor.toggle_format(FormatMark::Code),
        Err(EditError::Unsupported(_))
    ));
    let mut editor = EditPlanner::from_markdown("a ![x](u) b").unwrap();
    editor.select(
        leaf_sel(&editor.doc, 0, 0..5).anchor,
        leaf_sel(&editor.doc, 0, 0..5).caret,
    );
    assert!(matches!(
        editor.toggle_format(FormatMark::Bold),
        Err(EditError::Unsupported(_))
    ));
}

#[test]
fn all_mark_combinations_roundtrip_across_run_boundaries() {
    use aimio_markdown::document::{Block, Eol, Marks, RichText, semantic_hash, serialize_block};
    let bits = [
        FormatMark::Bold,
        FormatMark::Italic,
        FormatMark::Delete,
        FormatMark::Highlight,
    ];
    let all_subsets: Vec<Vec<FormatMark>> = (0u8..16)
        .map(|mask| {
            bits.iter()
                .enumerate()
                .filter(|(bit, _)| mask & (1 << bit) != 0)
                .map(|(_, mark)| *mark)
                .collect()
        })
        .collect();
    let mut checked = 0usize;
    for left in &all_subsets {
        for right in &all_subsets {
            let mut rich = RichText::default();
            let mut left_marks = Marks::default();
            for mark in left {
                set_test_mark(&mut left_marks, *mark);
            }
            let mut right_marks = Marks::default();
            for mark in right {
                set_test_mark(&mut right_marks, *mark);
            }
            rich.push("甲a", left_marks);
            rich.push("乙b", right_marks);
            let block = Block::new(BlockKind::Paragraph, rich, Vec::new());
            let exported = serialize_block(&block, Eol::Lf)
                .unwrap_or_else(|error| panic!("combo {left:?} / {right:?}: serialize: {error}"));
            let reimported =
                import(&exported).unwrap_or_else(|error| panic!("{exported:?}: {error}"));
            let reimported_hash = semantic_hash(&reimported.blocks[0]);
            let original_hash = semantic_hash(&block);
            if reimported_hash != original_hash {
                panic!(
                    "combo {left:?} / {right:?}, export={exported:?}\norig={:#?}\nnew={:#?}",
                    block.text, reimported.blocks[0].text
                );
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 256);
}

fn set_test_mark(marks: &mut aimio_markdown::document::Marks, mark: FormatMark) {
    match mark {
        FormatMark::Bold => marks.bold = true,
        FormatMark::Italic => marks.italic = true,
        FormatMark::Delete => marks.delete = true,
        FormatMark::Highlight => marks.highlight = true,
        FormatMark::Code => marks.code = true,
    }
}

#[test]
fn dialect_sub_sup_import_and_roundtrip() {
    // Q-241·T6:方言下标/上标导入为样式位、导出还原 `~x~`/`^x^`(roundtrip 保真);
    // 与删除线并存时双波浪/单波浪定界符不互相吞并。
    let source = "H~2~O 与 x^2^ 与 ~~删除~~ 内 ~下~\n";
    let doc = import(source).unwrap();
    roundtrip(&doc, "dialect sub/sup");

    let sub_slices: Vec<&str> = doc.blocks[0]
        .text
        .runs
        .iter()
        .filter(|run| run.marks.sub)
        .map(|run| &doc.blocks[0].text.text[run.range.clone()])
        .collect();
    assert!(
        sub_slices.contains(&"2"),
        "H~2~O yields a sub-marked run, got {sub_slices:?}"
    );
    assert!(
        doc.blocks[0].text.runs.iter().any(|run| run.marks.sup),
        "x^2^ yields a sup-marked run"
    );
    assert!(
        doc.blocks[0].text.runs.iter().any(|run| run.marks.delete),
        "~~…~~ stays strikethrough"
    );
}

#[test]
fn literal_caret_text_escapes_on_export_and_roundtrips() {
    // 审计 45·1:字面 `^…^` 文本导出必须转义成 `\^`,否则再次导入会被当成上标并丢字符。
    let source = "a\\^b\\^c\n";
    let doc = import(source).unwrap();
    assert_eq!(doc.blocks[0].text.text, "a^b^c");
    let exported = aimio_markdown::document::serialize_block(&doc.blocks[0], doc.eol).unwrap();
    assert!(
        exported.contains("a\\^b\\^c"),
        "literal caret must be escaped, got {exported:?}"
    );
    let again = import(&exported).unwrap();
    assert_eq!(again.blocks[0].text.text, "a^b^c");
    assert!(
        !again.blocks[0].text.runs.iter().any(|run| run.marks.sup),
        "literal carets must not become superscript"
    );
    let mut edited = import("a^b^c\n").unwrap();
    edited
        .edit_block(0, |block| {
            block.text = block.text.clone();
        })
        .unwrap();
    roundtrip(&edited, "literal caret caret text");
}

#[test]
fn sub_sup_html_fallback_roundtrips_with_marks() {
    // 审计 45·7：下标/上标的 HTML 回退（`<sub>`/`<sup>`）导入须还原为 sub/sup 样式位。
    let html = import("<sub>a</sub><strong><sub>b</sub></strong> 与 <sup>1</sup>\n").unwrap();
    check_invariants(&html).unwrap();
    let text = &html.blocks[0].text;
    let b = text.text.find('b').unwrap();
    assert!(
        text.marks_at(b).sub && text.marks_at(b).bold,
        "nested sub+bold"
    );
    let one = text.text.find('1').unwrap();
    assert!(text.marks_at(one).sup, "sup restored");

    let doc = import("~a **b** c~\n").unwrap();
    check_invariants(&doc).unwrap();
    let b = doc.blocks[0].text.text.find('b').unwrap();
    assert!(doc.blocks[0].text.marks_at(b).sub && doc.blocks[0].text.marks_at(b).bold);
    let exported = aimio_markdown::document::serialize_block(&doc.blocks[0], doc.eol).unwrap();
    let again = import(&exported).unwrap_or_else(|error| panic!("reimport {exported:?}: {error}"));
    check_invariants(&again).unwrap();
    assert_eq!(again.blocks[0].text.text, doc.blocks[0].text.text);
    let b = again.blocks[0].text.text.find('b').unwrap();
    assert!(
        again.blocks[0].text.marks_at(b).sub && again.blocks[0].text.marks_at(b).bold,
        "HTML fallback keeps sub+bold: {exported:?}"
    );
    assert_eq!(again.semantic_hash(), doc.semantic_hash());

    // 下标内删除线（回退 `<sub>~~x~~</sub>`）同样往返。
    let del = import("<sub>~~x~~</sub>\n").unwrap();
    let x = del.blocks[0].text.text.find('x').unwrap();
    assert!(del.blocks[0].text.marks_at(x).sub && del.blocks[0].text.marks_at(x).delete);
}

#[test]
fn sub_around_inline_math_keeps_literal_tildes() {
    // 审计 45 附录：`~$x$~` 的公式对象不能携带样式位——定界符保留字面，不丢 `~`。
    let doc = import("~$x$~ 与 ~a~\n").unwrap();
    check_invariants(&doc).unwrap();
    assert_eq!(doc.blocks[0].text.text, "~\u{FFFC}~ 与 a");
    assert!(doc.blocks[0].text.runs.iter().any(|run| run.marks.sub));
    let exported = aimio_markdown::document::serialize_block(&doc.blocks[0], doc.eol).unwrap();
    assert!(
        exported.contains("$x$"),
        "math preserved in export: {exported:?}"
    );
    let again = import(&exported).unwrap();
    assert_eq!(
        again.blocks[0].text.text, doc.blocks[0].text.text,
        "exported: {exported:?}"
    );
    let math = doc.blocks[0].text.text.find('\u{FFFC}').unwrap();
    assert!(!doc.blocks[0].text.marks_at(math).sub);
}

#[test]
fn html_formatting_tags_import_as_marks_and_fallback_roundtrips() {
    let source = "a <strong>粗</strong>b <em>斜</em> <del>删</del> <mark>亮</mark> <b>粗2</b><i>斜2</i><s>删2</s>\n";
    let doc = import(source).unwrap();
    check_invariants(&doc).unwrap();
    let rt = &doc.blocks[0].text;
    let marks = |needle: &str| {
        let start = rt.text.find(needle).unwrap();
        rt.marks_at(start)
    };
    assert!(marks("粗").bold && !marks("粗").italic);
    assert!(marks("斜").italic && !marks("斜").bold);
    assert!(marks("删").delete);
    assert!(marks("亮").highlight);
    assert!(marks("粗2").bold);
    assert!(marks("斜2").italic);
    assert!(marks("删2").delete);

    let nested = import("<strong>a <em>b</em> c</strong>\n").unwrap();
    check_invariants(&nested).unwrap();
    let rt = &nested.blocks[0].text;
    assert!(rt.marks_at(0).bold && !rt.marks_at(0).italic);
    let b_start = rt.text.find('b').unwrap();
    assert!(rt.marks_at(b_start).bold && rt.marks_at(b_start).italic);
    let c_start = rt.text.find('c').unwrap();
    assert!(rt.marks_at(c_start).bold && !rt.marks_at(c_start).italic);

    // 未配对的格式标签保持 RawHtml 原子对象。
    let unmatched = import("x <strong>y\n").unwrap();
    check_invariants(&unmatched).unwrap();
    assert!(unmatched.blocks[0].text.runs.iter().any(|run| matches!(
        &run.marks.inline,
        Some(InlineObject::RawHtml { raw }) if raw == "<strong>"
    )));

    // 标点侧翼无法用 CommonMark 强调定界符表示时退回 HTML 标签并往返。
    let mut editor = EditPlanner::from_markdown("a!b").unwrap();
    editor.select(
        leaf_sel(&editor.doc, 0, 1..2).anchor,
        leaf_sel(&editor.doc, 0, 1..2).caret,
    );
    editor.toggle_format(FormatMark::Bold).unwrap();
    assert_eq!(editor.source(), "a<strong>!</strong>b");
    roundtrip(&editor.doc, "bold punctuation fallback");
    assert!(editor.doc.blocks[0].text.marks_at(1).bold);

    let mut editor = EditPlanner::from_markdown("a!b").unwrap();
    editor.select(
        leaf_sel(&editor.doc, 0, 1..2).anchor,
        leaf_sel(&editor.doc, 0, 1..2).caret,
    );
    editor.toggle_format(FormatMark::Delete).unwrap();
    assert_eq!(editor.source(), "a<del>!</del>b");
    roundtrip(&editor.doc, "delete punctuation fallback");

    // 转义文本节点旁的 == 高亮会被自定义高亮拆分漏掉 → 退回 <mark>。
    let mut editor = EditPlanner::from_markdown("!*k>bd>\n").unwrap();
    editor.select(
        leaf_sel(&editor.doc, 0, 2..7).anchor,
        leaf_sel(&editor.doc, 0, 2..7).caret,
    );
    editor.toggle_format(FormatMark::Highlight).unwrap();
    assert!(editor.source().contains("<mark>"));
    roundtrip(&editor.doc, "highlight fallback");
    assert!(editor.doc.blocks[0].text.marks_at(2).highlight);
}

#[test]
fn table_cell_edits_and_task_toggle() {
    let source = "| A | B |\n| --- | --- |\n| 1 | 2 |\n\n尾段\n";
    let mut doc = import(source).unwrap();
    let table_id = doc.blocks[0].id;
    let cell_pos = DocPos {
        block: table_id,
        path: PlacePath::Cell(3),
        offset: 1,
    };
    let plan = insert_text(&doc, &DocSelection::caret(cell_pos), "X", EditKind::Typing).unwrap();
    assert_eq!(plan.selection_after.caret.offset, 2);
    doc = plan.doc_after;
    assert_eq!(
        doc.export(),
        "| A | B |\n| --- | --- |\n| 1 | 2X |\n\n尾段\n"
    );
    roundtrip(&doc, "table cell insert");
    assert!(doc.export().ends_with("\n\n尾段\n"));

    // 表格内跨单元格选区删除。
    let start = DocPos {
        block: table_id,
        path: PlacePath::Cell(1),
        offset: 0,
    };
    let end = DocPos {
        block: table_id,
        path: PlacePath::Cell(2),
        offset: 1,
    };
    let plan = delete_selection(&doc, &DocSelection::new(start, end), EditKind::Deleting).unwrap();
    doc = plan.doc_after;
    roundtrip(&doc, "table cross-cell delete");
    let BlockKind::Table { header, rows, .. } = &doc.blocks[0].kind else {
        panic!("table expected");
    };
    assert_eq!(header[1].text, "");
    assert_eq!(rows[0][0].text, "");
    assert_eq!(rows[0][1].text, "2X");

    // 任务勾选切换 + 撤销。
    let task_source = "- [ ] todo\n- [x] done\n";
    let mut editor = EditPlanner::from_markdown(task_source).unwrap();
    let first_item = editor.doc.blocks[0].children[0].id;
    let start = editor.doc.start_pos();
    editor.select_caret(start);
    editor.toggle_task(first_item).unwrap();
    assert_eq!(editor.source(), "- [x] todo\n- [x] done\n");
    roundtrip(&editor.doc, "task toggle");
    assert_eq!(editor.take_pending_edits().len(), 1);

    // 非任务 ListItem 拒绝切换。
    let ordinary = import("- plain\n").unwrap();
    let id = ordinary.blocks[0].children[0].id;
    let sel = DocSelection::caret(ordinary.start_pos());
    assert!(matches!(
        toggle_task(&ordinary, id, &sel),
        Err(EditError::Unsupported(_))
    ));
}

#[test]
fn heading_split_and_newline_rejection() {
    let mut editor = EditPlanner::from_markdown("# Title\n\nbody\n").unwrap();
    let id = editor.doc.blocks[0].id;
    editor.select_caret(DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 2,
    });
    editor.split_at_caret().unwrap();
    assert_eq!(editor.doc.blocks.len(), 3);
    assert!(matches!(
        editor.doc.blocks[0].kind,
        BlockKind::Heading { level: 1 }
    ));
    assert!(matches!(editor.doc.blocks[1].kind, BlockKind::Paragraph));
    assert_eq!(editor.source(), "# Ti\n\ntle\n\nbody\n");
    roundtrip(&editor.doc, "heading split");

    // 标题内拒绝换行插入。
    let doc = import("# Title\n").unwrap();
    let pos = text_pos(&doc, 0, 1);
    assert!(matches!(
        insert_text(&doc, &DocSelection::caret(pos), "a\nb", EditKind::Paste),
        Err(EditError::Unsupported(_))
    ));
    // 段落同样拒绝换行（W1 仅代码块允许换行；多行粘贴由 W3 分段处理）。
    let doc = import("para\n").unwrap();
    assert!(matches!(
        insert_text(
            &doc,
            &DocSelection::caret(text_pos(&doc, 0, 1)),
            "a\nb",
            EditKind::Paste
        ),
        Err(EditError::Unsupported(_))
    ));
}

#[test]
fn invalid_positions_and_ranges_are_rejected_without_side_effects() {
    let source = "abc\n\n| A |\n| --- |\n| x |\n";
    let doc = import(source).unwrap();
    let id = doc.blocks[0].id;
    let sel = |pos: DocPos| DocSelection::caret(pos);
    // 非字符边界与越界。
    assert!(matches!(
        insert_text(
            &doc,
            &sel(DocPos {
                block: id,
                path: PlacePath::Text,
                offset: 9
            }),
            "x",
            EditKind::Typing
        ),
        Err(EditError::InvalidPosition(_))
    ));
    assert!(matches!(
        insert_text(
            &doc,
            &sel(DocPos {
                block: 999,
                path: PlacePath::Text,
                offset: 0
            }),
            "x",
            EditKind::Typing
        ),
        Err(EditError::InvalidPosition(_))
    ));
    assert!(matches!(
        insert_text(
            &doc,
            &sel(DocPos {
                block: id,
                path: PlacePath::Cell(0),
                offset: 0
            }),
            "x",
            EditKind::Typing
        ),
        Err(EditError::InvalidPosition(_))
    ));
    // 多字节字符中间。
    let doc_cjk = import("中文").unwrap();
    let cjk_id = doc_cjk.blocks[0].id;
    assert!(matches!(
        insert_text(
            &doc_cjk,
            &sel(DocPos {
                block: cjk_id,
                path: PlacePath::Text,
                offset: 1
            }),
            "x",
            EditKind::Typing
        ),
        Err(EditError::InvalidPosition(_))
    ));
    // 非法文本。
    assert!(matches!(
        insert_text(&doc, &sel(text_pos(&doc, 0, 0)), "", EditKind::Typing),
        Err(EditError::InvalidText(_))
    ));
    assert!(matches!(
        insert_text(
            &doc,
            &sel(text_pos(&doc, 0, 0)),
            "\u{FFFC}",
            EditKind::Typing
        ),
        Err(EditError::InvalidText(_))
    ));
    // 空选区删除/格式。
    assert!(matches!(
        delete_selection(&doc, &sel(text_pos(&doc, 0, 0)), EditKind::Deleting),
        Err(EditError::EmptySelection)
    ));
    assert!(matches!(
        toggle_format(&doc, &sel(text_pos(&doc, 0, 0)), FormatMark::Bold),
        Err(EditError::EmptySelection)
    ));
    // 拆分边界：段首拆分 = 上方插空段（审计 27·16）；段尾回车合法（新建空段落，投影不变）。
    {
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
        assert_eq!(head.doc_after.blocks[1].text.text, "abc");
        roundtrip(&head.doc_after, "split at paragraph head");
    }
    let end_split = split_block(&doc, &text_pos(&doc, 0, 3)).unwrap();
    assert_eq!(end_split.doc_after.export(), source);
    assert_eq!(end_split.selection_after.caret.offset, 0);
    assert!(
        matches!(end_split.doc_after.blocks[1].kind, BlockKind::Paragraph)
            && end_split.doc_after.blocks[1].text.is_empty()
    );
    roundtrip(&end_split.doc_after, "split at paragraph end");
    // 表格块不可拆分。
    let table_id = doc.blocks[1].id;
    assert!(matches!(
        split_block(
            &doc,
            &DocPos {
                block: table_id,
                path: PlacePath::Cell(0),
                offset: 1
            }
        ),
        Err(EditError::Unsupported(_))
    ));
    // 原文档未被修改。
    assert_eq!(doc.export(), source);
    check_invariants(&doc).unwrap();

    // 编辑器拒绝非法操作后状态不变。
    let mut editor = EditPlanner::from_markdown(source).unwrap();
    let before = source_of(&editor.doc);
    assert!(editor.type_text("").is_err());
    assert_eq!(editor.source(), before);
    assert!(editor.take_pending_edits().is_empty());
}

#[test]
fn plain_text_gfm_autolink_literals_are_escaped_and_roundtrip() {
    for input in [
        "https://x.test",
        "http://x.test/path",
        "www.example.com",
        "me@example.com",
    ] {
        let mut editor = EditPlanner::from_markdown("Hello world\n").unwrap();
        let id = editor.doc.blocks[0].id;
        editor.select_caret(DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 5,
        });
        editor.type_text(&format!(" {input}")).unwrap();
        let doc = editor.doc.clone();
        assert!(doc.blocks[0].text.text.contains(input));
        let exported = doc.export().to_owned();
        let reimported = import(&exported).unwrap_or_else(|error| panic!("{input}: {error}"));
        assert_eq!(
            reimported.semantic_hash(),
            doc.semantic_hash(),
            "input {input:?}, exported {exported:?}"
        );
        assert!(
            !reimported.blocks[0]
                .text
                .runs
                .iter()
                .any(|run| run.marks.link.is_some()),
            "exported plain URL must not reimport as a link: {exported:?}"
        );

        let mut solo = EditPlanner::from_markdown("x\n").unwrap();
        solo.select_all();
        solo.type_text(input).unwrap();
        let solo_doc = solo.doc.clone();
        let exported_solo = solo_doc.export().to_owned();
        let reimported_solo = import(&exported_solo).unwrap();
        assert_eq!(
            reimported_solo.semantic_hash(),
            solo_doc.semantic_hash(),
            "solo input {input:?}, exported {exported_solo:?}"
        );
        assert!(
            !reimported_solo.blocks[0]
                .text
                .runs
                .iter()
                .any(|run| run.marks.link.is_some()),
            "solo plain URL became link: {exported_solo:?}"
        );
    }
}
