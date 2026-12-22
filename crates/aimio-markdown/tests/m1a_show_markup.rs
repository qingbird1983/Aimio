//! Phase-13 M1a：显示 Markdown 标记（`MarkVisibility::Shown`）在基座 inline 中合成规范标记，
//! 模型偏移不变，光标/选区/导航只作用在正文文本上。

use std::rc::Rc;

use aimio_markdown::document::{BlockKind, DocPos, DocSelection, PlacePath, import};
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaHandle, MediaProvider,
    TextEngine,
};
use aimio_markdown::query;
use aimio_markdown::scene::{Color, FontMetrics, FontSpec};
use aimio_markdown::typeset::{
    DisplayOptions, LaidDoc, LayoutCache, LayoutEnv, MarkVisibility, ModelMap, RenderStyle, UiState,
};

struct MockText;

impl TextEngine for MockText {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        let unit = font.size * 0.6;
        text.chars()
            .map(|ch| if ch.is_ascii() { unit } else { unit * 2.0 })
            .sum()
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        FontMetrics {
            ascent: font.size * 0.8,
            descent: font.size * 0.2,
            line_gap: 0.0,
            x_height: font.size * 0.5,
            cap_height: font.size * 0.7,
            cell: font.size * 0.6,
        }
    }
}

struct MockMedia;

impl MediaProvider for MockMedia {
    fn load_image(&self, request: &ImageRequest<'_>) -> Option<ImageAsset> {
        (!request.url.is_empty()).then(|| ImageAsset {
            handle: MediaHandle::new(Rc::new(1u32)),
            width: 200.0,
            height: 100.0,
        })
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        None
    }

    fn layout_math(
        &self,
        _source: &str,
        _display: bool,
        _size: f32,
        _color: Color,
    ) -> Option<MathAsset> {
        Some(MathAsset {
            handle: MediaHandle::new(Rc::new(2u32)),
            width: 24.0,
            ascent: 12.0,
            descent: 4.0,
        })
    }

    fn layout_mermaid(
        &self,
        _source: &str,
        _width: f32,
        _background: Color,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        Err("no diagram".to_owned())
    }
}

struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

fn lay_with(
    cache: &mut LayoutCache,
    doc: &aimio_markdown::document::RichDoc,
    shown: bool,
) -> LaidDoc {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let text = MockText;
    let media = MockMedia;
    let localizer = KeyLocalizer;
    let env = LayoutEnv {
        style: &style,
        text: &text,
        media: &media,
        localizer: &localizer,
        width: 800.0,
        options: DisplayOptions {
            editing: true,
            mark_visibility: if shown {
                MarkVisibility::Shown
            } else {
                MarkVisibility::Hidden
            },
            ..Default::default()
        },
        base_path: None,
        scale_factor: 1.0,
    };
    cache.layout(doc, &env, None, &UiState::default())
}

fn lay_smart(
    cache: &mut LayoutCache,
    doc: &aimio_markdown::document::RichDoc,
    caret: Option<DocPos>,
) -> LaidDoc {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let text = MockText;
    let media = MockMedia;
    let localizer = KeyLocalizer;
    let mut ui = UiState::default();
    if let Some(caret) = caret {
        let block = caret.block;
        ui.block_mut(block).caret = Some(caret);
    }
    let env = LayoutEnv {
        style: &style,
        text: &text,
        media: &media,
        localizer: &localizer,
        width: 800.0,
        options: DisplayOptions {
            editing: true,
            mark_visibility: MarkVisibility::Smart,
            ..Default::default()
        },
        base_path: None,
        scale_factor: 1.0,
    };
    cache.layout(doc, &env, None, &ui)
}

