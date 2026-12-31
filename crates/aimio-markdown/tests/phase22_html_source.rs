//! Phase-22 HTML 块源码（ArcMD README 前两块）：默认渲染外观、源码卡默认折叠；
//! 块行右侧按钮展开完整 raw，图片按钮展开解析后的 `<img>` 标签；编辑页全部源码都可编辑（不锁只读）。

use aimio_markdown::document::{DocPos, PlacePath, import};
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, Color, HitPayload, IconName, Point};
use aimio_markdown::typeset::{
    DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, ModelMap, RenderStyle,
    SourceDisplay, UiState,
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
fn arcmd_logo_block_folds_both_sources_and_expands_block_or_img_tag() {
    let doc = import(&format!("{LOGO_RAW}\n\nTail\n")).unwrap();
    let id = doc.blocks[0].id;
    let folded = lay(&doc, &UiState::default());
    let block = &folded.blocks[0];
    assert!(block.block_source, "HTML block exposes block-level source");
    assert!(!has_border(block), "all source cards start folded");
    assert_eq!(block.media.len(), 1, "logo becomes one media slot");
    let slot = &block.media[0];
    assert_eq!(slot.source.as_deref(), Some(TAG_RAW), "img-only source");
    assert!(slot.source_editable, "HTML img tag source is editable");
    assert_eq!(
        slot.source_offset,
        LOGO_RAW.find(TAG_RAW).expect("img tag raw offset")
    );
    assert!(
        slot.buttons
            .iter()
            .any(|button| button.kind == ActionKind::MediaSourceToggle),
        "image hover exposes the source toggle"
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
    assert!(hover_media.hits.iter().any(|hit| matches!(
        &hit.payload,
        HitPayload::Action { kind: ActionKind::MediaSourceToggle, scope, payload }
            if *scope == id && payload == "0"
    )));

    // 块级展开：完整 raw（含外层 `<p>`）可编辑源码卡在内容下方 8px（含图 HTML 块不锁只读）。
    let mut open_block = UiState::default();
    open_block.block_mut(id).source_reveal = 1000;
    let opened = lay(&doc, &open_block);
    let ob = &opened.blocks[0];
    assert!(
        ob.text.contains(LOGO_RAW),
        "block raw is editable caret text: {:?}",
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
    let pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 0,
    };
    let caret = query::caret_rect(&opened, &MockText, &pos).expect("block raw caret rect");
    let hit = query::caret::hit_editable_pos(
        &opened,
        &doc,
        &MockText,
        Point::new(caret.x + 4.0, caret.y + caret.height * 0.5),
    )
    .expect("block raw card is clickable");
    assert_eq!(hit.block, id);

    // 图片级展开：只显示解析后的 `<img>` 标签（去掉外层 `<p align="center">`），映射回整块 raw 偏移。
    let mut open_tag = UiState::default();
    open_tag.block_mut(id).source_reveal = 1000;
    open_tag.block_mut(id).source_media = Some(0);
    let tag_opened = lay(&doc, &open_tag);
    let tb = &tag_opened.blocks[0];
    assert!(
        tb.chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == TAG_RAW),
        "image source card copies only the img tag"
    );
    assert!(!drawn_text(tb).contains("<p"));
    assert!(drawn_text(tb).contains(TAG_RAW));
    assert!(tb.text.contains(TAG_RAW), "img tag card adds caret text");
    let tag_base = LOGO_RAW.find(TAG_RAW).expect("img tag raw offset");
    assert!(tb.spans.iter().any(|span| matches!(
        &span.model,
        ModelMap::Consecutive(pos)
            if pos.block == id && pos.path == PlacePath::Text && pos.offset == tag_base
    )));
    let tag_pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: tag_base,
    };
    let tag_caret = query::caret_rect(&tag_opened, &MockText, &tag_pos).expect("tag caret rect");
    let tag_hit = query::caret::hit_editable_pos(
        &tag_opened,
        &doc,
        &MockText,
        Point::new(tag_caret.x + 4.0, tag_caret.y + tag_caret.height * 0.5),
    )
    .expect("img tag card is clickable");
    assert_eq!(tag_hit.block, id);
    assert!(
        tag_hit.offset >= tag_base && tag_hit.offset <= tag_base + TAG_RAW.len(),
        "img tag caret maps into the raw tag range: {}",
        tag_hit.offset
    );
    let tag_button = tb
        .chrome
        .iter()
        .find(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
        .unwrap();
    assert_eq!(
        tag_button.icon,
        IconName::AngleBrackets,
        "block button stays 'open' while the image source target is expanded"
    );
    let hover_tag = common::scene_of(
        &tag_opened,
        &UiState {
            media_hover: Some((id, 0)),
            ..Default::default()
        },
    );
    assert!(
        hover_tag
            .a11y
            .iter()
            .any(|node| node.name == "[richtext-media-source-close]"),
        "media source toggle flips to collapse label when its target is open"
    );
    assert!(
        hover_media
            .a11y
            .iter()
            .any(|node| node.name == "[richtext-media-source-open]"),
        "folded media source toggle uses the open label"
    );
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
    ui.block_mut(id).source_reveal = 1000;
    // 光标在展开的 HTML 源码卡内（raw 中 `<strong>` 内容起点），等价编辑页点击源码卡文字。
    ui.block_mut(id).caret = Some(DocPos {
        block: id,
        path: PlacePath::Text,
        offset: TEXT_RAW.find("Arc 风格").expect("strong text offset"),
    });
    let display = common::display_for_ui(&doc, &ui);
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

    // 展开块级 raw 卡：可点击落入并编辑；表格渲染文字仍可直接落光标。
    let mut open = UiState::default();
    open.block_mut(id).source_reveal = 1000;
    let opened = lay(&doc, &open);
    let ob = &opened.blocks[0];
    assert!(
        ob.text.contains(raw),
        "table raw is editable caret text: {:?}",
        ob.text
    );
    let pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 0,
    };
    let caret = query::caret_rect(&opened, &MockText, &pos).expect("table raw caret rect");
    let hit = query::caret::hit_editable_pos(
        &opened,
        &doc,
        &MockText,
        Point::new(caret.x + 4.0, caret.y + caret.height * 0.5),
    )
    .expect("table raw card is clickable");
    assert_eq!(hit.block, id);
    assert!(
        query::caret::hit_editable_pos(&opened, &doc, &MockText, preview).is_some(),
        "expanded table keeps rendered table text editable"
    );
}

