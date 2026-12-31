//! Phase-20 M1 输入辅助核心回归：行内定界符转换、智能标点、自动配对与不误触发。

use aimio_markdown::document::{BlockKind, DocPos, DocSelection, PlacePath, RichEditor, import};

fn set_caret(editor: &mut RichEditor, top: usize, offset: usize) {
    let id = editor.doc.blocks[top].id;
    editor.select_caret(DocPos {
        block: id,
        path: PlacePath::Text,
        offset,
    });
}

fn type_chars(editor: &mut RichEditor, text: &str) {
    for ch in text.chars() {
        editor
            .type_text_assisted(&ch.to_string())
            .unwrap_or_else(|error| panic!("type {ch:?}: {error}"));
    }
}

fn top_text(editor: &RichEditor, top: usize) -> &str {
    &editor.doc.blocks[top].text.text
}

fn roundtrip(editor: &RichEditor) {
    let export = editor.export().to_owned();
    let reimported = import(&export).unwrap_or_else(|error| panic!("reimport {export:?}: {error}"));
    assert_eq!(
        reimported.semantic_hash(),
        editor.doc.semantic_hash(),
        "roundtrip mismatch for {export:?}"
    );
}

#[test]
fn delimiters_convert_to_marks_in_one_typing_group() {
    // (open, close, content, expected text, mark 名)
    let cases = [
        ("**", "**", "粗", "中文粗", "bold"),
        ("*", "*", "斜", "中文斜", "italic"),
        ("_", "_", "斜", "中文斜", "italic"),
        ("__", "__", "粗", "中文粗", "bold"),
        ("~~", "~~", "删", "中文删", "delete"),
        ("==", "==", "亮", "中文亮", "highlight"),
        ("`", "`", "码", "中文码", "code"),
    ];
    for (open, close, content, expected, mark) in cases {
        let mut editor = RichEditor::from_source("中文\n").expect("parse");
        set_caret(&mut editor, 0, "中文".len());
        type_chars(&mut editor, &format!("{open}{content}{close}"));
        assert_eq!(top_text(&editor, 0), expected, "{open}{content}{close}");
        let marks = editor.doc.blocks[0].text.marks_at("中文".len());
        let marked = match mark {
            "bold" => marks.bold,
            "italic" => marks.italic,
            "delete" => marks.delete,
            "highlight" => marks.highlight,
            "code" => marks.code,
            other => panic!("unknown mark {other}"),
        };
        assert!(
            marked,
            "mark {mark} missing for {open}{content}{close}: {:?}",
            editor.doc.blocks[0].text.runs
        );
        // 未残留定界符，导出往返语义一致。
        assert!(
            !top_text(&editor, 0).contains(['*', '_', '~', '=', '`']),
            "literal delimiter left for {open}{content}{close}"
        );
        roundtrip(&editor);
        // 一次撤销退回整段输入之前（规则不另占撤销步，不残留字面定界符）。
        assert!(editor.undo());
        assert_eq!(top_text(&editor, 0), "中文", "undo {open}{content}{close}");
    }
}

#[test]
fn delimiters_skip_code_blocks_and_boundary_traps() {
    // 字母/数字紧贴开定界符：不转换（防 a*b*c / 2*3*4 误伤）。
    for source in ["a", "2"] {
        let mut editor = RichEditor::from_source(&format!("{source}\n")).expect("parse");
        set_caret(&mut editor, 0, 1);
        type_chars(&mut editor, "*b*");
        assert_eq!(top_text(&editor, 0), format!("{source}*b*"));
        assert!(!editor.doc.blocks[0].text.marks_at(2).italic);
    }
    // 空内容 `****` 不转换。
    let mut editor = RichEditor::from_source("中文\n").expect("parse");
    set_caret(&mut editor, 0, "中文".len());
    type_chars(&mut editor, "****");
    assert_eq!(top_text(&editor, 0), "中文****");
    // 代码块内不做定界符转换（仍保留括号配对）。
    let mut editor = RichEditor::from_source("```rust\nlet x = 1;\n```\n").expect("parse");
    let len = editor.doc.blocks[0].text.text.len();
    assert!(matches!(
        editor.doc.blocks[0].kind,
        BlockKind::CodeBlock { .. }
    ));
    set_caret(&mut editor, 0, len);
    type_chars(&mut editor, "**x**");
    assert_eq!(&top_text(&editor, 0)[len..], "**x**");
    assert!(
        editor.doc.blocks[0]
            .text
            .runs
            .iter()
            .all(|run| run.marks.is_plain())
    );
    // 中文紧邻边界允许（`这是**粗体**。`）。
    let mut editor = RichEditor::from_source("这是\n").expect("parse");
    set_caret(&mut editor, 0, "这是".len());
    type_chars(&mut editor, "**粗体**。");
    assert_eq!(top_text(&editor, 0), "这是粗体。");
    assert!(editor.doc.blocks[0].text.marks_at("这是".len()).bold);
}

