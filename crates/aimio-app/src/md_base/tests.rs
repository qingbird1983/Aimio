//! Phase-12 W0 垂直切片测试：方框流/块高变化下移、字符↔模型命中/光标、表格列与路径、
//! 显示参数进入排版键、200KB 性能采样（证据记 W0 审计）。

use std::time::Instant;

use aimio_markdown::query;
use aimio_markdown::scene::Point;
use aimio_richtext::{DocPos, DocSelection, PlacePath, RichText, import};
use cpui::{Color, FontSystem, Rect, Sizing, Ui};
use cpui_test::{Harness, Setup};

use super::types::{DisplayOptions, LaidDoc, MarkVisibility};
use super::{CpuiText, UiState, layout_doc, paint_ops};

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
        super::display_key(400.0, &style, options()),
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
    let engine = CpuiText(&fonts);
    let start = query::caret_rect(&laid, &engine, &pos(id, PlacePath::Text, 0)).unwrap();
    let mid = query::caret_rect(&laid, &engine, &pos(id, PlacePath::Text, 6)).unwrap();
    assert!(mid.x > start.x, "caret x advances with text offset");
    let hit = query::hit_test(
        &laid,
        &engine,
        Point::new(mid.x + 1.0, mid.y + mid.height * 0.5),
    )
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
    let engine = CpuiText(&fonts);
    let cell_pos = pos(id, PlacePath::Cell(3), 0);
    let rect = query::caret_rect(&laid, &engine, &cell_pos).expect("cell caret");
    assert!(rect.x > 0.0, "second column starts right of zero");
    let hit = query::hit_test(
        &laid,
        &engine,
        Point::new(rect.x + 1.0, rect.y + rect.height * 0.5),
    )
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
    let rects = query::selection_rects(&laid, &CpuiText(&fonts), &sel);
    assert!(rects.len() >= 2, "selection spans two laid lines");
    assert!(rects[0].y < rects[1].y);
}

