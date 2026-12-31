//! Phase-22 源码卡（独占图片）：编辑态与阅读态同排 alt 题注、源码卡在块内容下 8px、无分隔线、激活态 1px accent 焦点环。

use aimio_markdown::document::import;
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec};
use aimio_markdown::scene::Color;
use aimio_markdown::typeset::{
    DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay,
    UiState,
};

mod common;

use common::MockTextWide as MockText;

const DATA_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

struct SizedCodec;

impl RasterCodec for SizedCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(200, 100, vec![255u8; 200 * 100 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

fn env<'a>(
    style: &'a RenderStyle,
    codec: &'a dyn RasterCodec,
    editing: bool,
    display: &'a SourceDisplay,
) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        codec,
        localizer: &KeyLocalizer,
        width: 400.0,
        options: DisplayOptions {
            editing,
            ..DisplayOptions::default()
        },
        display,
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    }
}

#[test]
fn image_source_card_sits_8px_below_caption_and_accents_when_active() {
    let mut style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    style.ui_accent = Color::hex(0x3574f0);
    let codec = SizedCodec;
    let doc = import(&format!("![Alt text]({DATA_PNG})\n")).expect("import");
    let id = doc.blocks[0].id;
    let folded = LayoutCache::default().layout(
        &doc,
        &env(&style, &codec, true, SourceDisplay::empty()),
        None,
        &UiState::default(),
    );
    let content_h = folded.blocks[0].height;
    let mut ui = UiState::default();
    let display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let laid = LayoutCache::default().layout(&doc, &env(&style, &codec, true, &display), None, &ui);
    let block = &laid.blocks[0];
    // 源码卡文本走 Markdown 语法高亮（不再整卡单色 code_text）。
    assert!(
        block.items.iter().any(|item| match item {
            Item::Text { color, .. } => *color != style.colors.code_text,
            _ => false,
        }),
        "markdown image source card is syntax highlighted"
    );
    assert!(
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::Image { .. })),
        "image item shown"
    );
    let image_bottom = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Image { rect, .. } => Some(rect.y + rect.height),
            _ => None,
        })
        .expect("image");
    let border = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, color, .. } => Some((*rect, *color)),
            _ => None,
        })
        .expect("source card");
    assert!(
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::Text { text, .. } if text == "Alt text")),
        "editing image block keeps the reading alt caption"
    );
    assert!(
        (border.0.y - (content_h + 8.0 * (16.0 / 15.0))).abs() < 0.01,
        "image source card sits 8px below block content (caption): card={} content={}",
        border.0.y,
        content_h
    );
    assert!(
        border.0.y > image_bottom + 8.0 + 0.01,
        "caption sits between image and source card: card={} image_bottom={}",
        border.0.y,
        image_bottom
    );
    assert_eq!(border.1, style.colors.code_border);
    ui.block_mut(id).source_active = true;
    let active =
        LayoutCache::default().layout(&doc, &env(&style, &codec, true, &display), None, &ui);
    assert!(
        active.blocks[0].items.iter().any(|item| matches!(
            item,
            Item::Border { color, width, .. }
                if *color == style.ui_accent && (*width - 1.0).abs() < f32::EPSILON
        )),
        "active image source card shows 1px accent focus ring"
    );
}

#[test]
fn editing_and_reading_share_same_top_without_ring_inset() {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let codec = SizedCodec;
    let doc = import(&format!("![Alt text]({DATA_PNG})\n")).expect("import");
    let ui = UiState::default();
    let editing = LayoutCache::default().layout(
        &doc,
        &env(&style, &codec, true, SourceDisplay::empty()),
        None,
        &ui,
    );
    let reading = LayoutCache::default().layout(
        &doc,
        &env(&style, &codec, false, SourceDisplay::empty()),
        None,
        &ui,
    );
    // 编辑/阅读共用同一排版坐标：不再为焦点环给编辑页整体加顶留（切换不跳高度）。
    assert!(
        editing.tops[0].abs() < 0.01,
        "editing layout starts at 0 like reading: top={}",
        editing.tops[0]
    );
    assert!((editing.tops[0] - reading.tops[0]).abs() < 0.01);
    assert!((editing.total_height - reading.total_height).abs() < 0.01);
    // 焦点环贴合图片本体（不再外扩 8z）：环 rect 与图片 rect 一致、圆角跟随图片圆角，
    // 不再越出块顶（编辑/阅读同坐标 P-062 仍成立）。
    let slot = &editing.blocks[0].media[0];
    assert!((slot.ring_rect.x - slot.rect.x).abs() < 0.01);
    assert!((slot.ring_rect.y - slot.rect.y).abs() < 0.01);
    assert!((slot.ring_rect.width - slot.rect.width).abs() < 0.01);
    assert!((slot.ring_rect.height - slot.rect.height).abs() < 0.01);
    assert!(slot.ring_rect.y >= 0.0, "ring stays inside block top");
    let image_radius = editing.blocks[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Image { radius, .. } => Some(*radius),
            _ => None,
        })
        .expect("image item radius");
    assert!(
        (slot.ring_radius - image_radius).abs() < 0.01,
        "ring radius follows image corner radius: {} vs {image_radius}",
        slot.ring_radius
    );
}

#[test]
fn linked_badge_caption_shows_in_editing_like_reading() {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let codec = SizedCodec;
    let doc = import(&format!(
        "[![Listed on Awesome MyGo]({DATA_PNG})](https://awesomemygo.dev/apps/arcmd)\n"
    ))
    .expect("import");
    let read = LayoutCache::default().layout(
        &doc,
        &env(&style, &codec, false, SourceDisplay::empty()),
        None,
        &UiState::default(),
    );
    let edit = LayoutCache::default().layout(
        &doc,
        &env(&style, &codec, true, SourceDisplay::empty()),
        None,
        &UiState::default(),
    );
    let caption = |block: &aimio_markdown::typeset::LaidBlock| {
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::Text { text, .. } if text == "Listed on Awesome MyGo"))
    };
    assert!(caption(&read.blocks[0]), "reading layout shows alt caption");
    assert!(
        caption(&edit.blocks[0]),
        "editing layout keeps the same alt caption as reading"
    );
    assert!((edit.blocks[0].height - read.blocks[0].height).abs() < 0.5);
    let slot = &edit.blocks[0].media[0];
    assert_eq!(
        slot.link.as_ref().map(|link| link.url.as_str()),
        Some("https://awesomemygo.dev/apps/arcmd")
    );
}
