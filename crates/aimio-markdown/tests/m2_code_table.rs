//! Phase-13 M2a：代码块/表格可编辑范围、表格导航事务、空单元格锚点、滚动平移几何与代码卡命中。

use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, EditPlanner, PlacePath, TableEdit, TableEnter, import,
    table_context, table_enter_action, table_step_selection,
};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, HitPayload, Point, Scene};
use aimio_markdown::typeset::{Item, LaidDoc, UiState};

mod common;

use common::{MockText, scene_of};

/// 本文件口径：宽度可调的阅读列（转发共享桩）。
fn lay_with(
    doc: &aimio_markdown::document::RichDoc,
    width: f32,
    editing: bool,
    ui: &UiState,
) -> LaidDoc {
    common::lay(doc, width, editing, ui)
}

fn actions(scene: &Scene) -> Vec<(ActionKind, u64, String)> {
    scene
        .hits
        .iter()
        .filter_map(|hit| match &hit.payload {
            HitPayload::Action {
                kind,
                scope,
                payload,
            } => Some((*kind, *scope, payload.clone())),
            _ => None,
        })
        .collect()
}

fn cell(block: u64, index: u32, offset: usize) -> DocPos {
    DocPos {
        block,
        path: PlacePath::Cell(index),
        offset,
    }
}

#[test]
fn code_block_edit_scope_actions_and_boundaries() {
    let doc = import("```rust\nfn main() {}\n```\n\nTail\n").unwrap();
    let code_id = doc.blocks[0].id;
    let tail_id = doc.blocks[1].id;
    let code_start = DocPos {
        block: code_id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&doc, &code_start));

    // 首/尾退格删除不跨块（不吞 Tail / 不删上一块文本）。
    let mut editor = EditPlanner::new(doc.clone());
    editor.select_caret(code_start.clone());
    assert!(editor.backspace().is_err());
    assert_eq!(editor.source(), "```rust\nfn main() {}\n```\n\nTail\n");
    let code_end = DocPos {
        offset: "fn main() {}".len(),
        ..code_start.clone()
    };
    editor.select_caret(code_end.clone());
    assert!(editor.delete_forward().is_err());
    assert_eq!(editor.source(), "```rust\nfn main() {}\n```\n\nTail\n");

    // Enter 在代码块续行（结构规则），一步撤销。
    editor.select_caret(code_end);
    editor.enter(false).expect("code enter");
    assert!(editor.source().starts_with("```rust\nfn main() {}\n\n```"));
    assert_eq!(editor.take_pending_edits().len(), 1);
    let _ = tail_id;

    // 编辑态代码卡：语言胶囊命中常开；悬停显示折行/复制按钮；复制胶囊带源码载荷。
    let ui = UiState {
        block_hover: Some(code_id),
        ..Default::default()
    };
    let laid = lay_with(&doc, 800.0, true, &ui);
    let scene = scene_of(&laid, &ui);
    let found = actions(&scene);
    assert!(
        found
            .iter()
            .any(|(kind, scope, _)| *kind == ActionKind::CodeLanguage && *scope == code_id),
        "language pill action: {found:?}"
    );
    assert!(
        found
            .iter()
            .any(|(kind, scope, _)| *kind == ActionKind::CodeCopy && *scope == code_id),
        "hover copy action: {found:?}"
    );
    assert!(
        found
            .iter()
            .any(|(kind, _, _)| *kind == ActionKind::CodeWrap)
    );
    let copy_payload = found
        .iter()
        .find(|(kind, _, _)| *kind == ActionKind::CodeCopy)
        .map(|(_, _, payload)| payload.clone())
        .unwrap();
    assert_eq!(copy_payload, "fn main() {}");

    // 复制反馈标签：copied 时 a11y 名走 preview-code-copied。
    let mut copied_ui = UiState::default();
    copied_ui.block_mut(code_id).copied = true;
    let copied = scene_of(&lay_with(&doc, 800.0, true, &copied_ui), &copied_ui);
    assert!(
        copied
            .a11y
            .iter()
            .any(|node| node.name == "[preview-code-copied]"),
        "copied feedback label"
    );

    // 阅读态不生成语言胶囊操作（保持只读语义）。
    let read = scene_of(
        &lay_with(&doc, 800.0, false, &UiState::default()),
        &UiState::default(),
    );
    assert!(
        actions(&read)
            .iter()
            .all(|(kind, _, _)| *kind != ActionKind::CodeLanguage),
        "reading mode keeps language pill inert"
    );
}

