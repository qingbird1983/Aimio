//! Phase-10 W5 验收补充测试：表格网格几何/列对齐/列命中、独占图片位图实际绘制与
//! 内联图片胶囊、大文档降级估算与滚入重排、无障碍 role/label 复核。

use aimio_i18n::tr;
use aimio_richtext::InlineObject;
use cpui_test::Role;

use super::image::ImageLayoutKind;
use super::tests::{editor_rect, open_document, unlock};

const BLUE_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAHgAAAA8CAYAAACtrX6oAAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAACzSURBVHhe7dGhEYAwAATBVEStNEGdwcfFhWPFmlc/c+O656RrrAMtAscJHCdwnMBxAscJHCdwnMBxAscJHLcdeD7jaOvfvxM4TuA4geMEjhM4TuA4geMEjhM4TuA4geMEjhM4TuA4geMEjhM4TuA4geMEjhM4TuA4geMEjhM4TuA4geMEjhM4TuA4geMEjhM4TuA4geO2A/MtAscJHCdwnMBxAscJHCdwnMBxAscJHCdw3Aviol9VGWfv7QAAAABJRU5ErkJggg==";

#[test]
fn table_grid_geometry_alignment_and_column_hit() {
    let markdown = "| 左 | 中 | 右 |\n| :-- | :-: | --: |\n| a | bb | c |\n| longer | x | y |\n";
    let (mut harness, root) = open_document("w5-table", markdown);
    unlock(&mut harness);
    let state = &harness.app.rich_editor;
    let cells: Vec<usize> = state
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| block.table.is_some())
        .map(|(index, _)| index)
        .collect();
    assert_eq!(cells.len(), 9, "3 columns x (header + 2 rows)");
    let row_y = |row: usize| {
        let index = *cells
            .iter()
            .find(|&&index| state.blocks[index].table.as_ref().unwrap().row == row)
            .unwrap();
        state.ys[index]
    };
    assert!(row_y(1) > row_y(0) && row_y(2) > row_y(1));
    // 同一行三列共享行顶（修复扁平展示项纵向堆叠错位）。
    for row in 0..3 {
        let tops: Vec<f32> = cells
            .iter()
            .filter(|&&index| state.blocks[index].table.as_ref().unwrap().row == row)
            .map(|&index| state.ys[index])
            .collect();
        assert_eq!(tops.len(), 3);
        assert!(tops.iter().all(|&top| (top - tops[0]).abs() < 0.01));
    }
    let cell = |row: usize, col: usize| {
        let &index = cells
            .iter()
            .find(|&&index| {
                let meta = state.blocks[index].table.as_ref().unwrap();
                meta.row == row && meta.col == col
            })
            .unwrap();
        (
            index,
            &state.cache.get(&state.blocks[index].key).unwrap().layout,
        )
    };
    let (_, left) = cell(1, 0);
    let (_, center) = cell(1, 1);
    let (_, right) = cell(1, 2);
    assert!(
        left.card_w > 100.0 && left.card_w > center.card_w && center.card_w > right.card_w,
        "column widths follow content weight (preview table::layout_widths)"
    );
    assert!(center.card_x > left.card_x && right.card_x > center.card_x);
    assert_eq!(left.lines[0].x, 0.0, "left column stays flush");
    assert!(center.lines[0].x > 0.0, "center column is shifted");
    assert!(
        right.lines[0].x > center.lines[0].x,
        "right column is shifted further than a short center cell"
    );

    // 点击第二行第三列（右对齐短文本）后输入，应落到该单元格而不是别列。
    let rect = editor_rect(&harness);
    let (index, layout) = cell(2, 2);
    let x = state.col_x + layout.card_x + layout.card_w - 12.0;
    let y = state.ys[index] + 12.0;
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.type_text("Z");
    harness.settle();
    let state = &harness.app.rich_editor;
    let meta = |block: &super::display::DisplayBlock| block.table.clone().unwrap();
    let edited = state
        .blocks
        .iter()
        .find(|block| meta(block).row == 2 && meta(block).col == 2)
        .unwrap();
    assert_eq!(edited.text, "yZ");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn image_block_draws_bitmap_and_inline_stays_chip() {
    let markdown = format!(
        "![位图图片](data:image/png;base64,{BLUE_PNG})\n\n带 ![alt](pic.png) 文字的段落。\n"
    );
    let (mut harness, root) = open_document("w5-image", &markdown);
    unlock(&mut harness);
    harness.settle();
    let state = &harness.app.rich_editor;
    let first = &state.blocks[0];
    assert_eq!(
        first.kind,
        super::display::DisplayKind::Source(super::display::SourceKind::Image),
        "exclusive image is an editable source block"
    );
    assert!(
        first.image.is_some() && first.text.starts_with("![位图图片]("),
        "source box text + parsed preview metadata"
    );
    let layout = &state.cache.get(&first.key).unwrap().layout;
    assert!(layout.card && layout.card_h > 0.0);
    assert!(
        layout
            .image
            .as_ref()
            .is_some_and(|img| img.y >= layout.card_h),
        "image preview sits below the source card"
    );
    let img = layout.image.as_ref().expect("image layout");
    assert_eq!(img.kind, ImageLayoutKind::Bitmap);
    assert!((img.w - 120.0).abs() < 0.5 && (img.h - 60.0).abs() < 0.5);
    assert!(
        state
            .images
            .get(&first.key)
            .is_some_and(|visual| super::media::visual_bitmap(visual).is_some())
    );
    assert!(
        !state.image_paints.is_empty(),
        "bitmap overlay plan recorded for App::paint"
    );
    let second = &state.blocks[1];
    assert!(second.image.is_none(), "inline image keeps chip rendering");
    assert!(
        second
            .runs
            .iter()
            .any(|run| { matches!(run.marks.inline, Some(InlineObject::Image { .. })) })
    );

    // 实际帧缓冲像素：位图叠加层画出蓝底（左上）与橙块（中左）。
    let rect = editor_rect(&harness);
    let x0 = rect.x + state.col_x + img.x;
    let y0 = rect.y + state.ys[0] + img.y - state.view_offset;
    let frame = harness.snapshot();
    let pixel = |x: f32, y: f32| {
        let x = x.round() as usize;
        let y = y.round() as usize;
        let value = frame.pixels[y * frame.width as usize + x];
        (
            ((value >> 16) & 0xff) as u8,
            ((value >> 8) & 0xff) as u8,
            (value & 0xff) as u8,
        )
    };
    let close = |actual: (u8, u8, u8), expected: (u8, u8, u8)| {
        (0..3).all(|i| {
            let a = [actual.0, actual.1, actual.2][i] as i16;
            let e = [expected.0, expected.1, expected.2][i] as i16;
            (a - e).abs() <= 24
        })
    };
    assert!(
        close(pixel(x0 + 100.0, y0 + 10.0), (46, 144, 255)),
        "bitmap blue area drawn by overlay: {:?}",
        pixel(x0 + 100.0, y0 + 10.0)
    );
    assert!(
        close(pixel(x0 + 30.0, y0 + 30.0), (255, 165, 0)),
        "bitmap orange block drawn by overlay: {:?}",
        pixel(x0 + 30.0, y0 + 30.0)
    );

    // 源码框可编辑：点击源码行进入并输入字符，写回模型源字符串与投影。
    let source_y = state.ys[0] + layout.top_pad + 10.0;
    harness.click_at((
        rect.x + state.col_x + layout.text_x + 4.0,
        rect.y + source_y - state.view_offset,
    ));
    harness.settle();
    harness.type_text(" ");
    harness.settle();
    let state = &harness.app.rich_editor;
    assert!(
        state.blocks[0].text.starts_with(" !["),
        "typed char lands in image source: {:?}",
        state.blocks[0].text
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn large_document_estimates_offscreen_blocks_and_relayouts_on_visible() {
    let unit = "The quick brown fox jumps over the lazy dog while the editor measures block heights for large document fallback. ";
    let markdown = format!("{}\n\n", unit.repeat(8)).repeat(650);
    assert!(markdown.len() > super::layout_estimate::HEAVY_DOC_BYTES);
    let (mut harness, root) = open_document("w5-heavy", &markdown);
    unlock(&mut harness);
    harness.settle();
    let state = &harness.app.rich_editor;
    assert!(state.blocks.len() > 600);
    // 顶部可见块真实排版；远离视口的块为估算占位（无 spans/lines）。
    let first = state.cache.get(&state.blocks[0].key).unwrap();
    assert!(!first.estimated, "first visible block is laid out for real");
    let last = state.blocks.last().unwrap();
    let cached = state.cache.get(&last.key).unwrap();
    assert!(cached.estimated, "far offscreen block stays estimated");
    assert!(cached.layout.spans.is_empty() && cached.layout.lines.is_empty());
    let estimated_before = state
        .blocks
        .iter()
        .filter(|block| {
            state
                .cache
                .get(&block.key)
                .is_some_and(|cached| cached.estimated)
        })
        .count();
    assert!(estimated_before > 500);

    // 滚动后中段块进入视口 → 下一帧真实排版（窗口中部落在滚动容器内）。
    // 1MB 降级文档 debug 下每帧较慢，不跑 settle（平滑滚动可能跑很多帧），手动推几帧。
    harness.scroll_at((700.0, 420.0), 0.0, 800.0);
    for _ in 0..4 {
        harness.advance(std::time::Duration::from_millis(16));
    }
    if harness.app.rich_editor.view_offset <= 100.0 {
        harness.scroll_at((700.0, 420.0), 0.0, 800.0);
        for _ in 0..4 {
            harness.advance(std::time::Duration::from_millis(16));
        }
    }
    harness.frame();
    harness.frame();
    let state = &harness.app.rich_editor;
    assert!(state.view_offset > 100.0, "scrolled down");
    let index = state
        .ys
        .partition_point(|&top| top <= state.view_offset + 80.0)
        .saturating_sub(1)
        .min(state.blocks.len() - 1);
    let cached = state.cache.get(&state.blocks[index].key).unwrap();
    assert!(
        !cached.estimated,
        "block scrolled into view is laid out for real"
    );
    assert!(!cached.layout.lines.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn editing_page_accessibility_role_and_label() {
    let (mut harness, root) = open_document("w5-a11y", "# 标题\n\n正文\n");
    unlock(&mut harness);
    let label = tr("richtext-editor-label");
    let canvas = harness.get(Role::MultilineTextInput, label);
    assert!(canvas.name() == Some(label));
    let _ = std::fs::remove_dir_all(&root);
}
