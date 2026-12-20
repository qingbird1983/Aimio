//! Phase-12 W0 垂直切片测试：方框流/块高变化下移、字符↔模型命中/光标、表格列与路径、
//! 显示参数进入排版键、200KB 性能采样（证据记 W0 审计）。

use std::time::Instant;

use aimio_richtext::{DocPos, DocSelection, PlacePath, RichText, import};
use cpui::{Color, FontSystem, Rect, Sizing, Ui};
use cpui_test::{Harness, Setup};

use super::query;
use super::types::{DisplayOptions, LaidDoc, MarkVisibility};
use super::{DisplayKey, layout_doc, paint_doc};

fn fonts() -> FontSystem {
    FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts")
}

fn style() -> crate::preview::document_theme::ReadingStyle {
    crate::preview::document_theme::ReadingStyle::new(false, 16, 1.625)
}

fn options() -> DisplayOptions {
    DisplayOptions::default()
}

fn pos(block: u64, path: PlacePath, offset: usize) -> DocPos {
    DocPos {
        block,
        path,
        offset,
    }
}

#[test]
fn block_height_change_moves_downstream_blocks_and_keeps_others() {
    let mut doc = import("# Title\n\nAlpha line\n\nTail paragraph\n").unwrap();
    assert_eq!(doc.blocks.len(), 3);
    let fonts = fonts();
    let style = style();
    let before = layout_doc(&doc, &style, &fonts, 400.0, options());
    assert_eq!(before.blocks.len(), 3);
    assert_eq!(before.tops[0], 0.0);
    assert!(
        before.tops[1] > before.blocks[0].height,
        "heading bottom spacing"
    );
    let paragraph_h = before.blocks[1].height;
    let tail_top = before.tops[2];
    let tail_height = before.blocks[2].height;
    let tail_text = before.blocks[2].text.clone();
    assert_eq!(
        before.key,
        DisplayKey::new(400.0, &style, options()),
        "display key records layout conditions"
    );

    doc.blocks[1].text = RichText::plain("Alpha line one\nAlpha line two\nAlpha line three");
    let after = layout_doc(&doc, &style, &fonts, 400.0, options());
    let delta = after.blocks[1].height - paragraph_h;
    assert!(delta > 0.0, "edited paragraph grows");
    assert!(
        (after.tops[2] - tail_top - delta).abs() < 0.01,
        "downstream block moves by exactly the height delta"
    );
    assert_eq!(
        after.blocks[2].height, tail_height,
        "downstream block not relaid"
    );
    assert_eq!(after.blocks[2].text, tail_text);
}

#[test]
fn hit_test_and_caret_map_between_model_and_geometry() {
    let doc = import("Hello **world**").unwrap();
    let fonts = fonts();
    let style = style();
    let laid = layout_doc(&doc, &style, &fonts, 400.0, options());
    let block = &laid.blocks[0];
    assert_eq!(block.text, "Hello world");
    assert_eq!(block.lines.len(), 1);
    let id = doc.blocks[0].id;
    let start = query::caret_rect(&laid, &fonts, &pos(id, PlacePath::Text, 0)).unwrap();
    let mid = query::caret_rect(&laid, &fonts, &pos(id, PlacePath::Text, 6)).unwrap();
    assert!(mid.x > start.x, "caret x advances with text offset");
    let hit = query::hit_test(&laid, &fonts, (mid.x + 1.0, mid.y + mid.h * 0.5))
        .expect("hit inside paragraph");
    assert_eq!(hit.block, 0);
    let model = hit.model.expect("model position");
    assert_eq!(model.block, id);
    assert_eq!(model.path, PlacePath::Text);
    assert_eq!(model.offset, 6, "hit maps to the word start byte offset");
}

#[test]
fn table_cells_map_to_model_paths_and_wide_tables_scroll() {
    let doc = import("| A | B |\n| --- | --- |\n| x | yy |\n").unwrap();
    let fonts = fonts();
    let style = style();
    let laid = layout_doc(&doc, &style, &fonts, 240.0, options());
    let table = &laid.blocks[0];
    assert!(!table.spans.is_empty());
    assert!(table.scrolls.is_empty());
    let id = doc.blocks[0].id;
    let cell_pos = pos(id, PlacePath::Cell(3), 0);
    let rect = query::caret_rect(&laid, &fonts, &cell_pos).expect("cell caret");
    assert!(rect.x > 0.0, "second column starts right of zero");
    let hit = query::hit_test(&laid, &fonts, (rect.x + 1.0, rect.y + rect.h * 0.5))
        .expect("hit in table");
    let model = hit.model.expect("cell model position");
    assert_eq!(model.block, id);
    assert_eq!(model.path, PlacePath::Cell(3));

    let wide =
        import("| a | b | c | d | e | f |\n| - | - | - | - | - | - |\n| 1 | 2 | 3 | 4 | 5 | 6 |\n")
            .unwrap();
    let laid_wide = layout_doc(&wide, &style, &fonts, 300.0, options());
    let scroll = laid_wide.blocks[0]
        .scrolls
        .first()
        .expect("more than 5 columns scrolls");
    assert!(scroll.content_w > 300.0);
}