#[test]
fn display_options_change_layout_key() {
    let style = style();
    let hidden = super::display_key(800.0, &style, DisplayOptions::default());
    let shown = super::display_key(
        800.0,
        &style,
        DisplayOptions {
            mark_visibility: MarkVisibility::Shown,
            editing: false,
            ..DisplayOptions::default()
        },
    );
    let editing = super::display_key(
        800.0,
        &style,
        DisplayOptions {
            mark_visibility: MarkVisibility::Hidden,
            editing: true,
            ..DisplayOptions::default()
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
        let scene = super::scene(doc, (0.0, 120.0), &UiState::default());
        ui.canvas(Sizing::FILL, 120.0).paint(|p| {
            p.rect(Rect::new(0.0, 0.0, 320.0, 120.0), Color::hex(0xffffff));
            paint_ops(p, &fonts, &scene);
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
fn link_and_task_hits_come_from_laid_items() {
    let doc = import("[docs](https://example.com)\n\n- [x] done\n").unwrap();
    let fonts = fonts();
    let style = style();
    let laid = layout_doc(&doc, &style, &fonts, 400.0, options());
    let mut link_point = None;
    for (index, block) in laid.blocks.iter().enumerate() {
        for item in &block.items {
            if let super::types::Item::Link { rect, .. } = item {
                link_point = Some((
                    rect.x + rect.width * 0.5,
                    laid.tops[index] + rect.y + rect.height * 0.5,
                ));
            }
        }
    }
    let (px, py) = link_point.expect("link item");
    let point = Point::new(px, py);
    assert_eq!(query::link_at(&laid, point), Some("https://example.com"));

    let mut task_point = None;
    for (index, block) in laid.blocks.iter().enumerate() {
        for item in &block.items {
            if let super::types::Item::Task { rect, .. } = item {
                task_point = Some((
                    rect.x + rect.width * 0.5,
                    laid.tops[index] + rect.y + rect.height * 0.5,
                ));
            }
        }
    }
    let (tx, ty) = task_point.expect("task item");
    let point = Point::new(tx, ty);
    assert_eq!(query::task_at(&laid, point), Some((doc.blocks[1].id, true)));
}

#[test]
fn layout_cache_reuses_unchanged_blocks_and_only_relays_out_changed_block() {
    let mut doc = import("# Title\n\nAlpha line\n\nGamma paragraph\n\nTail\n").unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let first = cache.layout(&doc, &style, &fonts, 400.0, options());
    assert_eq!(cache.last_misses, first.blocks.len());
    assert_eq!(cache.last_hits, 0);

    let second = cache.layout(&doc, &style, &fonts, 400.0, options());
    assert_eq!(cache.last_hits, second.blocks.len());
    assert_eq!(cache.last_misses, 0);
    assert_eq!(second.tops, first.tops);

    // 只改第 2 块（索引 1）：其余顶层块命中缓存、只重排自身，下方块仅平移。
    doc.blocks[1].text = RichText::plain("Alpha line one\nAlpha line two\nAlpha line three");
    let third = cache.layout(&doc, &style, &fonts, 400.0, options());
    assert_eq!(cache.last_misses, 1, "only edited top-level block relaid");
    assert_eq!(cache.last_hits, third.blocks.len() - 1);
    let delta = third.blocks[1].height - first.blocks[1].height;
    assert!(delta > 0.0);
    for index in 2..third.blocks.len() {
        assert_eq!(third.blocks[index].height, first.blocks[index].height);
        assert!((third.tops[index] - first.tops[index] - delta).abs() < 0.01);
    }

    // 条件变化（宽度）整篇失效并重排。
    let narrow = cache.layout(&doc, &style, &fonts, 260.0, options());
    assert_eq!(cache.last_hits, 0);
    assert_eq!(cache.last_misses, narrow.blocks.len());
}

#[test]
fn windowed_layout_defers_offscreen_blocks_until_they_enter_viewport() {
    let mut markdown = String::new();
    for index in 0..120 {
        markdown.push_str(&format!(
            "段落 {index}：窗口化排版只实际排出视口附近的块。\n\n"
        ));
    }
    let doc = import(&markdown).unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let top = cache.layout_windowed(&doc, &style, &fonts, 400.0, options(), (0.0, 400.0));
    assert_eq!(top.blocks.len(), 120);
    assert!(cache.last_estimated > 50, "offscreen blocks use estimates");
    assert!(cache.last_misses > 0, "visible blocks are laid out");
    assert!(
        top.blocks
            .iter()
            .skip(cache.last_misses + 20)
            .all(|b| b.items.is_empty()),
        "estimated placeholders carry no draw items"
    );
    let first_misses = cache.last_misses;

    let scrolled = cache.layout_windowed(&doc, &style, &fonts, 400.0, options(), (4000.0, 4400.0));
    assert_eq!(scrolled.blocks.len(), 120);
    assert!(cache.last_misses > 0, "newly visible blocks are laid out");
    assert!(
        cache.last_hits >= first_misses,
        "previously laid blocks stay cached"
    );
    assert!(scrolled.total_height > 0.0);
    assert!(
        scrolled
            .tops
            .windows(2)
            .all(|window| window[1] >= window[0])
    );
}

#[test]
fn probe_cache_performance_200kb_and_1mb() {
    fn build_markdown(min_bytes: usize) -> String {
        let mut markdown = String::new();
        let mut paragraphs = 0usize;
        while markdown.len() < min_bytes {
            markdown.push_str(&format!(
                "第 {paragraphs} 段：统一 Markdown 排版基座把解析、渲染、排版收归一份实现，**加粗** 与 `code` 及 [链接](https://example.com/{paragraphs}) 在同一个方框流里排布，块高变化时下方整体移动。"
            ));
            markdown.push_str("\n\n");
            paragraphs += 1;
        }
        markdown
    }
    let fonts = fonts();
    let style = style();
    for (label, target) in [("200KB", 200 * 1024), ("1MB", 1024 * 1024)] {
        let markdown = build_markdown(target);
        let import_started = Instant::now();
        let doc = import(&markdown).unwrap();
        let import_time = import_started.elapsed();
        let mut cache = super::LayoutCache::default();
        let open_started = Instant::now();
        let laid = cache.layout(&doc, &style, &fonts, 820.0, options());
        let open_time = open_started.elapsed();
        let blocks = laid.blocks.len();
        let steady_started = Instant::now();
        for _ in 0..10 {
            let again = cache.layout(&doc, &style, &fonts, 820.0, options());
            assert_eq!(again.blocks.len(), blocks);
            assert_eq!(cache.last_misses, 0);
        }
        let steady = steady_started.elapsed() / 10;
        let scroll_started = Instant::now();
        for step in 0..10 {
            let offset = (step as f32 / 10.0) * laid.total_height.max(1.0);
            let window = cache.layout_windowed(
                &doc,
                &style,
                &fonts,
                820.0,
                options(),
                (offset, offset + 900.0),
            );
            assert_eq!(window.blocks.len(), blocks);
        }
        let scroll = scroll_started.elapsed() / 10;
        eprintln!(
            "md_base cache {label}: bytes={} blocks={blocks} import={import_time:?} open={open_time:?} steady={steady:?} scroll_window={scroll:?}",
            markdown.len()
        );
    }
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

#[test]
fn scroll_offset_shifts_and_clips_scrolled_items() {
    let wide = import(
        "| a | b | c | d | e | f |\n| - | - | - | - | - | - |\n| 1111 | 2222 | 3333 | 4444 | 5555 | 6666 |\n",
    )
    .unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let base = cache.layout(&wide, &style, &fonts, 300.0, options());
    let region = base.blocks[0]
        .scrolls
        .first()
        .expect("wide table scrolls")
        .clone();
    let mut ui = super::UiState::default();
    ui.block_mut(wide.blocks[0].id).scroll_x = 80;
    let moved = cache.layout_with_ui(&wide, &style, &fonts, 300.0, options(), &ui);
    let block = &moved.blocks[0];
    let (min_x, max_x) = (region.rect.x, region.rect.x + region.rect.width);
    let text_x = |laid: &LaidDoc, needle: &str| -> Option<f32> {
        laid.blocks[0].items.iter().find_map(|item| match item {
            super::types::Item::Text { x, text, .. } if text == needle => Some(*x),
            _ => None,
        })
    };
    assert!(
        text_x(&moved, "a").is_none(),
        "scrolled-out cell is clipped"
    );
    assert!(text_x(&moved, "3333").is_some(), "visible cell remains");
    for item in &block.items {
        if let super::types::Item::Text { x, text, .. } = item {
            assert!(
                *x >= min_x - 0.5,
                "text {text:?} x={x} left of region {min_x}"
            );
            assert!(*x <= max_x, "text {text:?} x={x} right of region {max_x}");
        }
    }
    let base_3333 = text_x(&base, "3333").unwrap();
    let moved_3333 = text_x(&moved, "3333").unwrap();
    assert!(
        (moved_3333 - base_3333 + 80.0).abs() < 0.01,
        "cell shifts by scroll offset: {moved_3333} vs {base_3333}"
    );
}

#[test]
fn remote_image_cache_injection_replaces_placeholder() {
    let doc = import("![图标](https://example.com/a.png)\n").unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let before = cache.layout(&doc, &style, &fonts, 400.0, options());
    assert!(
        before.blocks[0]
            .items
            .iter()
            .all(|item| !matches!(item, super::types::Item::Image { .. })),
        "remote image starts as placeholder"
    );
    assert!(
        cache
            .remote_wanted()
            .iter()
            .any(|(url, _)| url == "https://example.com/a.png"),
        "layout records remote image demand"
    );
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
    let content = crate::preview::md_image::decode::load_file_scaled_raw(&path, None)
        .unwrap()
        .into_content();
    assert!(cache.set_remote_image(
        "https://example.com/a.png".to_owned(),
        std::rc::Rc::new(content),
    ));
    let after = cache.layout(&doc, &style, &fonts, 400.0, options());
    assert!(
        after.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, super::types::Item::Image { .. })),
        "injected remote image renders as bitmap item"
    );
}

#[test]
fn consecutive_inline_images_flow_and_wrap() {
    let doc = import(
        "[![a](https://example.com/a.png)](https://example.com)\n[![b](https://example.com/b.png)](https://example.com)\n[![c](https://example.com/c.png)](https://example.com)\n[![d](https://example.com/d.png)](https://example.com)\n\n正文。\n",
    )
    .unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let _ = cache.layout(&doc, &style, &fonts, 300.0, options());
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
    let content = std::rc::Rc::new(
        crate::preview::md_image::decode::load_file_scaled_raw(&path, None)
            .unwrap()
            .into_content(),
    );
    for url in [
        "https://example.com/a.png",
        "https://example.com/b.png",
        "https://example.com/c.png",
        "https://example.com/d.png",
    ] {
        assert!(cache.set_remote_image(url.to_owned(), content.clone()));
    }
    let laid = cache.layout(&doc, &style, &fonts, 300.0, options());
    let rects: Vec<aimio_markdown::scene::Rect> = laid.blocks[0]
        .items
        .iter()
        .filter_map(|item| match item {
            super::types::Item::Image { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(rects.len(), 4, "all badge images loaded: {rects:?}");
    let row = |index: usize| rects[index].y.round() as i32;
    assert_eq!(row(0), row(1), "first two images share flow row");
    assert_eq!(row(2), row(3), "last two images share wrapped row");
    assert!(row(2) > row(0), "third image wraps below: {rects:?}");
    assert!(rects[0].x < rects[1].x && rects[2].x < rects[3].x);
    assert!(
        (rects[1].y - rects[0].y).abs() < 0.01,
        "row aligned: {rects:?}"
    );
}

#[test]
fn raw_html_anchor_images_flow_without_text_splits() {
    let doc = import(
        "<a href=\"https://example.com\"><img src=\"https://example.com/a.png\" alt=\"a\"></a>\n<img src=\"https://example.com/b.png\" alt=\"b\">\n<a href=\"https://example.com\"><img src=\"https://example.com/c.png\" alt=\"c\"></a>\n",
    )
    .unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let _ = cache.layout(&doc, &style, &fonts, 430.0, options());
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
    let content = std::rc::Rc::new(
        crate::preview::md_image::decode::load_file_scaled_raw(&path, None)
            .unwrap()
            .into_content(),
    );
    for url in [
        "https://example.com/a.png",
        "https://example.com/b.png",
        "https://example.com/c.png",
    ] {
        assert!(cache.set_remote_image(url.to_owned(), content.clone()));
    }
    let laid = cache.layout(&doc, &style, &fonts, 430.0, options());
    let block = &laid.blocks[0];
    let rects: Vec<aimio_markdown::scene::Rect> = block
        .items
        .iter()
        .filter_map(|item| match item {
            super::types::Item::Image { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(rects.len(), 3, "three raw html images: {rects:?}");
    assert_eq!(
        block.items.len(),
        3,
        "raw html anchor/close tags must not render as text: {:?}",
        block.items
    );
    assert!(
        rects.iter().all(|rect| (rect.y - rects[0].y).abs() < 0.01),
        "raw html images share one flow row: {rects:?}"
    );
    assert!(rects[0].x < rects[1].x && rects[1].x < rects[2].x);
}

#[test]
fn standalone_br_paragraph_keeps_html_break_height() {
    let doc = import("<br>\n").unwrap();
    let fonts = fonts();
    let style = style();
    let laid = super::layout_doc(&doc, &style, &fonts, 400.0, options());
    assert!(
        (laid.blocks[0].height - 4.0).abs() < 0.01,
        "standalone <br> height matches HTML Break block: {}",
        laid.blocks[0].height
    );
}
