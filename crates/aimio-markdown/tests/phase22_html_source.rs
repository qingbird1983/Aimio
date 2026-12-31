//! Phase-22 HTML 块源码（ArcMD README 前两块）：默认渲染外观、源码卡默认折叠；
//! 块行右侧按钮展开完整 raw，图片按钮展开解析后的 `<img>` 标签；编辑页全部源码都可编辑（不锁只读）。

use aimio_markdown::document::{DocPos, PlacePath, import};
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, Color, HitPayload, IconName, Point};
use aimio_markdown::typeset::{
    DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay,
    UiState,
};

mod common;

use common::MockText;

const LOGO_RAW: &str = r#"<p align="center"><img src="docs/images/readme/logo-horizontal.png" alt="ArcMD logo" width="400"></p>"#;
const TAG_RAW: &str =
    r#"<img src="docs/images/readme/logo-horizontal.png" alt="ArcMD logo" width="400">"#;
const TEXT_RAW: &str = r#"<p align="center"><strong>Arc 风格的本地 Markdown 编辑器 — 纯 Go 原生构建，无 Electron / WebView。</strong></p>"#;

fn lay(doc: &aimio_markdown::document::RichDoc, ui: &UiState) -> aimio_markdown::typeset::LaidDoc {
    common::lay(doc, 700.0, true, ui)
}

fn lay_open(
    doc: &aimio_markdown::document::RichDoc,
    block: u64,
) -> aimio_markdown::typeset::LaidDoc {
    let mut display = SourceDisplay::EMPTY;
    display.expand(block);
    common::lay_with_display(doc, 700.0, true, &UiState::default(), &display)
}

fn drawn_text(block: &aimio_markdown::typeset::LaidBlock) -> String {
    block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("")
}

fn has_border(block: &aimio_markdown::typeset::LaidBlock) -> bool {
    block
        .items
        .iter()
        .any(|item| matches!(item, Item::Border { .. }))
}