#[test]
fn smart_punctuation_converts_dashes_and_ellipsis_but_keeps_line_start_rules() {
    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 1);
    type_chars(&mut editor, "--");
    assert_eq!(top_text(&editor, 0), "a—b");
    roundtrip(&editor);

    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 1);
    type_chars(&mut editor, "...");
    assert_eq!(top_text(&editor, 0), "a…b");
    roundtrip(&editor);

    // 行首/空白后的 `--` 保留（不抢 `---` 分隔线输入）。
    let mut editor = RichEditor::from_source("x y\n").expect("parse");
    set_caret(&mut editor, 0, 2);
    type_chars(&mut editor, "--");
    assert_eq!(top_text(&editor, 0), "x --y");
    let mut editor = RichEditor::from_source("x\n").expect("parse");
    set_caret(&mut editor, 0, 0);
    type_chars(&mut editor, "---");
    assert_eq!(top_text(&editor, 0), "---x");
}

#[test]
fn auto_pair_inserts_closers_and_wraps_selection() {
    // 空选区：光标居中补闭合，随后键入内容留在括号内。
    for (open, close) in [('(', ')'), ('[', ']'), ('"', '"'), ('\'', '\'')] {
        let mut editor = RichEditor::from_source("ab\n").expect("parse");
        set_caret(&mut editor, 0, 2);
        editor.type_text_assisted(&open.to_string()).expect("pair");
        assert_eq!(top_text(&editor, 0), format!("ab{open}{close}"));
        assert_eq!(editor.doc_selection().caret.offset, 2 + open.len_utf8());
        editor.type_text_assisted("x").expect("content");
        assert_eq!(top_text(&editor, 0), format!("ab{open}x{close}"));
    }
    // 右侧为 ASCII 字母/数字时不补闭合。
    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 0);
    editor.type_text_assisted("(").expect("no pair");
    assert_eq!(top_text(&editor, 0), "(ab");
    // 有选区：包裹选区文本，光标落闭字符之后，原文本样式保留。
    let mut editor = RichEditor::from_source("word\n").expect("parse");
    let id = editor.doc.blocks[0].id;
    let start = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 0,
    };
    let end = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 4,
    };
    editor.set_selection(DocSelection::new(start, end));
    editor.type_text_assisted("(").expect("wrap");
    assert_eq!(top_text(&editor, 0), "(word)");
    assert_eq!(editor.doc_selection().caret.offset, 6);
    roundtrip(&editor);
    // 代码块允许括号配对。
    let mut editor = RichEditor::from_source("```rust\nlet x = 1;\n```\n").expect("parse");
    let len = editor.doc.blocks[0].text.text.len();
    set_caret(&mut editor, 0, len);
    editor.type_text_assisted("(").expect("code pair");
    assert_eq!(&top_text(&editor, 0)[len..], "()");
    assert_eq!(editor.doc_selection().caret.offset, len + 1);
}

#[test]
fn delimiter_conversion_exits_mark_for_following_text() {
    let mut editor = RichEditor::from_source("中文\n").expect("parse");
    set_caret(&mut editor, 0, "中文".len());
    type_chars(&mut editor, "**粗**");
    assert_eq!(top_text(&editor, 0), "中文粗");
    assert!(editor.doc.blocks[0].text.marks_at("中文".len()).bold);
    // 转换后退出新格式：后续键入回到普通样式。
    type_chars(&mut editor, "普通");
    assert_eq!(top_text(&editor, 0), "中文粗普通");
    let plain_at = "中文粗".len();
    assert!(!editor.doc.blocks[0].text.marks_at(plain_at).bold);
    assert_eq!(editor.export(), "中文**粗**普通\n");
    // 可再次用定界符进入格式，完成后再次退出。
    type_chars(&mut editor, "**再粗**");
    assert_eq!(top_text(&editor, 0), "中文粗普通再粗");
    assert!(
        editor.doc.blocks[0]
            .text
            .marks_at(plain_at + "普通".len())
            .bold
    );
    type_chars(&mut editor, "尾");
    assert_eq!(top_text(&editor, 0), "中文粗普通再粗尾");
    let tail_at = plain_at + "普通再粗".len();
    assert!(!editor.doc.blocks[0].text.marks_at(tail_at).bold);
    roundtrip(&editor);

    // 在已有外层样式内转换：只退出新加的格式，外层样式保留。
    let mut editor = RichEditor::from_source("**外**\n").expect("parse");
    set_caret(&mut editor, 0, "外".len());
    type_chars(&mut editor, "*斜*");
    assert_eq!(top_text(&editor, 0), "外斜");
    let slant_at = "外".len();
    assert!(editor.doc.blocks[0].text.marks_at(slant_at).bold);
    assert!(editor.doc.blocks[0].text.marks_at(slant_at).italic);
    type_chars(&mut editor, "续");
    let after_at = "外斜".len();
    assert!(editor.doc.blocks[0].text.marks_at(after_at).bold);
    assert!(!editor.doc.blocks[0].text.marks_at(after_at).italic);
    roundtrip(&editor);
}

