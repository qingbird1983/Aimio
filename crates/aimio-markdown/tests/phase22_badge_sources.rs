//! 行内徽标 / 图片源码卡：每槽源码 = 原文片段（Markdown 链接包图 / 引用式 / 行内 HTML 含外层
//! `<a>`）；同段多徽标共用块下卡位、按槽切换源码内容；HTML 块 `<img>` 标签源码保持可编辑。

use aimio_markdown::document::import;
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec};
use aimio_markdown::scene::{ActionKind, Color};
use aimio_markdown::typeset::{
    DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay,
    UiState,
};

mod common;

use common::MockTextWide as MockText;

const DATA_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

struct SmallCodec;

impl RasterCodec for SmallCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(60, 30, vec![255u8; 60 * 30 * 4])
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
    codec: &'a SmallCodec,
    display: &'a SourceDisplay,
) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        codec,
        localizer: &KeyLocalizer,
        width: 400.0,
        options: DisplayOptions {
            editing: true,
            ..DisplayOptions::default()
        },
        display,
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    }
}

fn card_top(block: &aimio_markdown::typeset::LaidBlock) -> Option<f32> {
    block.items.iter().find_map(|item| match item {
        Item::Border { rect, .. } => Some(rect.y),
        _ => None,
    })
}

fn text_content(block: &aimio_markdown::typeset::LaidBlock) -> String {
    block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn paragraph_badges_have_read_only_sources_and_shared_switchable_card() {
    let markdown = format!(
        "[![Build]({DATA_PNG})](https://ci.example) [![Docs]({DATA_PNG})](https://docs.example)\n\n\
<sub>x <a href=\"https://ref.example\"><img src=\"{DATA_PNG}\" alt=\"Ref\"></a></sub>\n"
    );
    let doc = import(&markdown).expect("import");
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let codec = SmallCodec;
    let folded = LayoutCache::default().layout(
        &doc,
        &env(&style, &codec, SourceDisplay::empty()),
        None,
        &UiState::default(),
    );
    let block = &folded.blocks[0];
    assert_eq!(block.media.len(), 2, "two markdown badges");
    assert_eq!(
        block.media[0].source.as_deref(),
        Some(format!("[![Build]({DATA_PNG})](https://ci.example)").as_str())
    );
    assert_eq!(
        block.media[1].source.as_deref(),
        Some(format!("[![Docs]({DATA_PNG})](https://docs.example)").as_str())
    );
    // 行内徽标焦点环贴合徽标本体（不外扩 8z）、圆角跟随图片自身圆角。
    let badge_radius = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Image { radius, .. } => Some(*radius),
            _ => None,
        })
        .expect("badge image radius");
    for slot in &block.media {
        assert!((slot.ring_rect.x - slot.rect.x).abs() < 0.01);
        assert!((slot.ring_rect.y - slot.rect.y).abs() < 0.01);
        assert!((slot.ring_rect.width - slot.rect.width).abs() < 0.01);
        assert!((slot.ring_rect.height - slot.rect.height).abs() < 0.01);
        assert!(
            (slot.ring_radius - badge_radius).abs() < 0.01,
            "badge ring radius follows badge corner radius"
        );
    }
    assert!(
        block.media.iter().all(|slot| !slot.source_editable),
        "markdown inline badge sources stay read-only"
    );
    assert!(
        block.media.iter().all(|slot| slot
            .buttons
            .iter()
            .any(|button| button.kind == ActionKind::MediaSourceToggle)),
        "each badge gets a source toggle button"
    );
    // 行内 HTML 徽标（RawHtml run）源码含外层 `<a><img></a>`。
    let html_block = &folded.blocks[1];
    assert_eq!(html_block.media.len(), 1);
    let html_source = html_block.media[0]
        .source
        .as_deref()
        .expect("inline html source");
    assert!(
        html_source.starts_with("<a href=\"https://ref.example\"><img")
            && html_source.ends_with("</a>"),
        "inline html badge source keeps anchor: {html_source:?}"
    );
    assert!(!html_block.media[0].source_editable);

    // 同一段落两个徽标共用同一卡位与块高，按 `source_media` 切换源码内容。
    let id = doc.blocks[0].id;
    let mut ui0 = UiState::default();
    ui0.block_mut(id).source_reveal = 1000;
    ui0.block_mut(id).source_media = Some(0);
    let display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let laid0 = LayoutCache::default().layout(&doc, &env(&style, &codec, &display), None, &ui0);
    let mut ui1 = UiState::default();
    ui1.block_mut(id).source_reveal = 1000;
    ui1.block_mut(id).source_media = Some(1);
    let laid1 = LayoutCache::default().layout(&doc, &env(&style, &codec, &display), None, &ui1);
    let top0 = card_top(&laid0.blocks[0]).expect("source card for badge 0");
    let top1 = card_top(&laid1.blocks[0]).expect("source card for badge 1");
    assert!(
        (top0 - top1).abs() < 0.01,
        "card position unchanged: {top0} vs {top1}"
    );
    assert!((laid0.blocks[0].height - laid1.blocks[0].height).abs() < 0.01);
    let text0 = text_content(&laid0.blocks[0]);
    let text1 = text_content(&laid1.blocks[0]);
    assert!(
        text0.contains("Build") && text0.contains("ci.example"),
        "badge 0 source shown: {text0:?}"
    );
    assert!(
        !text0.contains("docs.example"),
        "badge 0 card excludes badge 1 source: {text0:?}"
    );
    assert!(
        text1.contains("Docs") && text1.contains("docs.example"),
        "badge 1 source shown: {text1:?}"
    );
    assert!(!text1.contains("ci.example"));
}

#[test]
fn html_block_img_tag_source_stays_editable() {
    let markdown = format!(
        "<p align=\"center\"><a href=\"https://e.com/x\"><img src=\"{DATA_PNG}\" alt=\"A\" width=\"60\"></a></p>\n"
    );
    let doc = import(&markdown).expect("import");
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let codec = SmallCodec;
    let laid = LayoutCache::default().layout(
        &doc,
        &env(&style, &codec, SourceDisplay::empty()),
        None,
        &UiState::default(),
    );
    let block = &laid.blocks[0];
    let slot = &block.media[0];
    let source = slot.source.as_deref().expect("html img source");
    assert!(source.starts_with("<img") && source.contains("width=\"60\""));
    assert!(
        slot.source_editable,
        "html <img> tag source remains editable in block raw"
    );
    assert!(
        slot.buttons
            .iter()
            .any(|button| button.kind == ActionKind::MediaSourceToggle)
    );
}