#[test]
fn markup_visibility_shows_heading_and_inline_markers_without_changing_model_offsets() {
    let doc =
        import("# Title\n\nAlpha **bold** [link](https://example.com) `code` omega\n").unwrap();
    let source = doc.export().to_owned();
    let mut cache = LayoutCache::default();
    let shown = lay_with(&mut cache, &doc, true);
    let hidden = lay_with(&mut cache, &doc, false);

    assert_eq!(hidden.blocks[0].text, "Title");
    assert_eq!(hidden.blocks[1].text, "Alpha bold link code omega");
    assert!(
        hidden.blocks.iter().all(|block| block
            .spans
            .iter()
            .all(|span| span.model != ModelMap::Synthetic)),
        "hidden layout inserts no synthetic markers"
    );

    assert_eq!(shown.blocks[0].text, "# Title");
    assert!(
        shown.blocks[1].text == "Alpha **bold** [link](https://example.com) `code` omega",
        "shown text={:?}",
        shown.blocks[1].text
    );
    assert!(
        shown
            .blocks
            .iter()
            .flat_map(|block| &block.spans)
            .any(|span| span.model == ModelMap::Synthetic),
        "synthetic marker spans are inserted"
    );
    assert_eq!(doc.export(), source, "display markup never edits the model");

    // 同一缓存再切回隐藏：键含 DisplayOptions，立刻回到无标记展示。
    let hidden_again = lay_with(&mut cache, &doc, false);
    assert_eq!(hidden_again.blocks[1].text, "Alpha bold link code omega");
}

#[test]
fn smart_markup_reveals_only_touched_elements_and_heading_prefix_at_start() {
    let markdown = "# Title\n\nAlpha **bold** [link](https://example.com) `code` omega\n\n| H |\n| - |\n| **cell** |\n";
    let doc = import(markdown).unwrap();
    let source = doc.export().to_owned();
    let heading_id = doc.blocks[0].id;
    let paragraph_id = doc.blocks[1].id;
    let table_id = doc.blocks[2].id;
    let pos = |block, path, offset| DocPos {
        block,
        path,
        offset,
    };
    let lay_smart = |cache: &mut LayoutCache, caret: Option<DocPos>| -> LaidDoc {
        lay_smart(cache, &doc, caret)
    };
    let block_text = |laid: &LaidDoc, id| -> String {
        laid.blocks
            .iter()
            .find(|block| block.id == id)
            .map(|block| block.text.clone())
            .expect("block")
    };
    let mut cache = LayoutCache::default();

    // 无光标 / 光标在普通文本：整体不显示任何标记。
    let idle = lay_smart(&mut cache, None);
    assert_eq!(block_text(&idle, heading_id), "Title");
    assert_eq!(
        block_text(&idle, paragraph_id),
        "Alpha bold link code omega"
    );
    assert_eq!(block_text(&idle, table_id), "H\ncell");

    // 光标在粗体内部：只显现粗体前后标记；链接/代码/标题仍隐藏。
    let bold = lay_smart(&mut cache, Some(pos(paragraph_id, PlacePath::Text, 8)));
    assert_eq!(
        block_text(&bold, paragraph_id),
        "Alpha **bold** link code omega"
    );
    assert_eq!(block_text(&bold, heading_id), "Title");

    // 光标紧贴链接起点：链接显现 `[text](url)`，粗体不显现。
    let link = lay_smart(&mut cache, Some(pos(paragraph_id, PlacePath::Text, 11)));
    assert_eq!(
        block_text(&link, paragraph_id),
        "Alpha bold [link](https://example.com) code omega"
    );

    // 行内代码仅光标落入时显现反引号。
    let code = lay_smart(&mut cache, Some(pos(paragraph_id, PlacePath::Text, 18)));
    assert_eq!(
        block_text(&code, paragraph_id),
        "Alpha bold link `code` omega"
    );

    // 标题 `# ` 只在内容首位置（offset 0）显现。
    let heading_start = lay_smart(&mut cache, Some(pos(heading_id, PlacePath::Text, 0)));
    assert_eq!(block_text(&heading_start, heading_id), "# Title");
    let heading_mid = lay_smart(&mut cache, Some(pos(heading_id, PlacePath::Text, 2)));
    assert_eq!(block_text(&heading_mid, heading_id), "Title");

    // 表格：单元格内粗体按光标路径显现，其它单元格不受影响。
    let cell = lay_smart(&mut cache, Some(pos(table_id, PlacePath::Cell(1), 2)));
    assert_eq!(block_text(&cell, table_id), "H\n**cell**");
    let other_cell = lay_smart(&mut cache, Some(pos(table_id, PlacePath::Cell(0), 0)));
    assert_eq!(block_text(&other_cell, table_id), "H\ncell");

    assert_eq!(doc.export(), source, "smart display never edits the model");
}

