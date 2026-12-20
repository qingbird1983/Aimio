//! Phase-11 W3 表格 Harness 行为测试（续）：宽表横向滚动/裁剪/滚动条、方向键同列与
//! 跨格选区/越界、单元格 `Shift+Enter` `<br>` 探针（往返/编辑页布局/预览边界）。

use aimio_richtext::{DocPos, InlineObject, PlacePath};
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::geometry;
use super::table_scroll;
use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::App;

fn shift_key(harness: &mut Harness<App>, key: Key) {
    harness.shortcut(Shortcut::new(key).shift());
    harness.settle();
}

fn click_block(harness: &mut Harness<App>, needle: &str) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
}

fn pixel(harness: &Harness<App>, x: f32, y: f32) -> u32 {
    let snapshot = harness.snapshot();
    let width = snapshot.width as usize;
    let height = snapshot.height as usize;
    let px = (x.max(0.0) as usize).min(width - 1);
    let py = (y.max(0.0) as usize).min(height - 1);
    snapshot.pixels[py * width + px] & 0x00ff_ffff
}

fn cell_block(harness: &Harness<App>, row: usize, col: usize) -> (u64, PlacePath) {
    let block = harness
        .app
        .rich_editor
        .blocks
        .iter()
        .find(|block| {
            block
                .table
                .as_ref()
                .is_some_and(|meta| meta.row == row && meta.col == col)
        })
        .expect("table cell");
    (block.id, block.path.clone())
}

fn wide_table_markdown() -> &'static str {
    "| h1 | h2 | h3 | h4 | h5 | h6 | h7 | h8 |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n| c1 | c2 | c3 | c4 | c5 | c6 | c7 | c8 |\n\nTail\n"
}

fn table_id(harness: &Harness<App>) -> u64 {
    harness
        .app
        .rich_editor
        .blocks
        .iter()
        .find_map(|block| block.table.as_ref().map(|_| block.own_id))
        .expect("table")
}

