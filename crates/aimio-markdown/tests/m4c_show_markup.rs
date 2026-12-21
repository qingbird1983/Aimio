//! Phase-12 M4c-1 显示 Markdown 标记：`MarkVisibility::Shown` 在展示文本插入次要色规范标记，
//! 不修改模型文本/偏移；光标/命中/选区/查找高亮经模型↔展示映射保持正确。

use std::collections::HashSet;

use aimio_markdown::document::import;
use aimio_markdown::edit::scene::{BlockOverlays, SearchMark};
use aimio_markdown::edit::{
    self, DisplayBlock, DisplayKind, EditEnv, EditLayout, MarkVisibility, geometry,
};
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaProvider, TextEngine,
};
use aimio_markdown::scene::{Color, DrawOp, FontMetrics, FontSpec};
use aimio_markdown::typeset::{RenderStyle, TextEngineExt};

struct MockText;

impl TextEngine for MockText {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        text.chars().count() as f32 * font.size * 0.5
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
        Err("unused".to_owned())
    }
}

struct Keys;

impl Localizer for Keys {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

fn layout_markdown(markdown: &str, visibility: MarkVisibility) -> (EditLayout, RenderStyle) {
    let doc = import(markdown).expect("import");
    let style = style();
    let blocks = edit::collect_display(&doc, &HashSet::new(), &Keys);
    let mut layout = EditLayout::default();
    layout.replace_blocks(blocks);
    let env = EditEnv {
        style: &style,
        engine: &MockText,
        media: &MockMedia,
        localizer: &Keys,
        col_x: 0.0,
        width: 900.0,
        scale_factor: 1.0,
        base_path: None,
        mark_visibility: visibility,
    };
    let mut hscroll = std::collections::HashMap::new();
    layout.ensure(
        &env,
        doc.source.len(),
        (0.0, 4000.0),
        None,
        None,
        0,
        &mut hscroll,
    );
    (layout, style)
}

fn find_block<'a>(layout: &'a EditLayout, needle: &str) -> &'a DisplayBlock {
    layout
        .blocks
        .iter()
        .find(|block| block.text.contains(needle))
        .expect("block")
}

fn block_layout<'a>(layout: &'a EditLayout, block: &DisplayBlock) -> &'a edit::BlockLayout {
    &layout.cache.get(&block.key).expect("cached").layout
}

fn marked_text(layout: &edit::BlockLayout, style: &RenderStyle, needle: &str) -> bool {
    layout.spans.iter().any(|span| {
        span.color == style.colors.caption
            && layout
                .display_text
                .get(span.range.clone())
                .is_some_and(|slice| slice == needle)
    })
}

#[test]
fn hidden_is_default_and_shown_adds_secondary_markup_without_touching_model_text() {
    let markdown = "**粗体** 与 [链接](https://example.com) 和 `代码` 与 ~~删除~~ ==高亮== *斜体*\n\n# 标题 **加粗**\n";
    let (hidden, style) = layout_markdown(markdown, MarkVisibility::Hidden);
    let block = find_block(&hidden, "粗体");
    assert!(block.markup.iter().any(|piece| piece.text == "**"));
    let model_text = block.text.clone();
    let layout = block_layout(&hidden, block);
    assert_eq!(layout.display_text, model_text);
    assert!(
        !layout.display_text.contains("**"),
        "hidden keeps render appearance"
    );
    assert!(layout.spans.iter().all(|span| span.range == span.model));

    let (shown, _) = layout_markdown(markdown, MarkVisibility::Shown);
    let block = find_block(&shown, "粗体");
    assert_eq!(block.text, model_text, "model text must not change");
    let layout = block_layout(&shown, block);
    assert!(
        layout.display_text.contains("**粗体**"),
        "bold markup shown: {}",
        layout.display_text
    );
    assert!(layout.display_text.contains("[链接](https://example.com)"));
    assert!(layout.display_text.contains("`代码`"));
    assert!(layout.display_text.contains("~~删除~~"));
    assert!(layout.display_text.contains("==高亮=="));
    assert!(layout.display_text.contains("*斜体*"));
    for needle in ["**", "[", "](https://example.com)", "`", "~~", "=="] {
        assert!(
            marked_text(layout, &style, needle),
            "secondary marker span for {needle:?}"
        );
    }
    // 标记 spans 无模型范围；模型 spans 保留模型范围并平移到展示坐标。
    let marker = layout
        .spans
        .iter()
        .find(|span| span.color == style.colors.caption)
        .expect("marker span");
    assert!(marker.model.is_empty());
    let body = layout
        .spans
        .iter()
        .find(|span| span.color == style.colors.link)
        .expect("link span");
    assert_eq!(&model_text[body.model.clone()], "链接");
    assert_eq!(&layout.display_text[body.range.clone()], "链接");

    // 标题前缀以次要色排在展示文本最前。
    let heading = shown
        .blocks
        .iter()
        .find(|block| matches!(block.kind, DisplayKind::Heading(1)))
        .expect("heading");
    let head_layout = block_layout(&shown, heading);
    assert!(head_layout.display_text.starts_with("# "));
    assert!(head_layout.display_text.contains("**加粗**"));
    assert!(marked_text(head_layout, &style, "# "));
}

