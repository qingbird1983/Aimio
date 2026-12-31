//! 审计 36（2026-12-26）aimio-markdown 范围回归：< 多字节 panic、HTML 实体光标、
//! 扫描器与语义层一致、块移动原位、宽表横滚媒体槽、单元格多图换行、空 HTML 块占位、
//! 源码卡动画缓存与按钮不向左溢出。

mod common;
use common::PlannerSourceBlockExt;

use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, EditKind, EditPlanner, PlacePath, export_markdown,
    html_image_tag_at, import, move_block_to,
};
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::RasterCodec;
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, HitPayload, Point};
use aimio_markdown::typeset::{
    DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay,
    UiState,
};

use common::MockText;

const DATA_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

struct SmallCodec;

impl RasterCodec for SmallCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(16, 16, vec![255u8; 16 * 16 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

fn lay_with(
    doc: &aimio_markdown::document::RichDoc,
    width: f32,
    editing: bool,
    ui: &UiState,
    codec: &dyn RasterCodec,
) -> aimio_markdown::typeset::LaidDoc {
    let style = RenderStyle::new(
        false,
        16,
        1.625,
        aimio_markdown::scene::Color::hex(0x1f2329),
    );
    let display = common::display_for_ui(doc, ui);
    let env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec,
        localizer: &common::KeyLocalizer,
        width,
        options: DisplayOptions {
            editing,
            ..DisplayOptions::default()
        },
        display: &display,
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    LayoutCache::default().layout(doc, &env, None, ui)
}

fn lay(
    doc: &aimio_markdown::document::RichDoc,
    width: f32,
    editing: bool,
    ui: &UiState,
) -> aimio_markdown::typeset::LaidDoc {
    lay_with(doc, width, editing, ui, &common::EmptyCodec)
}

#[test]
fn less_than_before_multibyte_paragraph_layouts_without_panic() {
    let doc = import("x < 中\n\n<😀\n\n前缀 <a中 尾\n").unwrap();
    for editing in [false, true] {
        let laid = lay(&doc, 400.0, editing, &UiState::default());
        assert_eq!(laid.blocks.len(), doc.blocks.len());
    }
}

#[test]
fn html_table_entities_keep_caret_on_raw_boundaries_and_edits_preserve_entity() {
    for (entity, raw_len, whitespace) in [
        ("&amp;", 5usize, false),
        ("&#38;", 5, false),
        ("&nbsp;", 6, true),
    ] {
        let markdown = format!("<table><tr><td>{entity} b</td></tr></table>\n");
        let doc = import(&markdown).unwrap();
        let BlockKind::HtmlBlock { raw } = &doc.blocks[0].kind else {
            panic!("expected html block");
        };
        let raw = raw.clone();
        let id = doc.blocks[0].id;
        let entity_at = raw.find(entity).unwrap();
        let space_at = entity_at + raw_len;
        let b_at = space_at + 1;
        let laid = lay(&doc, 500.0, true, &UiState::default());
        let before_b = DocPos {
            block: id,
            path: PlacePath::Text,
            offset: b_at,
        };
        assert!(
            query::caret_rect(&laid, &MockText, &before_b).is_some(),
            "{entity}: caret before b maps into display"
        );
        if whitespace {
            // `&nbsp;` 本身显示为空白且与相邻空格折叠：左移直接跨回实体起点，不落实体内部。
            let left = query::caret::move_horizontal(&laid, &doc, &before_b, false)
                .expect("left across entity");
            assert_eq!(left.offset, entity_at, "{entity}: stop at entity start");
            let right = query::caret::move_horizontal(&laid, &doc, &left, true)
                .expect("right across entity");
            assert_eq!(right.offset, b_at, "{entity}: right to b");
        } else {
            let left1 = query::caret::move_horizontal(&laid, &doc, &before_b, false)
                .expect("left across space");
            assert_eq!(left1.offset, space_at, "{entity}: stop after entity");
            let left2 = query::caret::move_horizontal(&laid, &doc, &left1, false)
                .expect("left across entity");
            assert_eq!(left2.offset, entity_at, "{entity}: stop at entity start");
            let right1 = query::caret::move_horizontal(&laid, &doc, &left2, true)
                .expect("right across entity");
            assert_eq!(right1.offset, space_at, "{entity}: right jumps entity");
            let right2 = query::caret::move_horizontal(&laid, &doc, &right1, true)
                .expect("right across space");
            assert_eq!(right2.offset, b_at, "{entity}: right to b");
        }

        // 在实体边界后输入/在 b 前退格（删除空格）：写回后实体保持完整。
        let insert_at = space_at;
        let mut editor = EditPlanner::new(doc.clone());
        let mut inserted = raw.clone();
        inserted.insert(insert_at, 'X');
        editor
            .apply_source_block(id, &inserted, insert_at + 1, EditKind::Typing)
            .unwrap();
        let out = export_markdown(&editor.doc).unwrap();
        assert!(
            out.contains(&format!("{entity}X b")),
            "{entity}: insert after entity keeps raw valid: {out}"
        );

        let mut editor = EditPlanner::new(doc);
        let mut backspaced = raw.clone();
        backspaced.replace_range(space_at..space_at + 1, "");
        editor
            .apply_source_block(id, &backspaced, space_at, EditKind::Deleting)
            .unwrap();
        let out = export_markdown(&editor.doc).unwrap();
        assert!(
            out.contains(&format!("{entity}b")),
            "{entity}: backspace before b deletes space only: {out}"
        );
    }
}

#[test]
fn html_image_scanner_matches_semantic_order_with_caption_script_and_nested_tables() {
    let caption_raw = "<table><caption><img src=\"cap.png\"></caption><tr><td><img src=\"cell.png\"></td></tr></table>\n";
    let doc = import(caption_raw).unwrap();
    let laid = lay(&doc, 500.0, true, &UiState::default());
    let block = &laid.blocks[0];
    assert_eq!(block.media.len(), 1, "semantic only sees cell image");
    let cell_at = caption_raw.find("<img src=\"cell.png\">").unwrap();
    assert_eq!(
        html_image_tag_at(caption_raw, 0),
        Some(("<img src=\"cell.png\">".to_owned(), cell_at)),
        "caption image is skipped; ordinal 0 is the cell image"
    );
    assert_eq!(
        block.media[0].source.as_deref(),
        Some("<img src=\"cell.png\">")
    );

    let template_raw = "<template><img src=\"t.png\"></template>\n\n<img src=\"real.png\">\n";
    let doc = import(template_raw).unwrap();
    let laid = lay(&doc, 500.0, true, &UiState::default());
    let media_sources: Vec<_> = laid
        .blocks
        .iter()
        .flat_map(|block| block.media.iter().filter_map(|slot| slot.source.as_deref()))
        .collect();
    assert!(
        media_sources.contains(&"<img src=\"real.png\">"),
        "real image kept: {media_sources:?}"
    );
    assert!(
        !media_sources.iter().any(|source| source.contains("t.png")),
        "template image skipped: {media_sources:?}"
    );
    let real_at = template_raw.find("<img src=\"real.png\">").unwrap();
    assert_eq!(
        html_image_tag_at(template_raw, 0),
        Some(("<img src=\"real.png\">".to_owned(), real_at))
    );

    let nested_raw = "<table><tr><td><table><tr><td><img src=\"nested.png\"></td></tr></table><img src=\"outer.png\"></td></tr></table>\n";
    let doc = import(nested_raw).unwrap();
    let laid = lay(&doc, 500.0, true, &UiState::default());
    assert_eq!(laid.blocks[0].media.len(), 1);
    assert_eq!(
        laid.blocks[0].media[0].source.as_deref(),
        Some("<img src=\"outer.png\">")
    );
    let outer_at = nested_raw.find("<img src=\"outer.png\">").unwrap();
    assert_eq!(
        html_image_tag_at(nested_raw, 0),
        Some(("<img src=\"outer.png\">".to_owned(), outer_at))
    );

    // script 中的假 `<a href>` 不参与文本链接识别。
    let script =
        import("<script>var s=\"<a href=x>\";</script>\n\n<a href=\"ok.md\">ok</a>\n").unwrap();
    let laid = lay(&script, 500.0, true, &UiState::default());
    let urls: Vec<String> = laid
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .filter_map(|item| match item {
            Item::Link { url, .. } => Some(url.clone()),
            _ => None,
        })
        .collect();
    assert!(urls.iter().any(|url| url == "ok.md"), "real link: {urls:?}");
    assert!(
        !urls.iter().any(|url| url == "x"),
        "script fake link skipped: {urls:?}"
    );
}

#[test]
fn move_block_to_in_place_keeps_selection_and_adjacent_cross_blocks_work() {
    let doc = import("A\n\nB\n\nC\n").unwrap();
    let ids: Vec<_> = doc.blocks.iter().map(|block| block.id).collect();
    let pos = |block| DocPos {
        block,
        path: PlacePath::Text,
        offset: 0,
    };
    let in_place_sel = DocSelection::new(pos(ids[0]), pos(ids[1]));
    let plan = move_block_to(&doc, &in_place_sel, ids[0], 0).expect("in-place move");
    assert!(plan.patches.is_empty(), "in-place move emits no patches");
    assert_eq!(plan.selection_after, in_place_sel, "selection preserved");
    assert_eq!(
        export_markdown(&plan.doc_after).unwrap(),
        export_markdown(&doc).unwrap()
    );

    // 相邻移动：光标留在被移动块内时选区保持。
    let inside_sel = DocSelection::caret(DocPos {
        block: ids[0],
        path: PlacePath::Text,
        offset: 0,
    });
    let adjacent = move_block_to(&doc, &inside_sel, ids[0], 1).expect("adjacent move");
    assert!(!adjacent.patches.is_empty());
    assert_eq!(adjacent.selection_after, inside_sel);
    assert_eq!(adjacent.doc_after.blocks[0].id, ids[1]);
    assert_eq!(adjacent.doc_after.blocks[1].id, ids[0]);

    // 跨块移动时选区跨被移动块与外部块才折叠到 caret。
    let cross_sel = DocSelection::new(pos(ids[0]), pos(ids[2]));
    let moved = move_block_to(&doc, &cross_sel, ids[0], 2).expect("cross move");
    assert_eq!(
        moved.selection_after,
        DocSelection::caret(pos(ids[2])),
        "cross-block selection collapses to caret"
    );
}

#[test]
fn wide_scrolled_table_moves_media_slots_and_hover_hit() {
    let row1 = "<tr><td>1</td><td><img src=\"data:image/png;base64,iVBORw0KGgo=\" width=\"40\" alt=\"x\"></td><td>3</td><td>4</td><td>5</td><td>6</td></tr>";
    let row2 = "<tr><td>a</td><td>b</td><td>c</td><td>d</td><td>e</td><td>f</td></tr>";
    let markdown = format!("<table>{row1}{row2}</table>\n");
    let doc = import(&markdown).unwrap();
    let mut scrolled = UiState::default();
    scrolled.block_mut(doc.blocks[0].id).scroll_x = 100;
    let base = lay_with(&doc, 400.0, true, &UiState::default(), &SmallCodec);
    let scrolled_laid = lay_with(&doc, 400.0, true, &scrolled, &SmallCodec);
    let base_slot = &base.blocks[0].media[0];
    let slot = &scrolled_laid.blocks[0].media[0];
    assert!(
        (base_slot.rect.x - slot.rect.x - 100.0).abs() < 0.01,
        "media rect follows scroll: base={} scrolled={}",
        base_slot.rect.x,
        slot.rect.x
    );
    assert!((slot.hit_rect.x - (base_slot.hit_rect.x - 100.0)).abs() < 0.01);
    assert!((slot.ring_rect.x - (base_slot.ring_rect.x - 100.0)).abs() < 0.01);
    for (base_button, button) in base_slot.buttons.iter().zip(&slot.buttons) {
        assert!((base_button.rect.x - button.rect.x - 100.0).abs() < 0.01);
    }
    let top = scrolled_laid.tops[0];
    let point = Point::new(
        slot.rect.x + slot.rect.width * 0.5,
        top + slot.rect.y + slot.rect.height * 0.5,
    );
    assert_eq!(
        query::media_hover_at(&scrolled_laid, &doc, point, 400.0),
        Some((doc.blocks[0].id, 0))
    );
}

#[test]
fn table_cell_multiple_images_wrap_and_min_width_counts_all() {
    let img = format!("<img src=\"{DATA_PNG}\" width=\"60\" alt=\"i\">");
    let markdown = format!(
        "<table><tr><td>{img}{img}{img}</td><td>long explanation text here</td></tr></table>\n"
    );
    let doc = import(&markdown).unwrap();
    let laid = lay_with(&doc, 160.0, true, &UiState::default(), &SmallCodec);
    let block = &laid.blocks[0];
    assert_eq!(block.media.len(), 3);
    let rects: Vec<_> = block.media.iter().map(|slot| slot.rect).collect();
    // 列宽下限按三图合计（而非单图）；窄表缩排不足时折行，不能压进邻列。
    assert!(
        rects[2].y > rects[0].y + 1.0,
        "third image wraps to next line: {rects:?}"
    );
    for (i, a) in rects.iter().enumerate() {
        assert!(
            a.x >= 0.0 && a.x + a.width <= 160.0,
            "image {i} stays within table visible area: {a:?}"
        );
        for (j, b) in rects.iter().enumerate().skip(i + 1) {
            let overlap_x = a.x < b.x + b.width && b.x < a.x + a.width;
            let overlap_y = a.y < b.y + b.height && b.y < a.y + a.height;
            assert!(
                !(overlap_x && overlap_y),
                "slots {i}/{j} overlap: {rects:?}"
            );
        }
    }
    let top = laid.tops[0];
    for (index, slot) in block.media.iter().enumerate() {
        let point = Point::new(
            slot.rect.x + slot.rect.width * 0.5,
            top + slot.rect.y + slot.rect.height * 0.5,
        );
        assert_eq!(
            query::media_hover_at(&laid, &doc, point, 160.0),
            Some((block.id, index as u32))
        );
    }
}

#[test]
fn empty_rendering_html_blocks_keep_placeholder_height_and_source_entry() {
    for raw in [
        "<!-- c -->\n",
        "<div></div>\n",
        "<script>var a = 1;</script>\n",
    ] {
        let doc = import(raw).unwrap();
        assert!(
            matches!(doc.blocks[0].kind, BlockKind::HtmlBlock { .. }),
            "expected html block for {raw:?}"
        );
        let reading = lay(&doc, 400.0, false, &UiState::default());
        let folded = lay(&doc, 400.0, true, &UiState::default());
        let block = &folded.blocks[0];
        assert_eq!(folded.blocks.len(), reading.blocks.len());
        assert!(
            (block.height - reading.blocks[0].height).abs() < 0.01,
            "{raw:?}: empty html block height matches preview baseline (read={} edit={})",
            reading.blocks[0].height,
            block.height
        );
        assert!(block.block_source, "{raw:?}: block source entry exists");
        assert!(
            block
                .chrome
                .iter()
                .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle),
            "{raw:?}: source toggle button exists"
        );
        let mut hover_ui = UiState::default();
        let id = doc.blocks[0].id;
        hover_ui.block_hover = Some(id);
        let hover_laid = lay(&doc, 400.0, true, &hover_ui);
        let scene = common::scene_of(&hover_laid, &hover_ui);
        assert!(
            scene.hits.iter().any(|hit| matches!(
                &hit.payload,
                HitPayload::Action {
                    kind: ActionKind::MediaSourceToggle,
                    scope,
                    ..
                } if *scope == id
            )),
            "{raw:?}: hover exposes block source toggle hit"
        );

        let opened_display = SourceDisplay {
            expanded: Some(id),
            ..Default::default()
        };
        let opened =
            common::lay_with_display(&doc, 400.0, true, &UiState::default(), &opened_display);
        let opened_block = &opened.blocks[0];
        assert!(
            opened_block.text.contains(raw.trim()),
            "{raw:?}: opened source card shows raw: {:?}",
            opened_block.text
        );
    }
}

#[test]
fn source_card_expansion_uses_shared_display_and_cache_is_consistent() {
    let doc = import("<div>E = mc^2</div>\n\nTail paragraph.\n").unwrap();
    let id = doc.blocks[0].id;
    let style = RenderStyle::new(
        false,
        16,
        1.625,
        aimio_markdown::scene::Color::hex(0x1f2329),
    );
    let open_display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let open_env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &common::EmptyCodec,
        localizer: &common::KeyLocalizer,
        width: 400.0,
        options: DisplayOptions {
            editing: true,
            ..DisplayOptions::default()
        },
        display: &open_display,
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    let closed_env = LayoutEnv {
        display: SourceDisplay::empty(),
        ..open_env
    };
    let mut cache = LayoutCache::default();
    let ui = UiState::default();
    let closed = cache.layout(&doc, &closed_env, None, &ui);
    let source_copy = |laid: &aimio_markdown::typeset::LaidDoc| {
        laid.blocks[0]
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceCopy)
    };
    assert!(
        !source_copy(&closed),
        "collapsed HTML block has no source card"
    );
    let cached_open = cache.layout(&doc, &open_env, None, &ui);
    let fresh_open = LayoutCache::default().layout(&doc, &open_env, None, &ui);
    assert_eq!(cached_open.blocks[0].text, fresh_open.blocks[0].text);
    assert!(
        source_copy(&cached_open),
        "expanded HTML block has source card"
    );
    assert!(cached_open.blocks[0].height > closed.blocks[0].height);
    assert!(
        (cached_open.blocks[0].height - fresh_open.blocks[0].height).abs() < 0.01,
        "cached expanded frame matches fresh layout height"
    );
    let payloads = |laid: &aimio_markdown::typeset::LaidDoc| {
        laid.blocks[0]
            .chrome
            .iter()
            .filter(|chrome| {
                matches!(
                    chrome.kind,
                    ActionKind::MediaSourceCopy | ActionKind::MediaSourceClose
                )
            })
            .map(|chrome| (chrome.kind, chrome.payload.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(payloads(&cached_open), payloads(&fresh_open));
    // 同一显示状态第二次排版命中块缓存，不重复重建。
    let again = cache.layout(&doc, &open_env, None, &ui);
    assert_eq!(cache.last_misses, 0);
    assert_eq!(again.blocks[0].text, fresh_open.blocks[0].text);
    // 收起共享显示状态后恢复折叠几何。
    let closed_again = cache.layout(&doc, &closed_env, None, &ui);
    assert!((closed_again.blocks[0].height - closed.blocks[0].height).abs() < 0.01);
    assert!(!source_copy(&closed_again));
}

#[test]
fn narrow_badge_buttons_do_not_overflow_left_of_media_slot() {
    let markdown =
        format!("<p align=\"center\"><img src=\"{DATA_PNG}\" width=\"20\" alt=\"x\"></p>\n");
    let doc = import(&markdown).unwrap();
    let laid = lay_with(&doc, 400.0, true, &UiState::default(), &SmallCodec);
    let slot = &laid.blocks[0].media[0];
    assert!(slot.rect.width < 52.0, "narrow slot: {:?}", slot.rect);
    assert!(!slot.buttons.is_empty(), "buttons registered");
    for button in &slot.buttons {
        assert!(
            button.rect.x >= slot.rect.x - 0.01,
            "button must not overflow left of media slot: button={:?} slot={:?}",
            button.rect,
            slot.rect
        );
    }
}

#[test]
fn source_card_fold_frames_clip_height_and_only_invalidate_expanded_block() {
    let doc = import("<div>E = mc^2</div>\n\nTail paragraph.\n").unwrap();
    let id = doc.blocks[0].id;
    let style = RenderStyle::new(
        false,
        16,
        1.625,
        aimio_markdown::scene::Color::hex(0x1f2329),
    );
    let open_display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let open_env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &common::EmptyCodec,
        localizer: &common::KeyLocalizer,
        width: 400.0,
        options: DisplayOptions {
            editing: true,
            ..DisplayOptions::default()
        },
        display: &open_display,
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    let closed_env = LayoutEnv {
        display: SourceDisplay::empty(),
        ..open_env
    };
    let mut cache = LayoutCache::default();
    let closed_h = cache
        .layout(&doc, &closed_env, None, &UiState::default())
        .blocks[0]
        .height;
    let full_h = cache
        .layout(&doc, &open_env, None, &UiState::default())
        .blocks[0]
        .height;
    assert!(full_h > closed_h + 10.0);
    let mut previous = closed_h;
    for progress in [250u16, 500, 750] {
        let mut ui = UiState::default();
        ui.block_mut(id).source_fold = Some(progress);
        let laid = cache.layout(&doc, &open_env, None, &ui);
        let height = laid.blocks[0].height;
        assert!(
            height > previous && height < full_h,
            "fold frame {progress}/1000 grows between closed and open: {previous} -> {height} -> {full_h}"
        );
        assert!(
            laid.blocks[0].source_card.is_none() && !laid.blocks[0].text.contains("<div>"),
            "animated fold frames are not editable/hit-testable"
        );
        previous = height;
    }
    // 展开/收起只让展开块失效缓存；其它块保持命中。
    let mut cache = LayoutCache::default();
    let _ = cache.layout(&doc, &closed_env, None, &UiState::default());
    let _ = cache.layout(&doc, &open_env, None, &UiState::default());
    assert_eq!(
        cache.last_misses, 1,
        "expanding a source card re-lays out only that block"
    );
}