#[test]
fn arcmd_logo_block_folds_source_and_expands_unified_card() {
    let doc = import(&format!("{LOGO_RAW}\n\nTail\n")).unwrap();
    let id = doc.blocks[0].id;
    let folded = lay(&doc, &UiState::default());
    let block = &folded.blocks[0];
    assert!(block.block_source, "HTML block exposes block-level source");
    assert!(!has_border(block), "source card starts folded");
    assert_eq!(block.media.len(), 1, "logo becomes one media slot");
    let slot = &block.media[0];
    assert_eq!(
        slot.source.as_deref(),
        Some(TAG_RAW),
        "img-only source metadata"
    );
    assert!(
        slot.source_editable,
        "HTML img tag source metadata is editable"
    );
    assert_eq!(
        slot.source_offset,
        LOGO_RAW.find(TAG_RAW).expect("img tag raw offset")
    );
    assert!(
        !slot
            .buttons
            .iter()
            .any(|button| button.kind == ActionKind::MediaSourceToggle),
        "image hover has no separate img-tag source card toggle"
    );

    // 块行右侧纯图标按钮（默认悬停显隐，位于页面右侧同一行）。
    let block_button = block
        .chrome
        .iter()
        .find(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
        .expect("block source button");
    assert!(!block_button.visible && block_button.text.is_empty());
    assert!(
        block_button
            .fill
            .is_some_and(|fill| fill.a >= 1.0 - f32::EPSILON)
            && block_button
                .hover_fill
                .is_some_and(|fill| fill.a >= 1.0 - f32::EPSILON),
        "source button fill/hover fill are opaque so media behind cannot bleed through"
    );
    let z = 16.0 / 15.0; // 与 Typography::z 同基准（审计 40·2：装饰常量随字号等比）。
    assert!((block_button.rect.x - (700.0 - 24.0 - 4.0 * z)).abs() < 0.01);
    assert!(block_button.rect.x + block_button.rect.width <= 700.0);
    assert!(block_button.rect.y >= 0.0 && block_button.rect.y < block.height);
    assert_eq!(block_button.payload, "");

    // hover 块行（非图片）→ 块级按钮命中；hover 图片 → 媒体按钮命中。
    let hover_block = common::scene_of(
        &folded,
        &UiState {
            block_hover: Some(id),
            ..Default::default()
        },
    );
    assert!(hover_block.hits.iter().any(|hit| matches!(
        &hit.payload,
        HitPayload::Action { kind: ActionKind::MediaSourceToggle, scope, payload }
            if *scope == id && payload.is_empty()
    )));
    let hover_media = common::scene_of(
        &folded,
        &UiState {
            media_hover: Some((id, 0)),
            ..Default::default()
        },
    );
    assert!(
        hover_media.hits.iter().all(|hit| !matches!(
            &hit.payload,
            HitPayload::Action {
                kind: ActionKind::MediaSourceToggle,
                ..
            }
        )),
        "media hover no longer exposes a per-image source card toggle"
    );

    // 统一块级展开：完整 raw（含外层 `<p>`）源码卡在内容下方 8px。
    let opened = lay_open(&doc, id);
    let ob = &opened.blocks[0];
    assert!(
        ob.text.contains(LOGO_RAW),
        "block raw is the unified source card text: {:?}",
        ob.text
    );
    let border = ob
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("block source card");
    assert!(
        (border.y - (block.height + 8.0 * (16.0 / 15.0))).abs() < 0.01,
        "card sits 8px below content: card={} content={}",
        border.y,
        block.height
    );
    assert!(drawn_text(ob).contains(LOGO_RAW), "full raw drawn");
    assert!(ob.chrome.iter().any(|chrome| {
        chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == LOGO_RAW
    }));
    assert!(
        ob.chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceClose)
    );
    let open_button = ob
        .chrome
        .iter()
        .find(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
        .unwrap();
    assert_eq!(open_button.icon, IconName::Close);
    let source_start = doc.blocks[0].source.start;
    let caret = query::source_card_caret_rect(&opened, &MockText, id, source_start)
        .expect("block raw source caret rect");
    let hit = query::source_card_hit(
        &opened,
        &MockText,
        Point::new(caret.x + 4.0, caret.y + caret.height * 0.5),
    )
    .expect("unified block raw card is clickable");
    assert_eq!(hit.block, id);
    assert_eq!(hit.range, doc.blocks[0].source);
}

struct SizedCodec;

impl RasterCodec for SizedCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(200, 100, vec![255u8; 200 * 100 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

struct LocalizerStub;

impl Localizer for LocalizerStub {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

#[test]
fn html_text_block_smart_markup_never_turns_rendered_appearance_into_markdown_stars() {
    let doc = import(&format!("{TEXT_RAW}\n\nTail\n")).unwrap();
    let id = doc.blocks[0].id;
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let mut ui = UiState::default();
    // 光标在展开的 HTML 源码卡内（raw 中 `<strong>` 内容起点），等价编辑页点击源码卡文字。
    ui.block_mut(id).caret = Some(DocPos {
        block: id,
        path: PlacePath::Text,
        offset: TEXT_RAW.find("Arc 风格").expect("strong text offset"),
    });
    let display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &SizedCodec,
        localizer: &LocalizerStub,
        width: 700.0,
        options: DisplayOptions {
            editing: true,
            mark_visibility: aimio_markdown::typeset::MarkVisibility::Smart,
            ..Default::default()
        },
        display: &display,
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    let laid = LayoutCache::default().layout(&doc, &env, None, &ui);
    let block = &laid.blocks[0];
    let drawn = drawn_text(block);
    assert!(
        drawn.contains("Arc 风格的本地 Markdown 编辑器"),
        "rendered HTML text stays visible: {drawn:?}"
    );
    assert!(
        !block.text.contains("**"),
        "HTML rendered appearance must not show Markdown ** markers: {:?}",
        block.text
    );
    assert!(
        block.text.contains(TEXT_RAW),
        "source card keeps the raw HTML: {:?}",
        block.text
    );
}

#[test]
fn html_table_text_is_directly_editable_and_block_source_card_stays_editable() {
    let raw = r#"<table><tr><td width="76" align="center" valign="middle"><a href="https://kestray.wl.do"><img src="https://kestray.wl.do/media/kestray-64.png" width="52" height="52" alt="Kestray" /></a></td><td><strong>✨ 如果觉得产品不错，也可以支持下我的其他产品：<a href="https://kestray.wl.do">Kestray</a></strong></td></tr></table>"#;
    let doc = import(&format!("{raw}\n\nTail\n")).unwrap();
    let id = doc.blocks[0].id;
    let kestray_raw = raw.find("Kestray</a>").expect("body link raw offset");
    assert!(
        aimio_markdown::semantic::html_block_has_image(raw),
        "table sample contains an image"
    );
    let folded = lay(&doc, &UiState::default());
    let block = &folded.blocks[0];
    assert!(block.block_source, "HTML table exposes block-level source");
    assert!(
        !block.text.contains(raw),
        "raw starts collapsed: {:?}",
        block.text
    );
    let preview = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Link { label, rect, .. } if label == "Kestray" => Some(Point::new(
                rect.x + rect.width * 0.5,
                folded.tops[0] + rect.y + rect.height * 0.5,
            )),
            _ => None,
        })
        .expect("rendered table preview link text");
    let hit_preview = query::caret::hit_editable_pos(&folded, &doc, &MockText, preview)
        .expect("rendered table text accepts the caret");
    assert_eq!(hit_preview.block, id);
    assert_eq!(hit_preview.path, PlacePath::Text);
    assert!(
        hit_preview.offset >= kestray_raw && hit_preview.offset <= kestray_raw + "Kestray".len(),
        "rendered table text maps into raw HTML: offset={} target={kestray_raw}",
        hit_preview.offset
    );
    assert!(
        block.lines.iter().any(|line| line.html_table),
        "table cell text lines are marked for HTML block caret mapping"
    );

    // 展开统一块级 raw 卡：可点击映射到源字节；表格渲染文字仍可直接落光标。
    let opened = lay_open(&doc, id);
    let ob = &opened.blocks[0];
    assert!(
        ob.text.contains(raw),
        "table raw is the unified source card text: {:?}",
        ob.text
    );
    assert!(ob.source_card.is_some());
    let source_start = doc.blocks[0].source.start;
    let caret = query::source_card_caret_rect(&opened, &MockText, id, source_start)
        .expect("table raw source caret rect");
    let hit = query::source_card_hit(
        &opened,
        &MockText,
        Point::new(caret.x + 4.0, caret.y + caret.height * 0.5),
    )
    .expect("table raw card is clickable");
    assert_eq!(hit.block, id);
    assert_eq!(hit.range, doc.blocks[0].source);
    assert!(
        query::caret::hit_editable_pos(&opened, &doc, &MockText, preview).is_some(),
        "expanded table keeps rendered table text editable"
    );
}

#[test]
fn loaded_html_image_keeps_zoom_on_slot_and_source_button_on_block() {
    let src = "data:image/png;base64,iVBORw0KGgo=";
    let markdown =
        format!("<p align=\"center\"><img src=\"{src}\" alt=\"Logo\" width=\"400\"></p>\n");
    let doc = import(&markdown).unwrap();
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &SizedCodec,
        localizer: &LocalizerStub,
        width: 700.0,
        options: DisplayOptions {
            editing: true,
            ..Default::default()
        },
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    let laid = LayoutCache::default().layout(&doc, &env, None, &UiState::default());
    let block = &laid.blocks[0];
    let slot = &block.media[0];
    let kinds: Vec<ActionKind> = slot.buttons.iter().map(|button| button.kind).collect();
    assert_eq!(
        kinds,
        vec![ActionKind::MediaZoom],
        "media slot only keeps zoom; source expansion moved to the unified block card"
    );
    assert!(
        block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle),
        "HTML block keeps the block-level source button"
    );
    assert_eq!(
        slot.source.as_deref(),
        Some(format!("<img src=\"{src}\" alt=\"Logo\" width=\"400\">").as_str())
    );
}

#[test]
fn arcmd_text_block_renders_by_default_and_expands_editable_raw_below() {
    let doc = import(&format!("{TEXT_RAW}\n\nTail\n")).unwrap();
    let id = doc.blocks[0].id;
    let folded = lay(&doc, &UiState::default());
    let block = &folded.blocks[0];
    assert!(block.block_source);
    assert!(
        block.text.contains("Arc 风格的本地 Markdown 编辑器"),
        "rendered text is visible: {:?}",
        block.text
    );
    assert!(!block.text.contains("<p"), "raw stays collapsed");
    assert!(!has_border(block));
    let button = block
        .chrome
        .iter()
        .find(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
        .expect("block source button");
    assert!(!button.visible && button.text.is_empty());
    let z = 16.0 / 15.0;
    assert!((button.rect.x - (700.0 - 24.0 - 4.0 * z)).abs() < 0.01);

    // 点击渲染文本不会自动落编辑光标/展开源码。
    let line = &block.lines[0];
    let render_point = Point::new(line.left + 4.0, line.top + line.line_h * 0.5);
    assert!(
        query::caret::hit_editable_pos(&folded, &doc, &MockText, render_point).is_none(),
        "clicking rendered HTML text does not open the source box"
    );
    assert!(
        !folded.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Border { .. }))
    );

    // 展开：完整 raw 统一源码卡在渲染文本下方 8px。
    let opened = lay_open(&doc, id);
    let ob = &opened.blocks[0];
    assert!(
        ob.text.contains(TEXT_RAW),
        "unified source card raw text: {:?}",
        ob.text
    );
    let border = ob
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("unified source card");
    assert!(
        (border.y - (block.height + 8.0 * (16.0 / 15.0))).abs() < 0.01,
        "card sits 8px below rendered text: card={} content={}",
        border.y,
        block.height
    );
    let map = ob.source_card.as_ref().expect("source card map");
    assert_eq!(&ob.text[map.text_range.clone()], TEXT_RAW);
    assert!(
        ob.chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == TEXT_RAW)
    );
    let source_start = doc.blocks[0].source.start;
    let caret = query::source_card_caret_rect(&opened, &MockText, id, source_start)
        .expect("source caret rect");
    let hit = query::source_card_hit(
        &opened,
        &MockText,
        Point::new(caret.x + 4.0, caret.y + caret.height * 0.5),
    )
    .expect("clickable source card");
    assert_eq!(hit.block, id);
    assert_eq!(hit.range, doc.blocks[0].source);
    let pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&doc, &pos));
}