#[test]
fn model_offsets_map_to_display_for_caret_hit_lines_and_selection() {
    let markdown = "**bold** tail\n";
    let (shown, _) = layout_markdown(markdown, MarkVisibility::Shown);
    let block = find_block(&shown, "bold");
    assert_eq!(block.text, "bold tail");
    let layout = block_layout(&shown, block);
    assert_eq!(layout.display_text, "**bold** tail");
    let measure = |font: FontSpec, text: &str| MockText.width(font, text);

    // 光标：模型偏移 0 落在开头 `**` 之后（展示偏移 2，宽 2 字符）。
    let (x0, _, _) = geometry::caret_geom_in_block(0.0, 0.0, layout, block, 0, &measure);
    let (x1, _, _) = geometry::caret_geom_in_block(0.0, 0.0, layout, block, 1, &measure);
    let expected_x0 = layout.text_x + measure(FontSpec::ui(16.0), "**");
    assert!((x0 - expected_x0).abs() < 0.01, "x0 {x0} vs {expected_x0}");
    assert!((x1 - x0 - 8.0).abs() < 0.01, "one body char after prefix");

    // 行范围仍是模型范围（Home/End 不包含标记）。
    assert_eq!(geometry::line_model_range(block, layout, 0), 0..9);
    assert_eq!(geometry::line_model_range(block, layout, 9), 0..9);

    // 命中：标记字符内 → 插入点模型偏移；正文内 → 对应模型偏移。
    let x_prefix = layout.text_x + 4.0;
    assert_eq!(
        geometry::hit_line_in_block(block, layout, 0, x_prefix, &measure),
        0
    );
    let x_mid = layout.text_x + measure(FontSpec::ui(16.0), "**bo");
    assert_eq!(
        geometry::hit_line_in_block(block, layout, 0, x_mid, &measure),
        2
    );
    assert_eq!(
        geometry::hit_line_in_block(block, layout, 0, 900.0, &measure),
        9
    );

    // 选区/查找高亮：选中模型 "bold"（0..4）只高亮正文 `bold`，不含 `**`。
    let selection_color = Color::hex(0x2255ff);
    let mark_color = Color::hex(0xfab818);
    let block_index = shown
        .blocks
        .iter()
        .position(|item| item.key == block.key)
        .expect("index");
    let overlays = |index: usize, _block: &DisplayBlock| BlockOverlays {
        selection: (index == block_index).then_some(0..4),
        marks: if index == block_index {
            vec![SearchMark {
                range: 4..8,
                color: mark_color,
            }]
        } else {
            Vec::new()
        },
    };
    let doc_env = EditEnv {
        style: &shown_style(),
        engine: &MockText,
        media: &MockMedia,
        localizer: &Keys,
        col_x: 0.0,
        width: 900.0,
        scale_factor: 1.0,
        base_path: None,
        mark_visibility: MarkVisibility::Shown,
    };
    let scene = edit::scene::build(&shown, &doc_env, (0.0, 1000.0), selection_color, &overlays);
    let selection: Vec<_> = scene
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Rect(rect) if rect.fill == Some(selection_color) => Some(rect.rect),
            _ => None,
        })
        .collect();
    assert_eq!(selection.len(), 1, "one selection rect");
    let body_w = measure(FontSpec::ui(16.0), "bold");
    assert!(
        (selection[0].width - body_w).abs() < 0.01,
        "selection covers model text only: {} vs {body_w}",
        selection[0].width
    );
    let mark = scene
        .ops
        .iter()
        .find_map(|op| match op {
            DrawOp::Rect(rect) if rect.fill == Some(mark_color) => Some(rect.rect),
            _ => None,
        })
        .expect("search mark rect");
    let tail_w = measure(FontSpec::ui(16.0), "tail");
    assert!(
        (mark.width - tail_w).abs() < 0.01,
        "search mark covers model range only: {} vs {tail_w}",
        mark.width
    );
    // 选区在正文文本之下。
    let text_pos = scene
        .ops
        .iter()
        .position(|op| matches!(op, DrawOp::Text(text) if text.text.contains("bold")))
        .expect("body text op");
    let selection_pos = scene
        .ops
        .iter()
        .position(|op| matches!(op, DrawOp::Rect(rect) if rect.fill == Some(selection_color)))
        .expect("selection op");
    assert!(selection_pos < text_pos);
}

fn shown_style() -> RenderStyle {
    style()
}

#[test]
fn toggling_mark_visibility_relayouts_cached_blocks_and_restores_hidden() {
    let doc = import("**bold**\n").expect("import");
    let style = style();
    let blocks = edit::collect_display(&doc, &HashSet::new(), &Keys);
    let mut layout = EditLayout::default();
    layout.replace_blocks(blocks);
    let mut hscroll = std::collections::HashMap::new();
    let env_for = |visibility| EditEnv {
        style: &style,
        engine: &MockText,
        media: &MockMedia,
        localizer: &Keys,
        col_x: 0.0,
        width: 900.0,
        scale_factor: 1.0,
        base_path: None,
        mark_visibility: visibility,
    };
    layout.ensure(
        &env_for(MarkVisibility::Hidden),
        doc.source.len(),
        (0.0, 1000.0),
        None,
        None,
        0,
        &mut hscroll,
    );
    let key = layout.blocks[0].key;
    assert_eq!(layout.cache.get(&key).unwrap().layout.display_text, "bold");
    layout.ensure(
        &env_for(MarkVisibility::Shown),
        doc.source.len(),
        (0.0, 1000.0),
        None,
        None,
        0,
        &mut hscroll,
    );
    assert_eq!(
        layout.cache.get(&key).unwrap().layout.display_text,
        "**bold**"
    );
    assert_eq!(
        layout.cache.get(&key).unwrap().mark_visibility,
        MarkVisibility::Shown
    );
    layout.ensure(
        &env_for(MarkVisibility::Hidden),
        doc.source.len(),
        (0.0, 1000.0),
        None,
        None,
        0,
        &mut hscroll,
    );
    assert_eq!(layout.cache.get(&key).unwrap().layout.display_text, "bold");
    assert!(layout.blocks[0].markup.iter().any(|p| p.text == "**"));
}