#[test]
fn code_hover_chrome_is_ephemeral_and_recolors_in_scene() {
    use aimio_markdown::scene::{Color, DrawOp};
    use aimio_markdown::typeset::{Item, RenderStyle};
    let doc = import("```rust\nfn main() {}\n```\n").unwrap();
    let code_id = doc.blocks[0].id;
    let ui = UiState {
        block_hover: Some(code_id),
        ..Default::default()
    };
    let laid = common::lay(&doc, 800.0, false, &ui);
    // 悬停胶囊不在 layout items 里（排版期只留静态 chrome 几何/配色）。
    assert!(
        laid.blocks[0].items.iter().all(|item| !matches!(
            item,
            Item::Action {
                kind: ActionKind::CodeCopy | ActionKind::CodeWrap,
                ..
            }
        )),
        "hover pills are block chrome, not layout actions"
    );
    let scene = scene_of(&laid, &ui);
    assert!(
        actions(&scene)
            .iter()
            .any(|(kind, scope, _)| *kind == ActionKind::CodeCopy && *scope == code_id)
    );
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let hover_fill = style.colors.code_pill_hover;
    let hovered = UiState {
        block_hover: Some(code_id),
        block_hover_action: Some((code_id, ActionKind::CodeCopy)),
        ..Default::default()
    };
    let scene = scene_of(&laid, &hovered);
    assert!(
        scene.ops.iter().any(|op| matches!(
            op,
            DrawOp::Rect(rect) if rect.fill == Some(hover_fill)
        )),
        "scene recolors hovered pill with code_pill_hover"
    );
}

#[test]
fn table_empty_cell_anchor_navigation_and_boundaries() {
    let markdown = "| H1 | H2 |\n| :--- | ---: |\n| alpha |  |\n";
    let doc = import(markdown).unwrap();
    let table_id = doc.blocks[0].id;
    let BlockKind::Table { .. } = &doc.blocks[0].kind else {
        panic!("table block");
    };

    // 空单元格（Cell 3）在编辑态可落光标/点击命中；阅读态不生成空占位行。
    let edit = lay_with(&doc, 600.0, true, &UiState::default());
    let empty_pos = cell(table_id, 3, 0);
    assert!(query::caret::editable_pos(&doc, &empty_pos));
    let rect = query::caret_rect(&edit, &MockText, &empty_pos).expect("empty cell caret rect");
    assert!(rect.height > 1.0);
    let hit = query::caret::hit_editable_pos(
        &edit,
        &doc,
        &MockText,
        Point::new(rect.x + 6.0, rect.y + rect.height * 0.5),
    )
    .expect("click empty cell");
    assert_eq!(hit.path, PlacePath::Cell(3));
    assert_eq!(hit.offset, 0);
    // 点击单元格文字末字之后仍落在该单元格末尾（多叶拼接块内末边界映射）。
    let line_end = cell(table_id, 0, 2);
    let caret = query::caret_rect(&edit, &MockText, &line_end).expect("header cell end caret");
    let hit = query::caret::hit_editable_pos(
        &edit,
        &doc,
        &MockText,
        Point::new(caret.x + 3.0, caret.y + caret.height * 0.5),
    )
    .expect("click past last character");
    assert_eq!(hit.path, PlacePath::Cell(0));
    assert_eq!(hit.offset, 2);

    let read = lay_with(&doc, 600.0, false, &UiState::default());
    assert!(
        query::caret_rect(&read, &MockText, &empty_pos).is_none(),
        "reading layout has no editable anchor for empty cell"
    );
    assert_no_zero_width_leak(&read);

    // 单元格上下文与菜单可用性（核心规则）。
    let ctx = table_context(&doc, &cell(table_id, 2, 0)).expect("ctx body");
    assert_eq!((ctx.row, ctx.col, ctx.cols, ctx.rows), (1, 0, 2, 1));
    assert!(ctx.can(TableEdit::InsertRowAbove));
    assert!(ctx.can(TableEdit::DeleteRow));
    assert!(ctx.can(TableEdit::DeleteCol));
    let head = table_context(&doc, &cell(table_id, 0, 0)).expect("ctx header");
    assert_eq!((head.row, head.col), (0, 0));
    assert!(!head.can(TableEdit::InsertRowAbove));
    assert!(!head.can(TableEdit::DeleteRow));
    let narrow = import("| A |\n| - |\n| 1 |\n").unwrap();
    let narrow_ctx = table_context(&narrow, &cell(narrow.blocks[0].id, 0, 0)).unwrap();
    assert!(!narrow_ctx.can(TableEdit::DeleteCol));

    // Tab/Shift+Tab：下一格并全选内容；首/末格不动。
    let first = DocSelection::caret(cell(table_id, 0, 0));
    let next = table_step_selection(&doc, &first, true).expect("next cell");
    assert_eq!(next.anchor.path, PlacePath::Cell(1));
    assert_eq!(next.caret.path, PlacePath::Cell(1));
    assert_eq!(next.caret.offset, 2);
    assert!(!next.is_empty());
    let back = table_step_selection(&doc, &next, false).expect("prev cell");
    assert_eq!(back.caret.path, PlacePath::Cell(0));
    assert_eq!(back.caret.offset, 2);
    assert!(table_step_selection(&doc, &first, false).is_none());
    let last = DocSelection::caret(cell(table_id, 3, 0));
    assert!(table_step_selection(&doc, &last, true).is_none());

    // Enter：表头进入下一行同列（文档不变）；末行插入新行（一步撤销）。
    assert!(matches!(
        table_enter_action(&doc, &first),
        Some(TableEnter::Select(sel)) if sel.caret.path == PlacePath::Cell(2)
    ));
    assert_eq!(
        table_enter_action(&doc, &DocSelection::caret(cell(table_id, 2, 0))),
        Some(TableEnter::InsertRow)
    );
    let mut editor = EditPlanner::new(doc.clone());
    editor.select_caret(cell(table_id, 0, 0));
    assert!(editor.table_enter().expect("table enter"));
    assert_eq!(editor.source(), markdown);
    assert_eq!(editor.doc_selection().caret.path, PlacePath::Cell(2));
    editor.select_caret(cell(table_id, 2, 0));
    assert!(editor.table_enter().expect("table enter inserts row"));
    assert_eq!(
        editor.source(),
        "| H1 | H2 |\n| :--- | ---: |\n| alpha |  |\n|  |  |\n"
    );
    assert_eq!(editor.doc_selection().caret.path, PlacePath::Cell(4));
    // 后续表结构断言基于原表：重置规划器（历史归 TextDoc，不在规划器测试重放）。
    let mut editor = EditPlanner::new(import(markdown).unwrap());

    // table_tab facade：前进选中 Cell 1 内容，Shift+Tab 返回 Cell 0。
    editor.select_caret(cell(table_id, 0, 0));
    assert!(editor.table_tab(false));
    assert_eq!(editor.doc_selection().caret.path, PlacePath::Cell(1));
    assert_eq!(editor.doc_selection().anchor.offset, 0);
    assert_eq!(editor.doc_selection().caret.offset, 2);
    assert!(editor.table_tab(true));
    assert_eq!(editor.doc_selection().caret.path, PlacePath::Cell(0));
    assert_eq!(editor.doc_selection().caret.offset, 2);

    // 单元格首/尾退格删除不跨格；表内结构操作经核心事务并一步撤销。
    editor.select_caret(cell(table_id, 2, 0));
    assert!(editor.backspace().is_err());
    assert_eq!(editor.source(), markdown);
    editor.select_caret(cell(table_id, 2, 5));
    assert!(editor.delete_forward().is_err());
    assert_eq!(editor.source(), markdown);
    editor
        .edit_table(table_id, 1, 1, TableEdit::InsertColRight)
        .expect("insert col");
    assert!(
        editor
            .source()
            .starts_with("| H1 | H2 |  |\n| :--- | ---: | --- |")
    );
    let mut editor = EditPlanner::new(import(markdown).unwrap());
    editor
        .edit_table(
            table_id,
            1,
            0,
            TableEdit::SetAlign(aimio_markdown::document::Align::Center),
        )
        .expect("align");
    assert!(editor.source().starts_with("| H1 | H2 |\n| :---: | ---: |"));
}

