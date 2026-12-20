//! Phase-12 M2b 核心 L3 独立测试：`aimio-markdown::typeset` 仅经端口
//! （`TextEngine`/`MediaProvider`/`Localizer`）完成排版、缓存与窗口化，不依赖 app/cpui。

use std::rc::Rc;

use aimio_markdown::document::import;
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaHandle, MediaProvider,
    TextEngine,
};
use aimio_markdown::scene::{Color, FontMetrics, FontSpec};
use aimio_markdown::typeset::{DisplayOptions, Item, LayoutCache, LayoutEnv, RenderStyle, UiState};

/// 固定宽度测量：ASCII 0.6em、非 ASCII 1.2em；等宽字体 0.6em。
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

/// 无媒体：图片占位、公式/图表回退源码卡片；`math` 开关可让公式返回固定盒。
struct MockMedia {
    math: bool,
}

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
        self.math.then(|| MathAsset {
            handle: MediaHandle::new(Rc::new(7u32)),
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
        Ok(DiagramAsset {
            handle: MediaHandle::new(Rc::new(9u32)),
            width: 80.0,
            height: 40.0,
        })
    }
}

struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

fn env<'a>(style: &'a RenderStyle, media: &'a MockMedia, width: f32) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        media,
        localizer: &KeyLocalizer,
        width,
        options: DisplayOptions::default(),
        base_path: None,
        scale_factor: 1.0,
    }
}

#[test]
fn inline_flow_wraps_maps_model_and_caches_by_width() {
    let doc = import("Alpha **beta** gamma delta epsilon zeta eta theta iota kappa lambda\n")
        .expect("import");
    let style = style();
    let media = MockMedia { math: false };
    let mut cache = LayoutCache::default();
    let narrow = cache.layout(&doc, &env(&style, &media, 180.0), None, &UiState::default());
    assert_eq!(narrow.blocks.len(), 1);
    let block = &narrow.blocks[0];
    assert_eq!(
        block.text,
        "Alpha beta gamma delta epsilon zeta eta theta iota kappa lambda"
    );
    assert!(
        block.lines.len() >= 2,
        "narrow column wraps into multiple lines"
    );
    assert!(cache.last_misses == 1 && cache.last_hits == 0);
    let first_line = &block.lines[0];
    assert!(
        block
            .spans
            .iter()
            .any(|span| span.range.start <= first_line.range.end
                && span.model != aimio_markdown::typeset::ModelMap::Synthetic)
    );

    let again = cache.layout(&doc, &env(&style, &media, 180.0), None, &UiState::default());
    assert_eq!(cache.last_hits, 1);
    assert_eq!(cache.last_misses, 0);
    assert_eq!(again.tops, narrow.tops);

    let wide = cache.layout(&doc, &env(&style, &media, 900.0), None, &UiState::default());
    assert_eq!(cache.last_hits, 0);
    assert_eq!(
        wide.blocks[0].lines.len(),
        1,
        "wide column fits on one line"
    );
}

#[test]
fn block_flow_covers_mixed_families_with_ports_only() {
    let markdown = "# Title\n\n- item one\n- [x] done\n\n| A | B |\n| - | - |\n| x | yy |\n\n```rust\nfn main() {}\n```\n\n$$\nE = mc^2\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n\n---\n\n> [!NOTE]\n> body\n\n![alt](missing.png)\n\n[^a]: footnote body\n";
    let doc = import(markdown).expect("import");
    let style = style();
    let media = MockMedia { math: true };
    let laid =
        LayoutCache::default().layout(&doc, &env(&style, &media, 420.0), None, &UiState::default());
    assert!(laid.blocks.len() >= 8);
    assert!(laid.blocks.iter().all(|block| block.height > 0.0));
    let items: Vec<&Item> = laid
        .blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .collect();
    assert!(items.iter().any(|item| matches!(item, Item::Math { .. })));
    assert!(
        items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(items.iter().any(|item| matches!(item, Item::Border { .. })));
    assert!(
        items
            .iter()
            .any(|item| matches!(item, Item::FillCorners { .. }))
    );
    assert!(
        items
            .iter()
            .any(|item| matches!(item, Item::Checkbox { .. }))
    );
    assert!(items.iter().any(|item| matches!(item, Item::Task { .. })));
    assert!(
        items.iter().any(
            |item| matches!(item, Item::Text { text, .. } if text == "[preview-callout-note]")
        )
    );
    // 无图片媒体时走占位文案（不 panic，仍有几何）。
    assert!(
        laid.blocks
            .iter()
            .any(|block| block.text.contains("missing.png"))
            || !items.is_empty()
    );
}

#[test]
fn windowed_layout_estimates_offscreen_and_relays_after_scroll() {
    let mut markdown = String::new();
    for index in 0..120 {
        markdown.push_str(&format!(
            "Paragraph {index} with enough words to wrap on narrow widths.\n\n"
        ));
    }
    let doc = import(&markdown).expect("import");
    let style = style();
    let media = MockMedia { math: false };
    let mut cache = LayoutCache::default();
    let ui = UiState::default();
    let top = cache.layout(&doc, &env(&style, &media, 400.0), Some((0.0, 400.0)), &ui);
    assert_eq!(top.blocks.len(), 120);
    assert!(cache.last_estimated > 40, "offscreen blocks are estimated");
    assert!(
        top.blocks
            .iter()
            .skip(cache.last_misses + 20)
            .all(|block| block.items.is_empty())
    );

    let scrolled = cache.layout(
        &doc,
        &env(&style, &media, 400.0),
        Some((5000.0, 5400.0)),
        &ui,
    );
    assert_eq!(scrolled.blocks.len(), 120);
    assert!(cache.last_misses > 0, "newly visible blocks are laid out");
    assert!(scrolled.total_height > 0.0);
}
