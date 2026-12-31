//! Phase-22 媒体域：编辑态默认折叠源码、进度裁剪 / 统一源码卡、统一 `MediaSlot` 槽、
//! 按槽几何悬停与 `ImageLinkEdit` / chrome 按钮场景命中。

use aimio_markdown::document::import;
use aimio_markdown::query;
use aimio_markdown::scene::{HitPayload, Point};
use aimio_markdown::typeset::{
    ActionKind, DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle,
    SourceDisplay, UiState,
};

mod common;

use common::MockText;

/// Phase-27：本文件测试样式基准字号 16，缩放 `z = 16 / 标准字号 15`；常量类断言按同一 z 缩放。
const Z: f32 = 16.0 / 15.0;

fn layout(
    doc: &aimio_markdown::document::RichDoc,
    ui: &UiState,
    display: &SourceDisplay,
) -> aimio_markdown::typeset::LaidDoc {
    let style = RenderStyle::new(
        false,
        16,
        1.625,
        aimio_markdown::scene::Color::hex(0x1f2329),
    );
    let env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &common::EmptyCodec,
        localizer: &common::KeyLocalizer,
        width: 400.0,
        options: DisplayOptions {
            editing: true,
            ..DisplayOptions::default()
        },
        display,
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    LayoutCache::default().layout(doc, &env, None, ui)
}

fn actions(block: &aimio_markdown::typeset::LaidBlock) -> Vec<(ActionKind, &str)> {
    block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Action { kind, payload, .. } => Some((*kind, payload.as_str())),
            _ => None,
        })
        .collect()
}

#[test]
fn math_edit_block_renders_math_and_unified_source_card_expands_below() {
    let doc = import("$$\nE = mc^2\n$$\n").unwrap();
    let id = doc.blocks[0].id;
    let folded = layout(&doc, &UiState::default(), SourceDisplay::empty());
    // 共享展开状态驱动统一块级源码卡。
    let open_display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let full = layout(&doc, &UiState::default(), &open_display);

    let math_rect = |laid: &aimio_markdown::typeset::LaidDoc| {
        laid.blocks[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Math { rect, .. } => Some(*rect),
                _ => None,
            })
            .expect("math rect")
    };
    assert!(full.blocks[0].height > folded.blocks[0].height);
    assert!(full.blocks[0].source_card.is_some());
    assert!(full.blocks[0].text.contains("E = mc^2"));
    assert_eq!(math_rect(&folded), math_rect(&full));
    assert!(folded.blocks[0].text.is_empty());
    assert!(folded.blocks[0].spans.is_empty());
    assert!(folded.blocks[0].lines.is_empty());
    assert!(folded.blocks[0].chrome.is_empty());
    assert!(actions(&folded.blocks[0]).is_empty());
    assert!(
        !folded.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Border { .. } | Item::Text { .. })),
        "no source card items"
    );

    // 统一媒体槽：公式仍登记 1 槽（定位/焦点环），但无源码文本与源码按钮。
    let slot = &folded.blocks[0].media[0];
    assert_eq!(slot.kind, aimio_markdown::typeset::MediaKind::Math);
    assert!(slot.source.is_none());
    assert_eq!(
        slot.source_path,
        Some(aimio_markdown::document::PlacePath::Text)
    );
    assert!(slot.buttons.is_empty());
    assert!(!slot.zoomable);
    // 公式焦点环水平贴合内容列宽（0..400），上下只外扩 2z。
    assert!((slot.chrome_rect.x - 0.0).abs() < 0.01);
    assert!((slot.chrome_rect.width - 400.0).abs() < 0.01);
    assert!((slot.ring_rect.x - slot.chrome_rect.x).abs() < 0.01);
    assert!((slot.ring_rect.width - slot.chrome_rect.width).abs() < 0.01);
    assert!(
        (slot.ring_rect.y - (slot.chrome_rect.y - 2.0 * (16.0 / 15.0))).abs() < 0.01,
        "math ring expands 2z above content: ring_y={} chrome_y={}",
        slot.ring_rect.y,
        slot.chrome_rect.y
    );
    assert!(
        (slot.ring_rect.height - (slot.chrome_rect.height + 4.0 * (16.0 / 15.0))).abs() < 0.01,
        "math ring expands 2z above and below content: ring_h={} chrome_h={}",
        slot.ring_rect.height,
        slot.chrome_rect.height
    );

    // 块公式定位查询（点击/浮层锚点）：命中公式本体，空白处不命中。
    let rect = math_rect(&folded);
    let center = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
    assert_eq!(query::block_math_at(&folded, &doc, center), Some(id));
    assert_eq!(query::block_math_rect(&folded, &doc, id), Some(rect));
    let away = Point::new(rect.x + rect.width + 40.0, center.y);
    assert_eq!(query::block_math_at(&folded, &doc, away), None);

    let hover_ui = UiState {
        media_hover: Some((id, 0)),
        ..Default::default()
    };
    let hover_scene = common::scene_of(&folded, &hover_ui);
    assert!(
        !hover_scene
            .hits
            .iter()
            .any(|hit| matches!(hit.payload, HitPayload::Action { .. })),
        "math edit block exposes no source-card buttons"
    );
}

