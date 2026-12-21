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