#[test]
fn closer_typing_skips_existing_pair_closer() {
    for (open, close) in [('(', ')'), ('[', ']'), ('"', '"'), ('\'', '\'')] {
        let mut editor = RichEditor::from_source("ab\n").expect("parse");
        set_caret(&mut editor, 0, 2);
        type_chars(&mut editor, &format!("{open}x"));
        assert_eq!(top_text(&editor, 0), format!("ab{open}x{close}"));
        assert_eq!(editor.doc_selection().caret.offset, 2 + open.len_utf8() + 1);
        let before = top_text(&editor, 0).to_owned();
        type_chars(&mut editor, &close.to_string());
        assert_eq!(top_text(&editor, 0), before, "skip {close}");
        assert_eq!(
            editor.doc_selection().caret.offset,
            2 + open.len_utf8() + 1 + close.len_utf8()
        );
        type_chars(&mut editor, "y");
        assert_eq!(top_text(&editor, 0), format!("ab{open}x{close}y"));
    }
    // 右侧不是同类闭字符时正常插入。
    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 1);
    type_chars(&mut editor, ")]");
    assert_eq!(top_text(&editor, 0), "a)]b");

    // 代码块同口径；跳过不改文档、不占撤销步，也不打断键入分组。
    let source = "```rust\nlet x = 1;\n```\n";
    let mut editor = RichEditor::from_source(source).expect("parse");
    let len = editor.doc.blocks[0].text.text.len();
    set_caret(&mut editor, 0, len);
    type_chars(&mut editor, "(");
    type_chars(&mut editor, ")");
    assert_eq!(&top_text(&editor, 0)[len..], "()");
    assert_eq!(editor.doc_selection().caret.offset, len + 2);
    assert!(editor.undo());
    assert_eq!(top_text(&editor, 0).len(), len);
}

#[test]
fn smart_input_rolls_back_and_empty_pairs_delete_together() {
    // 定界符转换后紧接 Backspace：还原字面原文，而不是删一个内容字符。
    let mut editor = RichEditor::from_source("中文\n").expect("parse");
    set_caret(&mut editor, 0, "中文".len());
    type_chars(&mut editor, "**粗**");
    assert_eq!(top_text(&editor, 0), "中文粗");
    editor.backspace().expect("rollback delimiter");
    assert_eq!(top_text(&editor, 0), "中文**粗**");
    assert!(!editor.doc.blocks[0].text.marks_at("中文".len()).bold);
    assert_eq!(editor.doc_selection().caret.offset, "中文**粗**".len());
    editor.backspace().expect("delete literal char");
    assert_eq!(top_text(&editor, 0), "中文**粗*");

    // 智能标点同样回退字面序列。
    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 1);
    type_chars(&mut editor, "--");
    assert_eq!(top_text(&editor, 0), "a—b");
    editor.backspace().expect("rollback dash");
    assert_eq!(top_text(&editor, 0), "a--b");
    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 1);
    type_chars(&mut editor, "...");
    assert_eq!(top_text(&editor, 0), "a…b");
    editor.backspace().expect("rollback ellipsis");
    assert_eq!(top_text(&editor, 0), "a...b");

    // 空配对退格一次删整对。
    for (open, close) in [('(', ')'), ('[', ']'), ('"', '"'), ('\'', '\'')] {
        let mut editor = RichEditor::from_source("ab\n").expect("parse");
        set_caret(&mut editor, 0, 2);
        editor.type_text_assisted(&open.to_string()).expect("pair");
        assert_eq!(top_text(&editor, 0), format!("ab{open}{close}"));
        editor.backspace().expect("delete empty pair");
        assert_eq!(
            top_text(&editor, 0),
            "ab",
            "empty pair {open}{close} removed together"
        );
    }
}

#[test]
fn tab_exits_active_pair_to_closer_end() {
    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 2);
    type_chars(&mut editor, "(x");
    assert_eq!(top_text(&editor, 0), "ab(x)");
    assert!(editor.tab_out_pair(), "caret inside pair tabs out");
    assert_eq!(editor.doc_selection().caret.offset, "ab(x)".len());
    type_chars(&mut editor, "y");
    assert_eq!(top_text(&editor, 0), "ab(x)y");

    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 2);
    type_chars(&mut editor, "\"x");
    assert_eq!(top_text(&editor, 0), "ab\"x\"");
    assert!(editor.tab_out_pair(), "quote pair tabs out");
    assert_eq!(editor.doc_selection().caret.offset, "ab\"x\"".len());

    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 1);
    assert!(!editor.tab_out_pair(), "plain text does not consume tab");
}

#[test]
fn plain_type_text_does_not_apply_assist() {
    // `type_text` 保持原语义（辅助只在显式 `type_text_assisted` / 编辑页开关路径启用）。
    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 1);
    editor.type_text("(").expect("plain");
    assert_eq!(top_text(&editor, 0), "a(b");
    let mut editor = RichEditor::from_source("ab\n").expect("parse");
    set_caret(&mut editor, 0, 1);
    editor.type_text("--").expect("plain");
    assert_eq!(top_text(&editor, 0), "a--b");
}
