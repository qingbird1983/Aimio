//! Q-226 代码家族卡片（代码块 / Mermaid）契约：顶栏无常态底色/无分隔线、折叠高度与进度、
//! 悬停焦点环、语言名悬停底色、Mermaid 统一卡片与横滚/放大/源码入口。

use aimio_markdown::document::import;
use aimio_markdown::render::colors::colors;
use aimio_markdown::scene::{ActionKind, Color, DrawOp, IconName};
use aimio_markdown::typeset::{BlockChrome, Item, LaidBlock, MediaKind, RenderStyle, UiState};

mod common;

fn find_chrome(block: &LaidBlock, kind: ActionKind) -> &BlockChrome {
    block
        .chrome
        .iter()
        .find(|chrome| chrome.kind == kind)
        .unwrap_or_else(|| panic!("missing chrome {kind:?}"))
}

fn code_id(doc: &aimio_markdown::document::RichDoc) -> u64 {
    doc.blocks[0].id
}

#[test]
fn code_header_removes_base_fills_and_divider_but_keeps_hover_fill() {
    let doc = import("```rust\nfn main() {\n    let x = 1;\n}\n```\n").unwrap();
    let id = code_id(&doc);
    let laid = common::lay(&doc, 800.0, false, &UiState::default());
    let block = &laid.blocks[0];
    let palette = colors(false);
    assert!(
        !block.items.iter().any(|item| matches!(
            item,
            Item::Fill { rect, .. } if rect.height <= 1.0
        )),
        "code header hairline divider is removed"
    );
    let fold = find_chrome(block, ActionKind::CodeFold);
    let lang = find_chrome(block, ActionKind::CodeLanguage);
    let wrap = find_chrome(block, ActionKind::CodeWrap);
    let copy = find_chrome(block, ActionKind::CodeCopy);
    assert_eq!(lang.text, "Rust");
    assert!(
        fold.rect.x + fold.rect.width <= lang.rect.x,
        "fold sits left of language name"
    );
    for chrome in [fold, lang, wrap, copy] {
        assert_eq!(chrome.fill, None, "base fill removed: {:?}", chrome.kind);
        assert_eq!(
            chrome.hover_fill,
            Some(palette.code_pill_hover),
            "hover fill retained: {:?}",
            chrome.kind
        );
    }
    assert!(fold.visible, "fold triangle is always visible");
    assert_eq!(fold.icon, IconName::ChevronDown);
    // 常态场景不画按钮/语言名底色；语言名悬停时画悬停底色。
    let plain = common::scene_of(&laid, &UiState::default());
    assert!(!plain.ops.iter().any(|op| matches!(
        op,
        DrawOp::Rect(rect) if rect.fill == Some(palette.code_pill_hover)
    )));
    let hover_chip = UiState {
        lang_hover: Some(id),
        ..Default::default()
    };
    let scene = common::scene_of(&laid, &hover_chip);
    assert!(scene.ops.iter().any(|op| matches!(
        op,
        DrawOp::Rect(rect)
            if rect.fill == Some(palette.code_pill_hover)
                && (rect.rect.x - lang.rect.x).abs() < 0.01
                && (rect.rect.y - lang.rect.y).abs() < 0.01
    )));
    let hover_button = UiState {
        block_hover: Some(id),
        block_hover_action: Some((id, ActionKind::CodeCopy)),
        ..Default::default()
    };
    let scene = common::scene_of(&laid, &hover_button);
    assert!(scene.ops.iter().any(|op| matches!(
        op,
        DrawOp::Rect(rect) if rect.fill == Some(palette.code_pill_hover)
    )));
}

