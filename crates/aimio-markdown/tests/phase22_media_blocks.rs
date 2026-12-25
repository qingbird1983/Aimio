//! Phase-22 媒体块：编辑态默认折叠源码、进度裁剪 / 统一源码卡、悬停 chrome 命中、
//! 多徽标按媒体序号悬停与 ImageLinkEdit 场景命中。

use aimio_markdown::document::import;
use aimio_markdown::query;
use aimio_markdown::scene::{HitPayload, Point};
use aimio_markdown::typeset::{
    ActionKind, DisplayOptions, Item, LayoutCache, LayoutEnv, RenderStyle, UiState,
};

mod common;

use common::MockText;

fn layout(
    doc: &aimio_markdown::document::RichDoc,
    ui: &UiState,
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
fn math_source_card_reveal_progress_clips_and_only_emits_actions_when_full() {
    let doc = import("$$\nE = mc^2\n$$\n").unwrap();
    let id = doc.blocks[0].id;
    let folded = layout(&doc, &UiState::default());
    let mut half_ui = UiState::default();
    half_ui.block_mut(id).source_reveal = 500;
    let half = layout(&doc, &half_ui);
    let mut full_ui = UiState::default();
    full_ui.block_mut(id).source_reveal = 1000;
    let full = layout(&doc, &full_ui);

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
    assert_eq!(math_rect(&folded), math_rect(&half));
    assert_eq!(math_rect(&folded), math_rect(&full));
    assert!(folded.blocks[0].height < half.blocks[0].height);
    assert!(half.blocks[0].height < full.blocks[0].height);
    assert!(folded.blocks[0].text.is_empty());
    assert!(actions(&folded.blocks[0]).is_empty());
    assert!(
        actions(&half.blocks[0]).is_empty(),
        "mid-animation is paint-only"
    );
    assert_eq!(full.blocks[0].text, "E = mc^2");
    assert!(full.blocks[0].spans.iter().any(|span| matches!(
        span.model,
        aimio_markdown::typeset::ModelMap::Consecutive(_)
    )));
    let full_actions = actions(&full.blocks[0]);
    assert!(full_actions.contains(&(ActionKind::MediaSourceCopy, "E = mc^2")));
    assert!(
        full_actions
            .iter()
            .any(|(kind, _)| *kind == ActionKind::MediaSourceClose)
    );
    assert!(
        full_actions
            .iter()
            .any(|(kind, _)| *kind == ActionKind::MediaSourceToggle)
    );

    let scene = common::scene_of(&full, &full_ui);
    let copy_hit = scene.hits.iter().find_map(|hit| match &hit.payload {
        HitPayload::Action {
            kind: ActionKind::MediaSourceCopy,
            payload,
            ..
        } => Some(payload.as_str()),
        _ => None,
    });
    assert_eq!(copy_hit, Some("E = mc^2"));
}

#[test]
fn badge_hover_tracks_media_index_and_link_action_rect() {
    let doc = import("[![a](a.png)](https://e.com/a) [![b](b.png)](https://e.com/b)\n").unwrap();
    let id = doc.blocks[0].id;
    let mut ui = UiState::default();
    ui.block_mut(id).hover_media = Some(1);
    let laid = layout(&doc, &ui);
    let block = &laid.blocks[0];
    let media: Vec<_> = block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::A11yImage { rect, .. } | Item::Image { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(media.len(), 2);
    let action = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::ImageLinkAction {
                rect, name, url, ..
            } => Some((*rect, name, url)),
            _ => None,
        })
        .expect("only hovered badge gets link button");
    assert_eq!(action.1, "b");
    assert_eq!(action.2, "https://e.com/b");

    let top = laid.tops[0];
    let second_center = Point::new(
        media[1].x + media[1].width * 0.5,
        top + media[1].y + media[1].height * 0.5,
    );
    assert_eq!(
        query::media_hover_at(&laid, &doc, second_center, 400.0),
        Some((id, 1))
    );
    let button_center = Point::new(
        action.0.x + action.0.width * 0.5,
        top + action.0.y + action.0.height * 0.5,
    );
    assert_eq!(
        query::media_hover_at(&laid, &doc, button_center, 400.0),
        Some((id, 1)),
        "pointer on the link button keeps the same badge"
    );
    let away = Point::new(400.0, top + block.height + 40.0);
    assert_eq!(query::media_hover_at(&laid, &doc, away, 400.0), None);
}