#[test]
fn badge_hover_tracks_media_slot_and_link_targets_whole_badge() {
    let doc = import("[![a](a.png)](https://e.com/a) [![b](b.png)](https://e.com/b)\n").unwrap();
    let id = doc.blocks[0].id;
    let ui = UiState {
        media_hover: Some((id, 1)),
        ..Default::default()
    };
    let laid = layout(&doc, &ui, SourceDisplay::empty());
    let block = &laid.blocks[0];
    assert_eq!(block.media.len(), 2, "two badge media slots");
    let media: Vec<_> = block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::A11yImage { rect, .. } | Item::Image { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(media.len(), 2);
    let second = &block.media[1];
    let link = second.link.as_ref().expect("second badge link slot");
    assert_eq!(link.name, "b");
    assert_eq!(link.url, "https://e.com/b");
    // 场景为每个带链接槽的图片本体发 ImageLinkOpen（整块图片可命中，不依赖 hover）。
    let top = laid.tops[0];
    let scene = common::scene_of(&laid, &ui);
    let hit = scene
        .hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::ImageLinkOpen { name, url, .. } if name == "b" => {
                Some((hit.rect, name.as_str(), url.as_str()))
            }
            _ => None,
        })
        .expect("linked badge emits open-link target");
    assert_eq!(hit.1, "b");
    assert_eq!(hit.2, "https://e.com/b");
    assert!((hit.0.x - second.rect.x).abs() < 0.01);
    assert!((hit.0.y - top - second.rect.y).abs() < 0.01);
    assert!(
        scene.hits.iter().any(
            |hit| matches!(&hit.payload, HitPayload::ImageLinkOpen { name, .. } if name == "a")
        ),
        "both linked badges expose targets"
    );
    assert!(
        !common::scene_of(&laid, &UiState::default())
            .hits
            .iter()
            .any(|hit| matches!(hit.payload, HitPayload::Action { .. })),
        "no hover, no media chrome button hits"
    );

    let second_center = Point::new(
        media[1].x + media[1].width * 0.5,
        top + media[1].y + media[1].height * 0.5,
    );
    assert_eq!(
        query::media_hover_at(&laid, &doc, second_center, 400.0),
        Some((id, 1))
    );
    let away = Point::new(400.0, top + block.height + 40.0);
    assert_eq!(query::media_hover_at(&laid, &doc, away, 400.0), None);
}

#[test]
fn source_card_is_8px_below_media_without_divider_and_uses_accent_when_active() {
    use aimio_markdown::scene::Color;
    let doc = import("<div>Hello</div>\n").unwrap();
    let id = doc.blocks[0].id;
    let mut style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    style.ui_accent = Color::hex(0x3574f0);
    let env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &common::EmptyCodec,
        localizer: &common::KeyLocalizer,
        width: 400.0,
        options: DisplayOptions {
            editing: true,
            ..DisplayOptions::default()
        },
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    let folded = LayoutCache::default().layout(&doc, &env, None, &UiState::default());
    let mut ui = UiState::default();
    let open_display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let open_env = LayoutEnv {
        display: &open_display,
        ..env
    };
    let laid = LayoutCache::default().layout(&doc, &open_env, None, &ui);
    let block = &laid.blocks[0];
    let border = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border {
                rect, color, width, ..
            } => Some((*rect, *color, *width)),
            _ => None,
        })
        .expect("source card border");
    assert!(
        (border.0.y - (folded.blocks[0].height + 8.0 * (16.0 / 15.0))).abs() < 0.01,
        "source card sits 8px below media: card={} media_bottom={}",
        border.0.y,
        folded.blocks[0].height
    );
    assert_eq!(border.1, style.colors.code_border);

    ui.block_mut(id).source_active = true;
    let active = LayoutCache::default().layout(&doc, &open_env, None, &ui);
    assert!(
        active.blocks[0].items.iter().any(|item| matches!(
            item,
            Item::Border { color, width, .. }
                if *color == style.ui_accent && (*width - 1.0).abs() < f32::EPSILON
        )),
        "active source card shows 1px accent focus ring"
    );
}

#[test]
fn media_hover_button_tokens_are_opaque() {
    for dark in [false, true] {
        let style = RenderStyle::new(dark, 16, 1.625, aimio_markdown::scene::Color::hex(0x1f2329));
        for (name, color) in [
            ("code_fill", style.colors.code_fill),
            ("code_border_hover", style.colors.code_border_hover),
        ] {
            assert!(
                (color.a - 1.0).abs() < f32::EPSILON,
                "{name} must be opaque (dark={dark}): alpha={}",
                color.a
            );
        }
    }
}