#[test]
fn wrap_scroll_copy_states_and_labels_follow_swapped_names() {
    let doc = import("```rust\nfn main() {}\n```\n").unwrap();
    let id = code_id(&doc);
    let palette = colors(false);
    let wrapped = common::lay(&doc, 800.0, false, &UiState::default());
    let block = &wrapped.blocks[0];
    let wrap = find_chrome(block, ActionKind::CodeWrap);
    assert_eq!(wrap.icon, IconName::Text);
    assert_eq!(wrap.text, "[preview-code-wrap]");
    assert_eq!(wrap.ink, palette.code_header_ink);
    assert!(!wrap.visible, "auto-wrap button shows on hover only");
    let hidden = common::scene_of(
        &wrapped,
        &UiState {
            block_hover: Some(id),
            ..Default::default()
        },
    );
    assert!(
        hidden
            .a11y
            .iter()
            .any(|node| node.name == "[preview-code-wrap]")
    );

    let mut unwrapped_ui = UiState::default();
    unwrapped_ui.block_mut(id).code_unwrapped = true;
    let unwrapped = common::lay(&doc, 800.0, false, &unwrapped_ui);
    let wrap = find_chrome(&unwrapped.blocks[0], ActionKind::CodeWrap);
    assert_eq!(wrap.icon, IconName::ArrowLeftRight);
    assert_eq!(wrap.text, "[preview-code-scroll]");
    assert_eq!(wrap.ink, palette.code_active_pill_ink);
    assert!(
        wrap.visible,
        "active horizontal-scroll button stays visible"
    );
    let active = common::scene_of(
        &unwrapped,
        &UiState {
            block_hover: Some(id),
            ..unwrapped_ui.clone()
        },
    );
    assert!(
        active
            .a11y
            .iter()
            .any(|node| node.name == "[preview-code-scroll]")
    );

    let mut copied_ui = UiState::default();
    copied_ui.block_mut(id).copied = true;
    let copied = common::lay(&doc, 800.0, false, &copied_ui);
    let copy = find_chrome(&copied.blocks[0], ActionKind::CodeCopy);
    assert_eq!(copy.icon, IconName::Check);
    assert_eq!(copy.ink, palette.code_copied_ink);
    assert!(copy.visible);
    assert_eq!(copy.fill, None);
    assert_eq!(copy.hover_fill, Some(palette.code_pill_hover));
    assert_eq!(copy.payload, "fn main() {}");
}

#[test]
fn code_fold_progress_controls_height_chrome_and_hover_ring() {
    let doc = import("```rust\nfn main() {\n    let x = 1;\n}\n```\n").unwrap();
    let id = code_id(&doc);
    let full = common::lay(&doc, 800.0, false, &UiState::default());
    let full_block = &full.blocks[0];
    assert!(!full_block.lines.is_empty());
    let full_h = full_block.height;

    let mut collapsed_ui = UiState::default();
    collapsed_ui.block_mut(id).code_collapsed = true;
    collapsed_ui.block_mut(id).code_folded = 1000;
    let collapsed = common::lay(&doc, 800.0, false, &collapsed_ui);
    let block = &collapsed.blocks[0];
    let fold = find_chrome(block, ActionKind::CodeFold);
    assert_eq!(fold.icon, IconName::ChevronRight);
    assert!(block.lines.is_empty() && block.leaves.is_empty() && block.scrolls.is_empty());
    assert!(block.height < full_h - 10.0, "collapsed keeps header only");
    let scene = common::scene_of(
        &collapsed,
        &UiState {
            block_hover: Some(id),
            ..collapsed_ui.clone()
        },
    );
    assert!(
        scene
            .a11y
            .iter()
            .any(|node| node.name == "[preview-code-unfold]")
    );
    assert!(
        !scene.ops.iter().any(|op| matches!(
            op,
            DrawOp::Text(text) if text.text.contains("fn main")
        )),
        "collapsed body text is hidden (only header text remains)"
    );

    let mut mid_ui = UiState::default();
    mid_ui.block_mut(id).code_folded = 500;
    let mid = common::lay(&doc, 800.0, false, &mid_ui);
    let mid_h = mid.blocks[0].height;
    assert!(
        mid_h > block.height + 1.0 && mid_h < full_h - 1.0,
        "mid fold height between header and full: collapsed={} mid={mid_h} full={full_h}",
        block.height
    );
    assert!(
        mid.blocks[0].lines.is_empty(),
        "animation frames expose no editable lines"
    );

    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let hover_ui = UiState {
        block_hover: Some(id),
        ..Default::default()
    };
    let hover = common::scene_of(&full, &hover_ui);
    assert!(
        hover.ops.iter().any(|op| matches!(
            op,
            DrawOp::Rect(rect)
                if rect.fill.is_none()
                    && rect.border.is_some_and(|border| {
                        border.color == style.ui_accent && (border.width - 1.0).abs() < 0.01
                    })
        )),
        "hovering code card draws 1px accent focus ring"
    );
    let idle = common::scene_of(&full, &UiState::default());
    assert!(!idle.ops.iter().any(|op| matches!(
        op,
        DrawOp::Rect(rect)
            if rect.border.is_some_and(|border| border.color == style.ui_accent)
    )));
}

fn mermaid_doc() -> aimio_markdown::document::RichDoc {
    let long_a = "A".repeat(48);
    let long_b = "B".repeat(48);
    import(&format!(
        "```mermaid\ngraph TD\nA[{long_a}] --> B[{long_b}]\n```\n"
    ))
    .unwrap()
}

