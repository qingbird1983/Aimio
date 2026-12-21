//! Phase-13 M3：空段落编辑态锚点行与代码块单行快路径布局/查询回归。

use aimio_markdown::document::{DocPos, PlacePath, RichEditor, import};
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaProvider, TextEngine,
};
use aimio_markdown::query;
use aimio_markdown::scene::{Color, FontMetrics, FontSpec, Point};
use aimio_markdown::typeset::{
    DisplayOptions, Item, LaidDoc, LayoutCache, LayoutEnv, RenderStyle, UiState,
};

struct MockText;

impl TextEngine for MockText {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        font.size * 0.6 * text.chars().count() as f32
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
    fn load_image(&self, _request: &ImageRequest<'_>) -> Option<ImageAsset> {
        None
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
        None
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

fn lay(doc: &aimio_markdown::document::RichDoc, editing: bool, ui: &UiState) -> LaidDoc {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let text = MockText;
    let media = MockMedia;
    let localizer = KeyLocalizer;
    let env = LayoutEnv {
        style: &style,
        text: &text,
        media: &media,
        localizer: &localizer,
        width: 700.0,
        options: DisplayOptions {
            editing,
            ..Default::default()
        },
        base_path: None,
        scale_factor: 1.0,
    };
    LayoutCache::default().layout(doc, &env, None, ui)
}

#[test]
fn empty_paragraph_keeps_caret_hit_and_editing_anchor() {
    let doc = import("First\n").unwrap();
    let first_end = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 5,
    };
    let mut editor = RichEditor::new(doc.clone());
    editor.select_caret(first_end);
    editor.enter(false).expect("split creates empty paragraph");
    let caret = editor.selection.caret.clone();
    assert_ne!(caret.block, doc.blocks[0].id);
    assert_eq!(caret.offset, 0);

    let laid = lay(&editor.doc, true, &UiState::default());
    assert_eq!(
        query::caret::normalize_caret(&laid, &editor.doc, &caret),
        caret,
        "empty paragraph caret must not normalize back to the first block"
    );
    let rect = query::caret_rect(&laid, &MockText, &caret).expect("caret rect in empty paragraph");
    assert!(rect.height > 1.0);
    let hit = query::caret::hit_editable_pos(
        &laid,
        &editor.doc,
        &MockText,
        Point::new(rect.x + 1.0, rect.y + rect.height * 0.5),
    )
    .expect("empty paragraph is clickable");
    assert_eq!(hit.block, caret.block);
    assert_eq!(hit.offset, 0);

    // 阅读态不生成编辑锚点行（保持阅读排版语义）。
    let reading = lay(&editor.doc, false, &UiState::default());
    assert!(query::caret_rect(&reading, &MockText, &caret).is_none());
}

#[test]
fn code_block_fast_path_lays_lines_items_and_leaves() {
    let doc = import("```rust\nfn a() {}\nfn b() {}\n```\n").unwrap();
    let laid = lay(&doc, true, &UiState::default());
    let block = &laid.blocks[0];
    assert_eq!(block.lines.len(), 2);
    assert_eq!(block.leaves.len(), 2);
    assert!(block.lines.iter().all(|line| line.line_h > 1.0));
    let texts: String = block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains("fn a() {}"), "texts={texts:?}");
    assert!(texts.contains("fn b() {}"), "texts={texts:?}");

    // 超宽长行走通用折行回退：产生多个行盒。
    let long = format!("```rust\n{}\n```\n", "let x = 1; ".repeat(40));
    let wide = import(&long).unwrap();
    let wide_laid = lay(&wide, true, &UiState::default());
    assert!(
        wide_laid.blocks[0].lines.len() > 1,
        "wrapped long code line uses generic wrapping"
    );
}