fn assert_no_zero_width_leak(laid: &LaidDoc) {
    assert!(
        laid.blocks
            .iter()
            .all(|block| !block.text.contains('\u{200b}')),
        "reading layout must not include empty-cell anchor text"
    );
}

#[test]
fn horizontal_scroll_translates_query_geometry() {
    let markdown = "| a | b | c | d | e | f | g |\n| - | - | - | - | - | - | - |\n| 1111 | 2222 | 3333 | 4444 | 5555 | 6666 | 7777 |\n";
    let doc = import(markdown).unwrap();
    let table_id = doc.blocks[0].id;
    let base = lay_with(&doc, 260.0, true, &UiState::default());
    let block = base.blocks.first().expect("table block");
    assert!(
        !block.scrolls.is_empty(),
        "narrow viewport exposes scroll region"
    );
    let region = &block.scrolls[0];
    let table_border = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("table border");
    assert!(
        (region.rect.y + region.rect.height - block.height).abs() < 0.01,
        "scroll region reaches block bottom"
    );
    assert!(
        region.rect.height >= table_border.height + 12.0 - 0.01,
        "scroll region reserves bottom room for the scrollbar: region={:?} table={:?}",
        region.rect,
        table_border
    );

    let pos = cell(table_id, 4, 0);
    let before = query::caret_rect(&base, &MockText, &pos).expect("caret rect before scroll");

    let mut ui = UiState::default();
    ui.block_mut(table_id).scroll_x = 40;
    let scrolled = lay_with(&doc, 260.0, true, &ui);
    let after = query::caret_rect(&scrolled, &MockText, &pos).expect("caret rect after scroll");
    assert!(
        (after.x - (before.x - 40.0)).abs() < 0.6,
        "lines shift with scroll_x: before={before:?} after={after:?}"
    );
    assert!((after.y - before.y).abs() < 0.01);

    // 滚动后点击平移后的坐标仍命中同一单元格（命中几何与绘制一致）。
    let hit = query::caret::hit_editable_pos(
        &scrolled,
        &doc,
        &MockText,
        Point::new(after.x + 4.0, after.y + after.height * 0.5),
    )
    .expect("hit scrolled cell");
    assert_eq!(hit.path, PlacePath::Cell(4), "hit={hit:?}");
}