#[test]
fn mermaid_preview_uses_code_family_card_with_zoom_and_scroll() {
    let doc = mermaid_doc();
    let id = code_id(&doc);
    let laid = common::lay(&doc, 160.0, false, &UiState::default());
    let block = &laid.blocks[0];
    assert!(
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::FillCorners { .. }))
    );
    assert!(
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::Border { .. }))
    );
    let lang = find_chrome(block, ActionKind::CodeLanguage);
    assert_eq!(lang.text, "Mermaid");
    for kind in [
        ActionKind::CodeFold,
        ActionKind::CodeWrap,
        ActionKind::CodeCopy,
        ActionKind::CodeZoom,
    ] {
        let _ = find_chrome(block, kind);
    }
    assert!(
        block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle),
        "preview Mermaid shares the source toggle with editing"
    );
    assert_eq!(block.media.len(), 1);
    assert_eq!(block.media[0].kind, MediaKind::Mermaid);
    assert!(
        block.media[0].buttons.is_empty(),
        "media slot adds no extra buttons"
    );

    let hover_ui = UiState {
        block_hover: Some(id),
        ..Default::default()
    };
    let scene = common::scene_of(&laid, &hover_ui);
    assert!(scene.hits.iter().any(|hit| matches!(
        &hit.payload,
        aimio_markdown::scene::HitPayload::Action { kind: ActionKind::CodeZoom, payload, .. }
            if payload == "0"
    )));
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    assert!(scene.ops.iter().any(|op| matches!(
        op,
        DrawOp::Rect(rect)
            if rect.border.is_some_and(|border| border.color == style.ui_accent)
    )));

    // 自动换行（默认）按列宽缩放；横向滚动按自然宽度并登记横滚区（矢量图变宽）。
    let wrapped_width = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mermaid { vector, .. } => Some(vector.width),
            _ => None,
        })
        .unwrap();
    assert!(block.scrolls.is_empty());
    let mut unwrapped_ui = UiState::default();
    unwrapped_ui.block_mut(id).code_unwrapped = true;
    let unwrapped = common::lay(&doc, 160.0, false, &unwrapped_ui);
    let unwrapped_block = &unwrapped.blocks[0];
    let unwrapped_width = unwrapped_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mermaid { vector, .. } => Some(vector.width),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        unwrapped_block.scrolls.len(),
        1,
        "natural-width diagram scrolls horizontally: wrapped={wrapped_width} unwrapped={unwrapped_width}"
    );
    assert!(
        unwrapped_width > wrapped_width + 1.0,
        "unwrapped diagram uses natural width: wrapped={wrapped_width} unwrapped={unwrapped_width}"
    );
    assert!(!unwrapped_block.media.is_empty());

    // 折叠只留顶栏。
    let mut folded_ui = UiState::default();
    folded_ui.block_mut(id).code_collapsed = true;
    folded_ui.block_mut(id).code_folded = 1000;
    let folded = common::lay(&doc, 160.0, false, &folded_ui);
    let folded_block = &folded.blocks[0];
    let header = folded_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::FillCorners { rect, .. } => Some(rect.height),
            _ => None,
        })
        .expect("header fill");
    assert!((folded_block.height - header).abs() < 0.01);
    assert!(
        !folded_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
}

#[test]
fn unwrapped_code_scroll_region_reaches_card_bottom_clear_of_text() {
    let long = "x".repeat(240);
    let doc = import(&format!("```rust\nlet very_long_line = \"{long}\";\n```\n")).unwrap();
    let id = code_id(&doc);
    let mut ui = UiState::default();
    ui.block_mut(id).code_unwrapped = true;
    let laid = common::lay(&doc, 400.0, false, &ui);
    let block = &laid.blocks[0];
    assert_eq!(block.scrolls.len(), 1);
    let region = &block.scrolls[0];
    // 滚动容器 = 卡片正文区（左右内边距 + 底部内边距直到卡片底）：条贴块下边不压内容。
    assert!(region.rect.x.abs() < 0.01);
    assert!((region.rect.width - 400.0).abs() < 0.01);
    assert!(
        (region.rect.y + region.rect.height - block.height).abs() < 0.01,
        "scroll region bottom sits on card bottom: region={:?} height={}",
        region.rect,
        block.height
    );
    let max_text_bottom = block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text {
                baseline_y, font, ..
            } => Some(baseline_y + font.size * 0.32),
            _ => None,
        })
        .fold(0.0f32, f32::max);
    assert!(
        block.height - max_text_bottom >= 12.0,
        "bottom padding leaves room for the widest hover scrollbar: bottom={} text={max_text_bottom}",
        block.height
    );
    assert!(
        region.content_w > region.rect.width,
        "long line overflows the card width"
    );
    // 横向滚动仍按卡片右缘裁剪文本、偏移栏随内容滚动（右侧保留内边距由 content_w 计入）。
    let mut scrolled_ui = UiState::default();
    scrolled_ui.block_mut(id).code_unwrapped = true;
    scrolled_ui.block_mut(id).scroll_x = 40;
    let scrolled = common::lay(&doc, 400.0, false, &scrolled_ui);
    let first_before = laid.blocks[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Text { x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    let first_after = scrolled.blocks[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Text { x, .. } => Some(*x),
            _ => None,
        })
        .unwrap();
    assert!((first_after - (first_before - 40.0)).abs() < 1.0);
}