#[test]
fn selection_rects_cover_multiple_lines() {
    let mut doc = import("Alpha\n\nBeta").unwrap();
    doc.blocks[0].text = RichText::plain("Alpha line one\nAlpha line two");
    let fonts = fonts();
    let style = style();
    let laid = layout_doc(&doc, &style, &fonts, 300.0, options());
    assert!(laid.blocks[0].lines.len() >= 2);
    let id = doc.blocks[0].id;
    let sel = DocSelection::new(
        pos(id, PlacePath::Text, 0),
        pos(id, PlacePath::Text, "Alpha line one\nAlpha".len()),
    );
    let rects = query::selection_rects(&laid, &fonts, &sel);
    assert!(rects.len() >= 2, "selection spans two laid lines");
    assert!(rects[0].y < rects[1].y);
}

#[test]
fn display_options_change_layout_key() {
    let style = style();
    let hidden = DisplayKey::new(800.0, &style, DisplayOptions::default());
    let shown = DisplayKey::new(
        800.0,
        &style,
        DisplayOptions {
            mark_visibility: MarkVisibility::Shown,
            editing: false,
        },
    );
    let editing = DisplayKey::new(
        800.0,
        &style,
        DisplayOptions {
            mark_visibility: MarkVisibility::Hidden,
            editing: true,
        },
    );
    assert_ne!(hidden, shown);
    assert_ne!(hidden, editing);
}

struct PaintProbe {
    doc: LaidDoc,
}

impl cpui::App for PaintProbe {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let fonts = ui.font_system().clone();
        let doc = &self.doc;
        ui.canvas(Sizing::FILL, 120.0).paint(|p| {
            p.rect(Rect::new(0.0, 0.0, 320.0, 120.0), Color::hex(0xffffff));
            paint_doc(p, &fonts, doc, (10.0, 10.0), (0.0, 120.0));
        });
    }
}

#[test]
fn paint_smoke_renders_items_to_pixels() {
    let doc = import("# 标题\n\nHello **world**\n").unwrap();
    let fonts = fonts();
    let style = style();
    let laid = layout_doc(&doc, &style, &fonts, 300.0, options());
    let harness = Harness::with(
        Setup::new()
            .size(320, 120)
            .fonts(crate::preview::fonts::document_fonts()),
        PaintProbe { doc: laid },
    );
    let snapshot = harness.snapshot();
    let ink = snapshot
        .pixels
        .iter()
        .filter(|&&pixel| (pixel & 0x00ff_ffff) != 0x00ff_ffff)
        .count();
    assert!(ink > 100, "paint_doc draws text ink onto the canvas: {ink}");
}

#[test]
fn probe_200kb_layout_performance_sample() {
    let mut markdown = String::new();
    let mut paragraphs = 0usize;
    while markdown.len() < 200 * 1024 {
        markdown.push_str(&format!(
            "第 {paragraphs} 段：统一 Markdown 排版基座把解析、渲染、排版收归一份实现，**加粗** 与 `code` 及 [链接](https://example.com/{paragraphs}) 在同一个方框流里排布，块高变化时下方整体移动。"
        ));
        markdown.push_str("\n\n");
        paragraphs += 1;
    }
    let fonts = fonts();
    let style = style();
    let started = Instant::now();
    let doc = import(&markdown).unwrap();
    let imported = started.elapsed();
    let layout_started = Instant::now();
    let laid = layout_doc(&doc, &style, &fonts, 820.0, options());
    let laid_time = layout_started.elapsed();
    assert_eq!(laid.blocks.len(), paragraphs);
    assert!(laid.total_height > 0.0);
    eprintln!(
        "md_base probe 200KB: bytes={} import={:?} layout={:?}",
        markdown.len(),
        imported,
        laid_time
    );
}
