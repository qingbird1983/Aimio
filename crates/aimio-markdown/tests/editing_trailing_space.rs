//! 编辑态行尾空白回归（Q-200）：键入空格后光标必须随每个空格前进，
//! 文字插入后空格的视觉位置与模型一致（普通段落/代码块/表格单元格/源码框/软折行）。
//! 阅读态保持原口径（行尾空白不计宽）。

use aimio_markdown::document::{BlockKind, DocPos, EditKind, PlacePath, RichEditor};
use aimio_markdown::query;
use aimio_markdown::typeset::UiState;

mod common;

use common::MockText;

fn caret_xy(editor: &RichEditor, width: f32, editing: bool) -> (f32, f32) {
    let laid = common::lay(&editor.doc, width, editing, &UiState::default());
    let rect = query::caret_rect(&laid, &MockText, &editor.selection.caret)
        .unwrap_or_else(|| panic!("caret rect for {:?}", editor.selection.caret));
    (rect.x, rect.y)
}

/// 展开全部媒体源码卡后的编辑态光标位置（Phase-22 源码卡默认折叠）。
fn caret_xy_revealed(editor: &RichEditor, width: f32) -> (f32, f32) {
    let mut ui = UiState::default();
    for block in &editor.doc.blocks {
        ui.block_mut(block.id).source_reveal = 1000;
    }
    let laid = common::lay(&editor.doc, width, true, &ui);
    let rect = query::caret_rect(&laid, &MockText, &editor.selection.caret)
        .unwrap_or_else(|| panic!("caret rect for {:?}", editor.selection.caret));
    (rect.x, rect.y)
}

fn caret_at(editor: &mut RichEditor, block: usize, path: PlacePath, offset: usize) {
    let id = editor.doc.blocks[block].id;
    editor.select_caret(DocPos {
        block: id,
        path,
        offset,
    });
}

#[test]
fn trailing_spaces_advance_caret_in_editing_layout() {
    let mut editor = RichEditor::from_source("ab\n").unwrap();
    caret_at(&mut editor, 0, PlacePath::Text, 2);
    let (x0, _) = caret_xy(&editor, 700.0, true);
    editor.type_text_assisted(" ").unwrap();
    let (x1, _) = caret_xy(&editor, 700.0, true);
    editor.type_text_assisted(" ").unwrap();
    let (x2, _) = caret_xy(&editor, 700.0, true);
    let step = x1 - x0;
    assert!(step > 1.0, "space must advance caret: x0={x0} x1={x1}");
    assert!(
        ((x2 - x1) - step).abs() < 0.01,
        "each space advances equally: {x0} {x1} {x2}"
    );
    // 空格后的文字排在空格之后，光标继续前进。
    editor.type_text_assisted("c").unwrap();
    let (x3, _) = caret_xy(&editor, 700.0, true);
    assert!(
        x3 > x2 + 1.0,
        "text after spaces advances caret: {x2} -> {x3}"
    );
    assert_eq!(editor.doc.blocks[0].text.text, "ab  c");

    // 阅读态保持原口径：行尾空白不计入行宽（代码块保留文本空格，可验证光标位置）。
    let mut reading = RichEditor::from_source("```rust\nab  \n```\n").unwrap();
    assert_eq!(reading.doc.blocks[0].text.text.len(), 4);
    caret_at(&mut reading, 0, PlacePath::Text, 4);
    let (rx, _) = caret_xy(&reading, 700.0, false);
    let x_end = {
        let laid = common::lay(&reading.doc, 700.0, false, &UiState::default());
        let end = DocPos {
            block: reading.doc.blocks[0].id,
            path: PlacePath::Text,
            offset: 2,
        };
        query::caret_rect(&laid, &MockText, &end)
            .expect("reading caret")
            .x
    };
    assert!(
        (rx - x_end).abs() < 0.01,
        "reading layout trims trailing spaces: {rx} vs {x_end}"
    );
}