#[test]
fn loaded_html_image_puts_source_button_next_to_zoom() {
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
    let slot = &laid.blocks[0].media[0];
    let kinds: Vec<ActionKind> = slot.buttons.iter().map(|button| button.kind).collect();
    assert_eq!(
        kinds,
        vec![ActionKind::MediaZoom, ActionKind::MediaSourceToggle],
        "zoom then source at the image top-right"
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

    // 展开：完整 raw 可编辑源码卡在渲染文本下方 8px。
    let mut open = UiState::default();
    open.block_mut(id).source_reveal = 1000;
    let opened = lay(&doc, &open);
    let ob = &opened.blocks[0];
    assert!(
        ob.text.contains(TEXT_RAW),
        "editable raw text: {:?}",
        ob.text
    );
    let border = ob
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("editable source card");
    assert!(
        (border.y - (block.height + 8.0 * (16.0 / 15.0))).abs() < 0.01,
        "card sits 8px below rendered text: card={} content={}",
        border.y,
        block.height
    );
    assert!(ob.spans.iter().any(|span| matches!(
        &span.model,
        ModelMap::Consecutive(pos)
            if pos.block == id && pos.path == PlacePath::Text && pos.offset == 0
    )));
    assert!(
        ob.chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == TEXT_RAW)
    );
    // 源码卡可点击进入 HtmlBlock raw 编辑位置。
    let pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset: 0,
    };
    let caret = query::caret_rect(&opened, &MockText, &pos).expect("source caret rect");
    let hit = query::caret::hit_editable_pos(
        &opened,
        &doc,
        &MockText,
        Point::new(caret.x + 4.0, caret.y + caret.height * 0.5),
    )
    .expect("clickable source card");
    assert_eq!(hit.block, id);
    assert_eq!(hit.path, PlacePath::Text);
    assert!(query::caret::editable_pos(&doc, &pos));
}