#[test]
fn mermaid_editing_keeps_source_toggle_in_card_header() {
    let doc = mermaid_doc();
    let id = code_id(&doc);
    let laid = common::lay(&doc, 400.0, true, &UiState::default());
    let block = &laid.blocks[0];
    assert!(
        block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
    );
    assert!(block.media[0].buttons.is_empty());
    assert_eq!(
        block.media[0]
            .source
            .as_deref()
            .map(|s| s.contains("graph TD")),
        Some(true)
    );

    let open_display = aimio_markdown::typeset::SourceDisplay {
        expanded: Some(id),
        ..Default::default()
    };
    let open = common::lay_with_display(&doc, 400.0, true, &UiState::default(), &open_display);
    let open_block = &open.blocks[0];
    assert!(open_block.text.contains("graph TD"));
    assert!(
        open_block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::CodeLanguage && chrome.text == "Mermaid")
    );
    // 图表卡片与统一块级源码卡各有外框：源码卡独立排在图表卡下方。
    assert!(open_block.height > block.height + 10.0);
    let borders: Vec<(f32, f32, aimio_markdown::scene::Color)> = open_block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Border { rect, color, .. } => Some((rect.y, rect.height, *color)),
            _ => None,
        })
        .collect();
    assert!(
        borders.len() >= 2,
        "diagram card and unified source card keep separate borders: {borders:?}"
    );
    assert!(borders.iter().any(|(y, _, _)| y.abs() < 0.01));
    let source_border = borders
        .iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("source card border");
    assert!(
        source_border.0 > 36.0,
        "source card sits below the diagram body"
    );
    assert!(
        (source_border.0 + source_border.1 - open_block.height).abs() < 0.01,
        "source card ends at block bottom"
    );
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let diagram_bottom = open_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mermaid { y, vector, .. } => Some(*y + vector.height),
            _ => None,
        })
        .expect("mermaid diagram");
    let first_source_y = open_block
        .lines
        .iter()
        .filter(|line| line.source_card)
        .map(|line| line.top)
        .fold(f32::INFINITY, f32::min);
    assert!(
        first_source_y > diagram_bottom,
        "unified source text sits below the diagram"
    );
    assert_eq!(open_block.media[0].kind, MediaKind::Mermaid);

    // 源码激活态：仅统一源码卡外框变强调色，图表卡外框保持常规灰色。
    let mut active_ui = UiState::default();
    active_ui.block_mut(id).source_active = true;
    let active = common::lay_with_display(&doc, 400.0, true, &active_ui, &open_display);
    let active_block = &active.blocks[0];
    let active_border = active_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { color, rect, .. } if *color == style.ui_accent => Some(*rect),
            _ => None,
        })
        .expect("active source card border");
    assert!((active_border.y + active_border.height - active_block.height).abs() < 0.01);
    assert!(active_block.items.iter().any(|item| matches!(
        item,
        Item::Border { color, .. } if *color == style.colors.code_border
    )));
    // 悬停环仍只包图表卡（不把独立源码卡算进卡片悬停框）。
    let hover_ui = UiState {
        block_hover: Some(id),
        ..Default::default()
    };
    let hover_scene = common::scene_of(&open, &hover_ui);
    assert!(hover_scene.ops.iter().any(|op| matches!(
        op,
        DrawOp::Rect(rect)
            if rect.border.is_some_and(|border| border.color == style.ui_accent)
                && rect.rect.height > 1.0
                && rect.rect.height < open_block.height - 1.0
    )));
}
