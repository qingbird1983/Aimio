//! 编辑态行尾空白回归（Q-200）：键入空格后光标必须随每个空格前进，
//! 文字插入后空格的视觉位置与模型一致（普通段落/代码块/表格单元格/源码框/软折行）。
//! 阅读态保持原口径（行尾空白不计宽）。

mod common;
use common::PlannerSourceBlockExt;

use aimio_markdown::document::{BlockKind, DocPos, EditKind, EditPlanner, PlacePath};
use aimio_markdown::query;
use aimio_markdown::typeset::{SourceDisplay, UiState};

use common::MockText;

fn caret_xy(editor: &EditPlanner, width: f32, editing: bool) -> (f32, f32) {
    let laid = common::lay(&editor.doc, width, editing, &UiState::default());
    let rect = query::caret_rect(&laid, &MockText, &editor.doc_selection().caret)
        .unwrap_or_else(|| panic!("caret rect for {:?}", editor.doc_selection().caret));
    (rect.x, rect.y)
}

/// 统一块级源码卡展开后的卡内源字节光标位置（`SourceDisplay.expanded` 驱动）。
fn source_caret_xy(editor: &EditPlanner, width: f32, block: usize, byte: usize) -> (f32, f32) {
    let id = editor.doc.blocks[block].id;
    let mut display = SourceDisplay::EMPTY;
    display.expand(id);
    let laid = common::lay_with_display(&editor.doc, width, true, &UiState::default(), &display);
    let rect = query::source_card_caret_rect(&laid, &MockText, id, byte)
        .unwrap_or_else(|| panic!("source card caret rect for block {id} byte {byte}"));
    (rect.x, rect.y)
}

fn caret_at(editor: &mut EditPlanner, block: usize, path: PlacePath, offset: usize) {
    let id = editor.doc.blocks[block].id;
    editor.select_caret(DocPos {
        block: id,
        path,
        offset,
    });
}

#[test]
fn trailing_spaces_advance_caret_in_editing_layout() {
    let mut editor = EditPlanner::from_markdown("ab\n").unwrap();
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
    let mut reading = EditPlanner::from_markdown("```rust\nab  \n```\n").unwrap();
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
        rx > x_end + 1.0,
        "reading layout shares trailing-space caret geometry: {rx} vs {x_end}"
    );
}

#[test]
fn trailing_spaces_advance_caret_in_code_table_and_source_boxes() {
    // 代码块。
    let mut editor = EditPlanner::from_markdown("```rust\nlet x = 1;\n```\n").unwrap();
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
    let mut editor =
        EditPlanner::from_markdown("| H1 | H2 |\n| --- | --- |\n| ab | cd |\n").unwrap();
    caret_at(&mut editor, 0, PlacePath::Cell(0), 2);
    let (x0, _) = caret_xy(&editor, 700.0, true);
    editor.type_text_assisted(" ").unwrap();
    let (x1, _) = caret_xy(&editor, 700.0, true);
    assert!(
        x1 > x0 + 1.0,
        "table cell trailing space advances caret: {x0} -> {x1}"
    );

    // HTML 块级源码卡（编辑态展开；公式块已改走浮层，不再有源码卡）。
    let mut editor = EditPlanner::from_markdown("<div>x</div>\n").unwrap();
    let id = editor.doc.blocks[0].id;
    let raw = match &editor.doc.blocks[0].kind {
        BlockKind::HtmlBlock { raw } => raw.clone(),
        other => panic!("expected html block, got {other:?}"),
    };
    let len = raw.len();
    let start = editor.doc.blocks[0].source.start;
    editor.select_caret(DocPos {
        block: id,
        path: PlacePath::Text,
        offset: len,
    });
    let (x0, _) = source_caret_xy(&editor, 700.0, 0, start + len);
    let source = format!("{raw} ");
    editor
        .apply_source_block(id, &source, source.len(), EditKind::Typing)
        .expect("append space to html source");
    let end = editor.doc.blocks[0].source.end;
    let (x1, _) = source_caret_xy(&editor, 700.0, 0, end);
    assert!(
        x1 > x0 + 1.0,
        "html source box trailing space advances caret: {x0} -> {x1}"
    );

    // Definition（Q-241·D2 两态零高，不再提供源码框编辑面；尾随空格光标机制由
    // 上面的 HTML 块源码卡段与 Frontmatter 展开框继续覆盖）。
    let editor =
        EditPlanner::from_markdown("[ref]: https://e.com \"Title\"\n\nSee [ref][ref].\n").unwrap();
    assert!(
        matches!(editor.doc.blocks[0].kind, BlockKind::Definition { .. }),
        "definition stays its own block in the model"
    );
    let laid = common::lay(&editor.doc, 700.0, true, &UiState::default());
    assert_eq!(laid.blocks[0].height, 0.0, "definition renders zero height");
}

#[test]
fn trailing_spaces_advance_caret_in_inline_math_paragraph() {
    let mut editor = EditPlanner::from_markdown("a $x$\n").unwrap();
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
    let mut editor = EditPlanner::from_markdown("ab\n").unwrap();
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