#[test]
fn smart_markup_reveals_block_markers_only_at_content_head() {
    let markdown = "- item\n\n- [ ] task\n\n> quote\n\n```rust\nlet x = 1;\n```\n";
    let doc = import(markdown).unwrap();
    let mut cache = LayoutCache::default();
    let item_texts = |laid: &LaidDoc| -> Vec<String> {
        laid.blocks
            .iter()
            .flat_map(|block| block.items.iter())
            .filter_map(|item| match item {
                aimio_markdown::typeset::Item::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let idle = lay_smart(&mut cache, &doc, None);
    let idle_texts = item_texts(&idle);
    for marker in ["-", "[ ]", ">", "```rust"] {
        assert!(
            !idle_texts.iter().any(|text| text == marker),
            "idle shows no source marker {marker:?}: {idle_texts:?}"
        );
    }
    // 光标落在各块内容首位置时分别显现其单边标记。
    for (needle, marker) in [
        ("item", "-"),
        ("task", "[ ]"),
        ("quote", ">"),
        ("let x = 1;", "```rust"),
    ] {
        let pos = idle
            .blocks
            .iter()
            .find_map(|block| {
                let at = block.text.find(needle)?;
                block.spans.iter().find_map(|span| {
                    if span.range.start <= at
                        && at < span.range.end
                        && let ModelMap::Consecutive(start) = &span.model
                    {
                        return Some(DocPos {
                            offset: 0,
                            ..start.clone()
                        });
                    }
                    None
                })
            })
            .unwrap_or_else(|| panic!("position for {needle:?}"));
        let laid = lay_smart(&mut cache, &doc, Some(pos));
        let texts = item_texts(&laid);
        assert!(
            texts.iter().any(|text| text == marker),
            "caret at head of {needle:?} reveals {marker:?}: {texts:?}"
        );
    }
}

#[test]
fn markup_offsets_keep_caret_selection_and_navigation_on_text() {
    let doc = import("Alpha **bold** omega\n").unwrap();
    let mut cache = LayoutCache::default();
    let shown = lay_with(&mut cache, &doc, true);
    let id = doc.blocks[0].id;
    let pos = |offset: usize| DocPos {
        block: id,
        path: PlacePath::Text,
        offset,
    };
    let text = MockText;
    let unit = 16.0 * 0.6;

    // 展示文本 "Alpha **bold** omega"：模型 6（bold 起点）的光标应在开标记后（展示 8）。
    let caret = query::caret_rect(&shown, &text, &pos(6)).expect("caret");
    assert!(
        (caret.x - 8.0 * unit).abs() < 0.01,
        "caret at bold start sits after opening markers: x={}",
        caret.x
    );
    let caret = query::caret_rect(&shown, &text, &pos(0)).expect("caret");
    assert!((caret.x - 0.0).abs() < 0.01);

    // 选区只覆盖正文：0..6 "Alpha " 不包含 bold 开标记；6..10 "bold" 不包含闭标记。
    let alpha = query::selection_rects(&shown, &text, &DocSelection::new(pos(0), pos(6)));
    assert_eq!(alpha.len(), 1);
    assert!((alpha[0].x - 0.0).abs() < 0.01);
    assert!(
        (alpha[0].width - 6.0 * unit).abs() < 0.01,
        "alpha={:?}",
        alpha[0]
    );
    let bold = query::selection_rects(&shown, &text, &DocSelection::new(pos(6), pos(10)));
    assert_eq!(bold.len(), 1);
    assert!(
        (bold[0].x - 8.0 * unit).abs() < 0.01,
        "bold x={}",
        bold[0].x
    );
    assert!(
        (bold[0].width - 4.0 * unit).abs() < 0.01,
        "bold selection covers text only: width={}",
        bold[0].width
    );

    // 左右移动跳过纯标记位置：5 -> 6 -> 5 不回卡在同一模型偏移。
    let right = query::caret::move_horizontal(&shown, &doc, &pos(5), true).expect("right");
    assert_eq!(right.offset, 6);
    let left = query::caret::move_horizontal(&shown, &doc, &right, false).expect("left");
    assert_eq!(left.offset, 5);

    // 点击合成标记映射到相邻正文边界，而不是落空。
    let hit = query::hit_test(
        &shown,
        &text,
        aimio_markdown::scene::Point::new(7.0 * unit, 10.0),
    );
    let hit = hit.expect("hit marker");
    let model = hit.model.expect("marker maps to adjacent text");
    assert!(model.offset == 6 || model.offset == 10, "model={model:?}");
    assert!(matches!(doc.blocks[0].kind, BlockKind::Paragraph));
}