#[test]
fn source_cards_highlight_syntax_with_theme_colors() {
    use aimio_markdown::scene::Color;
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let syntax = style.colors.syntax;
    let base = style.colors.code_text;
    let text_colors = |laid: &aimio_markdown::typeset::LaidDoc| -> Vec<(String, Color)> {
        laid.blocks[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Text { text, color, .. } => Some((text.clone(), *color)),
                _ => None,
            })
            .collect()
    };

    // Mermaid 源码卡：graph 关键字色 + %% 注释色。
    let doc = import("```mermaid\ngraph TD\n  A --> B\n  %% note\n```\n").unwrap();
    let id = doc.blocks[0].id;
    let open_display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let laid = layout(&doc, &UiState::default(), &open_display);
    let texts = text_colors(&laid);
    assert!(
        texts
            .iter()
            .any(|(text, color)| text.contains("graph") && *color == syntax.keyword),
        "mermaid keyword uses keyword color: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|(text, color)| text.contains("%% note") && *color == syntax.comment),
        "mermaid comment uses comment color: {texts:?}"
    );

    // HTML 块级源码卡：标签 / 属性用语法色，不再整卡 code_text 单色。
    let doc = import("<div align=\"center\">hi</div>\n").unwrap();
    let id = doc.blocks[0].id;
    let open_display = SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let laid = layout(&doc, &UiState::default(), &open_display);
    let texts = text_colors(&laid);
    let joined: String = texts.iter().map(|(text, _)| text.as_str()).collect();
    assert!(
        joined.contains("<div"),
        "html raw text stays intact: {joined:?}"
    );
    assert!(
        texts.iter().any(|(_, color)| *color != base),
        "html source uses syntax colors: {texts:?}"
    );
}

#[test]
fn source_card_buttons_share_first_line_and_text_wraps_before_them() {
    let single = import("<div>Hi</div>\n").unwrap();
    let sid = single.blocks[0].id;
    let folded = layout(&single, &UiState::default(), SourceDisplay::empty());
    let open_display = SourceDisplay {
        expanded: Some(sid),
        ..Default::default()
    };
    let open = layout(&single, &UiState::default(), &open_display);
    let block = &open.blocks[0];
    let border = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("single-line card border");
    assert!((border.y - (folded.blocks[0].height + 8.0 * (16.0 / 15.0))).abs() < 0.01);
    let line = block
        .lines
        .iter()
        .find(|line| line.top >= border.y - 0.5 && line.range.end > line.range.start)
        .expect("source line");
    let copy = block
        .chrome
        .iter()
        .find(|item| item.kind == ActionKind::MediaSourceCopy)
        .expect("copy button")
        .rect;
    let close = block
        .chrome
        .iter()
        .find(|item| item.kind == ActionKind::MediaSourceClose)
        .expect("close button")
        .rect;
    assert!(
        copy.y < line.top + line.line_h && copy.y + copy.height > line.top,
        "copy button shares the source line: button={copy:?} line_top={} line_h={}",
        line.top,
        line.line_h
    );
    assert!(close.x + close.width <= border.x + border.width + 0.01);
    assert!(
        border.height <= 16.0 * Z * 2.0 + line.line_h + 0.5,
        "buttons must not take a standalone header row: card_h={} line_h={}",
        border.height,
        line.line_h
    );

    let long = format!("<div>{}</div>\n", "a".repeat(180));
    let long_doc = import(&long).unwrap();
    let lid = long_doc.blocks[0].id;
    let long_display = SourceDisplay {
        expanded: Some(lid),
        ..Default::default()
    };
    let long_open = layout(&long_doc, &UiState::default(), &long_display);
    let lb = &long_open.blocks[0];
    let copy_rect = lb
        .chrome
        .iter()
        .find(|item| item.kind == ActionKind::MediaSourceCopy)
        .expect("long-source copy button")
        .rect;
    let source_top = lb
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Border { rect, .. } => Some(rect.y),
            _ => None,
        })
        .fold(0.0, f32::max);
    let lines: Vec<_> = lb
        .lines
        .iter()
        .filter(|line| line.top >= source_top - 0.5 && !lb.text[line.range.clone()].is_empty())
        .collect();
    assert!(lines.len() >= 3, "long source wraps: {}", lb.text.len());
    assert!(
        lines[0].range.len() < lines[1].range.len(),
        "first line narrows before the buttons: {} vs {}",
        lines[0].range.len(),
        lines[1].range.len()
    );
    let unit = lb
        .spans
        .iter()
        .find(|span| span.range.start >= lines[0].range.start)
        .map_or(0.0, |span| span.font.size * 0.6);
    let first_right = lines[0].left + lines[0].range.len() as f32 * unit;
    assert!(
        first_right <= copy_rect.x - 7.0,
        "first line stops before the copy button: right={first_right} copy_x={}",
        copy_rect.x
    );
    let second_right = lines[1].left + lines[1].range.len() as f32 * unit;
    assert!(
        second_right > copy_rect.x,
        "wrapped lines return to full width under the buttons: right={second_right} copy_x={}",
        copy_rect.x
    );
}