#[test]
fn trailing_spaces_advance_caret_in_code_table_and_source_boxes() {
    // 代码块。
    let mut editor = RichEditor::from_source("```rust\nlet x = 1;\n```\n").unwrap();
    let len = editor.doc.blocks[0].text.text.len();
    caret_at(&mut editor, 0, PlacePath::Text, len);
    let (x0, _) = caret_xy(&editor, 700.0, true);
    editor.type_text_assisted(" ").unwrap();
    let (x1, _) = caret_xy(&editor, 700.0, true);
    assert!(
        x1 > x0 + 1.0,
        "code block trailing space advances caret: {x0} -> {x1}"
    );

    // 表格单元格。
    let mut editor = RichEditor::from_source("| H1 | H2 |\n| --- | --- |\n| ab | cd |\n").unwrap();
    caret_at(&mut editor, 0, PlacePath::Cell(0), 2);
    let (x0, _) = caret_xy(&editor, 700.0, true);
    editor.type_text_assisted(" ").unwrap();
    let (x1, _) = caret_xy(&editor, 700.0, true);
    assert!(
        x1 > x0 + 1.0,
        "table cell trailing space advances caret: {x0} -> {x1}"
    );

    // HTML 块级源码卡（编辑态展开；公式块已改走浮层，不再有源码卡）。
    let mut editor = RichEditor::from_source("<div>x</div>\n").unwrap();
    let id = editor.doc.blocks[0].id;
    let raw = match &editor.doc.blocks[0].kind {
        BlockKind::HtmlBlock { raw } => raw.clone(),
        other => panic!("expected html block, got {other:?}"),
    };
    let len = raw.len();
    editor.select_caret(DocPos {
        block: id,
        path: PlacePath::Text,
        offset: len,
    });
    let (x0, _) = caret_xy_revealed(&editor, 700.0);
    let source = format!("{raw} ");
    editor
        .edit_source_block(id, &source, source.len(), EditKind::Typing)
        .expect("append space to html source");
    let (x1, _) = caret_xy_revealed(&editor, 700.0);
    assert!(
        x1 > x0 + 1.0,
        "html source box trailing space advances caret: {x0} -> {x1}"
    );

    // Definition 源码框（编辑态显示）。
    let mut editor =
        RichEditor::from_source("[ref]: https://e.com \"Title\"\n\nSee [ref][ref].\n").unwrap();
    let id = editor.doc.blocks[0].id;
    let raw = match &editor.doc.blocks[0].kind {
        BlockKind::Definition { raw } => raw.clone(),
        other => panic!("expected definition, got {other:?}"),
    };
    editor.select_caret(DocPos {
        block: id,
        path: PlacePath::Text,
        offset: raw.len(),
    });
    let (x0, _) = caret_xy(&editor, 700.0, true);
    let with_space = format!("{raw} ");
    editor
        .edit_source_block(id, &with_space, raw.len() + 1, EditKind::Typing)
        .expect("append space to definition");
    let (x1, _) = caret_xy(&editor, 700.0, true);
    assert!(
        x1 > x0 + 1.0,
        "definition source box trailing space advances caret: {x0} -> {x1}"
    );
}

#[test]
fn trailing_spaces_advance_caret_in_inline_math_paragraph() {
    let mut editor = RichEditor::from_source("a $x$\n").unwrap();
    let len = editor.doc.blocks[0].text.text.len();
    caret_at(&mut editor, 0, PlacePath::Text, len);
    let (x0, _) = caret_xy(&editor, 700.0, true);
    editor.type_text_assisted(" ").unwrap();
    let laid = common::lay(&editor.doc, 700.0, true, &UiState::default());
    let block = &laid.blocks[0];
    eprintln!(
        "text={:?} lines={:?}",
        block.text,
        block
            .lines
            .iter()
            .map(|l| l.range.clone())
            .collect::<Vec<_>>()
    );
    for span in &block.spans {
        eprintln!("span {:?} {:?}", span.range, span.model);
    }
    eprintln!(
        "model text={:?} runs={:?}",
        editor.doc.blocks[0].text.text, editor.doc.blocks[0].text.runs
    );
    let (x1, _) = caret_xy(&editor, 700.0, true);
    assert!(
        x1 > x0 + 1.0,
        "inline math paragraph trailing space advances caret: {x0} -> {x1}"
    );
}

#[test]
fn trailing_spaces_keep_advancing_across_soft_wrap() {
    // 100px 列宽 + 等宽 9.6px/字：连续空格应逐个推进光标，并在超宽处折到下一行。
    let mut editor = RichEditor::from_source("ab\n").unwrap();
    caret_at(&mut editor, 0, PlacePath::Text, 2);
    let mut last = caret_xy(&editor, 100.0, true);
    for index in 0..14 {
        editor.type_text_assisted(" ").unwrap();
        let next = caret_xy(&editor, 100.0, true);
        let moved = next.0 > last.0 + 0.1 || next.1 > last.1 + 0.5;
        assert!(
            moved,
            "space {index} must advance caret: {last:?} -> {next:?}"
        );
        last = next;
    }
}
