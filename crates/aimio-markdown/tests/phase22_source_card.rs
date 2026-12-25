//! Phase-22 源码卡（独占图片）：编辑态紧贴图片 8px、无题注 / 分隔线、激活态 1px accent 焦点环。

use aimio_markdown::document::import;
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec};
use aimio_markdown::scene::Color;
use aimio_markdown::typeset::{DisplayOptions, Item, LayoutCache, LayoutEnv, RenderStyle, UiState};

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

fn env<'a>(style: &'a RenderStyle, codec: &'a dyn RasterCodec, editing: bool) -> LayoutEnv<'a> {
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
        base_path: None,
        scale_factor: 1.0,
    }
}

#[test]
fn image_source_card_is_8px_below_image_without_caption_and_accents_when_active() {
    let mut style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    style.ui_accent = Color::hex(0x3574f0);
    let codec = SizedCodec;
    let doc = import(&format!("![Alt text]({DATA_PNG})\n")).expect("import");
    let id = doc.blocks[0].id;
    let mut ui = UiState::default();
    ui.block_mut(id).source_reveal = 1000;
    let laid = LayoutCache::default().layout(&doc, &env(&style, &codec, true), None, &ui);
    let block = &laid.blocks[0];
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
        (border.0.y - (image_bottom + 8.0)).abs() < 0.01,
        "image source card sits 8px below image: card={} image_bottom={}",
        border.0.y,
        image_bottom
    );
    assert_eq!(border.1, style.colors.code_border);
    assert!(
        !block.items.iter().any(|item| matches!(
            item,
            Item::Text { text, .. } if text == "Alt text"
        )),
        "editing image source card is not pushed down by an alt caption"
    );
    assert!(
        !block
            .items
            .iter()
            .any(|item| matches!(item, Item::Fill { color, .. } if *color == style.colors.code_header_divider)),
        "source card has no header hairline divider"
    );
    ui.block_mut(id).source_active = true;
    let active = LayoutCache::default().layout(&doc, &env(&style, &codec, true), None, &ui);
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
fn editing_top_inset_keeps_first_image_focus_ring_unclipped() {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let codec = SizedCodec;
    let doc = import(&format!("![Alt text]({DATA_PNG})\n")).expect("import");
    let ui = UiState::default();
    let editing = LayoutCache::default().layout(&doc, &env(&style, &codec, true), None, &ui);
    let ring_y = editing.tops[0] + editing.blocks[0].media[0].ring_rect.y;
    assert!(
        editing.tops[0] >= 8.0 - 0.01,
        "editing document leaves top room for the ring: top={}",
        editing.tops[0]
    );
    assert!(
        ring_y >= -0.01,
        "first image focus ring must not be clipped: ring_y={ring_y}"
    );
    let reading = LayoutCache::default().layout(&doc, &env(&style, &codec, false), None, &ui);
    assert!(
        reading.tops[0].abs() < 0.01,
        "reading layout keeps its top at 0: {}",
        reading.tops[0]
    );
}