#[test]
fn wide_table_scroll_offset_clamp_wheel_drag_hit_and_clip() {
    let (mut harness, root) = open_document("w3-wide", wide_table_markdown());
    unlock(&mut harness);
    let id = table_id(&harness);
    let (total, viewport_w, table_x) = {
        let state = &harness.app.rich_editor;
        let table = state.tables.get(&id).expect("table box");
        assert!(table.scrollable && table.total > table.viewport_w + 1.0);
        (table.total, table.viewport_w, state.col_x + table.x)
    };
    let max_off = total - viewport_w;
    assert!(max_off > 10.0);

    // offset clamp（含回写）：超界/负值在下一帧布局钳回。
    harness.app.rich_editor.table_hscroll.insert(id, 999_999.0);
    harness.settle();
    let offset_x = harness.app.rich_editor.tables.get(&id).unwrap().offset_x;
    assert!((offset_x - max_off).abs() < 0.5);
    assert!(
        harness
            .app
            .rich_editor
            .table_hscroll
            .get(&id)
            .is_some_and(|&v| (v - max_off).abs() < 0.5)
    );
    harness.app.rich_editor.table_hscroll.insert(id, -40.0);
    harness.settle();
    let (offset_x, table_y, row_h0, rect) = {
        let state = &harness.app.rich_editor;
        let table = state.tables.get(&id).unwrap();
        (
            table.offset_x,
            table.y,
            table.row_heights[0],
            editor_rect(&harness),
        )
    };
    assert!(offset_x.abs() < 0.01);

    // 指针在表内：横向 delta 消费为表格偏移，页面纵向偏移不动。
    let point = (rect.x + table_x + 30.0, rect.y + table_y + row_h0 * 0.5);
    harness.scroll_at(point, 80.0, 0.0);
    harness.settle();
    let offset_x = harness.app.rich_editor.tables.get(&id).unwrap().offset_x;
    assert!((offset_x - 80.0).abs() < 1.5, "wheel_x offset={offset_x}");
    assert!(harness.app.rich_editor.view_offset.abs() < 0.01);

    // Shift+纵向滚轮同样横向消费且抵消页面滚轮。
    harness.ctx.input.shift = true;
    harness.scroll_at(point, 0.0, 30.0);
    harness.ctx.input.shift = false;
    harness.settle();
    let offset_x = harness.app.rich_editor.tables.get(&id).unwrap().offset_x;
    assert!(offset_x > 100.0, "shift+wheel offset={offset_x}");
    assert!(
        harness.app.rich_editor.view_offset.abs() < 0.01,
        "page scroll offset preserved"
    );

    // 滚动条拖动：滑块拖到轨道右端 → 偏移到最大。
    let rect = editor_rect(&harness);
    let (track, thumb) = {
        let state = &harness.app.rich_editor;
        let table = state.tables.get(&id).unwrap();
        let total_h = super::paint_table::table_total_height(table);
        table_scroll::bar(state.col_x, table, total_h).expect("bar")
    };
    let from = (
        rect.x + thumb.x + thumb.w * 0.5,
        rect.y + thumb.y + thumb.h * 0.5,
    );
    let to = (
        rect.x + track.x + track.w - 0.5,
        rect.y + track.y + track.h * 0.5,
    );
    harness.drag_at(from, to);
    harness.settle();
    let offset = harness.app.rich_editor.tables.get(&id).unwrap().offset_x;
    assert!(
        (offset - max_off).abs() < 1.0,
        "drag reaches max offset: {offset} vs {max_off}"
    );

    // 命中/光标几何应用偏移：点在可见单元格内落到对应路径；光标 x 与绘制同口径。
    let (row_tops, row_heights) = {
        let table = harness.app.rich_editor.tables.get(&id).unwrap();
        (table.row_tops.clone(), table.row_heights.clone())
    };
    let state = &harness.app.rich_editor;
    let mut target = None;
    for block in &state.blocks {
        let Some(meta) = &block.table else {
            continue;
        };
        if meta.row != 1 {
            continue;
        }
        let cached = state.cache.get(&block.key).expect("layout");
        let left = state.col_x + cached.layout.card_x - offset;
        let right = left + cached.layout.card_w;
        let view_l = table_x;
        let view_r = table_x + viewport_w;
        if left >= view_l + 20.0 && right <= view_r - 20.0 {
            target = Some((
                block.path.clone(),
                left + cached.layout.text_x - cached.layout.card_x + 12.0,
                block.text.clone(),
            ));
            break;
        }
    }
    let (path, click_x, text) = target.expect("visible data cell");
    let click_y = row_tops[1] + row_heights[1] * 0.5;
    let point = (rect.x + click_x, rect.y + click_y);
    harness.click_at(point);
    harness.settle();
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret
        .clone();
    assert_eq!(caret.path, path);
    assert!(caret.offset < text.len());
    let state = &harness.app.rich_editor;
    let index = geometry::find_display_block(state, &caret).expect("display block");
    let block = &state.blocks[index];
    let cached = state.cache.get(&block.key).unwrap();
    let fonts = cpui::FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts");
    let measure = |font: cpui::Font, text: &str| fonts.measure(font, text);
    let pos0 = DocPos {
        block: block.id,
        path: block.path.clone(),
        offset: 0,
    };
    let (gx, _, _) = geometry::caret_geom_state(state, &pos0, &measure).unwrap();
    let expected = state.col_x + cached.layout.text_x + cached.layout.lines[0].x - offset;
    assert!(
        (gx - expected).abs() < 0.6,
        "caret geom uses table offset: gx={gx} expected={expected}"
    );

    // 视口外不绘制表格内容（右侧背景像素 === 左侧页边背景像素）。
    let bg_left = pixel(&harness, rect.x + 3.0, rect.y + click_y);
    let bg_right = pixel(
        &harness,
        rect.x + table_x + viewport_w + 6.0,
        rect.y + click_y,
    );
    assert_eq!(bg_left, bg_right, "table content clipped to viewport");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn table_arrow_keys_same_column_cross_cell_and_boundaries() {
    let markdown = "Before\n\n| H1 | H2 |\n| --- | --- |\n| a1 | a2 |\n\nAfter\n";
    let (mut harness, root) = open_document("w3-arrows", markdown);
    unlock(&mut harness);
    let h1 = cell_block(&harness, 0, 0);
    let a1 = cell_block(&harness, 1, 0);
    let before_id = harness.app.rich_editor.blocks[0].id;
    let after_id = harness
        .app
        .rich_editor
        .blocks
        .iter()
        .find(|block| block.text == "After")
        .unwrap()
        .id;
    click_block(&mut harness, "H1");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Right);
    harness.settle();
    {
        let caret = &harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .selection
            .caret;
        assert_eq!(caret.path, h1.1);
        assert_eq!(caret.offset, 1);
    }
    // ↓ 同列下一行（不跳列）；↑ 同列上一行。
    harness.key(Key::Down);
    harness.settle();
    {
        let caret = &harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .selection
            .caret;
        assert_eq!(caret.path, a1.1, "same column down");
        assert_eq!(caret.offset, 1);
    }
    harness.key(Key::Up);
    harness.settle();
    {
        let caret = &harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .selection
            .caret;
        assert_eq!(caret.path, h1.1);
    }
    // 表头上方越界 → 前一个可编辑叶末尾；末行下方越界 → 后一个可编辑叶开头。
    harness.key(Key::Up);
    harness.settle();
    {
        let caret = &harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .selection
            .caret;
        assert_eq!(caret.block, before_id);
        assert_eq!(caret.path, PlacePath::Text);
        assert_eq!(caret.offset, "Before".len());
    }
    click_block(&mut harness, "H1");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Right);
    harness.settle();
    harness.key(Key::Down);
    harness.settle();
    harness.key(Key::Down);
    harness.settle();
    {
        let caret = &harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .selection
            .caret;
        assert_eq!(caret.block, after_id);
        assert_eq!(caret.path, PlacePath::Text);
        assert_eq!(caret.offset, 0);
    }

    // Shift+↓ 保留 anchor、caret 到同列下一行格；再按到表后块形成跨格选区。
    click_block(&mut harness, "H1");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Right);
    harness.settle();
    shift_key(&mut harness, Key::Down);
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        assert_eq!(editor.selection.anchor.path, h1.1);
        assert_eq!(editor.selection.anchor.offset, 1);
        assert_eq!(editor.selection.caret.path, a1.1);
        assert_eq!(editor.selection.caret.offset, 1);
        assert!(!editor.selection.is_empty());
    }
    shift_key(&mut harness, Key::Down);
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        assert_eq!(editor.selection.anchor.path, h1.1);
        assert_eq!(editor.selection.caret.block, after_id);
        assert_eq!(editor.selection.caret.offset, 0);
        assert!(!editor.selection.is_empty());
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn table_arrow_right_scrolls_far_cell_visible() {
    let (mut harness, root) = open_document("w3-wide-nav", wide_table_markdown());
    unlock(&mut harness);
    let id = table_id(&harness);
    click_block(&mut harness, "h1");
    harness.key(Key::Home);
    harness.settle();
    for _ in 0..7 {
        harness.key(Key::End);
        harness.settle();
        harness.key(Key::Right);
        harness.settle();
    }
    let last = cell_block(&harness, 0, 7);
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret
        .clone();
    assert_eq!(caret.path, last.1);
    let state = &harness.app.rich_editor;
    let table = state.tables.get(&id).unwrap();
    assert!(table.offset_x > 1.0, "scrolled right to show far column");
    let index = geometry::find_display_block(state, &caret).expect("display block");
    let cached = state.cache.get(&state.blocks[index].key).unwrap();
    let left = state.col_x + cached.layout.card_x - table.offset_x;
    let right = left + cached.layout.card_w;
    let view_l = state.col_x + table.x;
    let view_r = view_l + table.viewport_w;
    assert!(
        left >= view_l - 0.5 && right <= view_r + 0.5,
        "far cell fully visible: [{left},{right}] in [{view_l},{view_r}]"
    );
    // 回到左侧列：偏移回退保证目标可见。
    for _ in 0..7 {
        harness.key(Key::Home);
        harness.settle();
        harness.key(Key::Left);
        harness.settle();
    }
    let offset = harness.app.rich_editor.tables.get(&id).unwrap().offset_x;
    assert!(offset < 0.5, "moving left scrolls back: offset={offset}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn table_cell_shift_enter_br_roundtrip_layout_and_preview() {
    let (mut harness, root) = open_document("w3-br", "| A | B |\n| --- | --- |\n| x | y |\n");
    unlock(&mut harness);
    click_block(&mut harness, "x");
    harness.key(Key::End);
    harness.settle();
    shift_key(&mut harness, Key::Enter);
    harness.type_text("z");
    harness.settle();
    assert!(
        harness.app.editor.contains("x<br>z"),
        "editor={:?}",
        harness.app.editor
    );
    let state = &harness.app.rich_editor;
    let block = state
        .blocks
        .iter()
        .find(|block| block.text.starts_with('x'))
        .expect("cell block");
    assert!(
        block
            .runs
            .iter()
            .any(|run| { matches!(run.marks.inline, Some(InlineObject::Break { hard: true })) })
    );
    let cached = state.cache.get(&block.key).unwrap();
    assert_eq!(cached.layout.lines.len(), 2, "break wraps into two lines");
    let spec = harness.app.reading_style(false).typo.table;
    let table = state.tables.values().next().expect("table box");
    let one_line = cached.layout.line_h + spec.pad_y * 2.0;
    assert!(
        table.row_heights[1] > one_line + 1.0,
        "row height grows for 2 lines: {} vs {one_line}",
        table.row_heights[1]
    );

    // 往返：导出 `<br>` → 重导入仍为 Break 且再导出逐字节一致。
    let source = harness.app.editor.clone();
    let round = aimio_richtext::RichEditor::from_source(&source).expect("reimport");
    assert_eq!(round.export(), source);

    let _ = std::fs::remove_dir_all(&root);

    // 预览探针（从含 `<br>` 的 Markdown 直接打开阅读页）：不出现字面 `<br>`；G9 定稿
    // 统一为硬换行（与编辑页/导出一致），单元格内 `<br>` 拆成两行。
    let (harness, root2) = open_document(
        "w3-br-preview",
        "| A | B |\n| --- | --- |\n| x<br>z | y |\n",
    );
    let labels: Vec<String> = harness
        .all(Role::Label)
        .iter()
        .filter_map(|element| element.name().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|text| text.contains("x\nz")),
        "preview shows cell break as hard newline: labels={labels:?}"
    );
    assert!(
        !labels.iter().any(|text| text.contains("<br>")),
        "labels={labels:?}"
    );
    let _ = std::fs::remove_dir_all(&root2);
}
