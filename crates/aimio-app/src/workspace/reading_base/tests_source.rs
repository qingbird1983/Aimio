//! 阅读页共享源码显示与媒体槽目标回归。

use super::tests::open_doc;

#[test]
fn base_media_source_toggle_uses_shared_display_target() {
    let markdown = "<p><img src=\"brand.png\" alt=\"Logo\"></p>\n";
    let (mut harness, root) = open_doc("media-source", markdown, 1000, 600);
    let (origin, top, button, block_id) = {
        let laid = harness
            .app
            .base_reading
            .last_layout
            .as_ref()
            .expect("layout");
        let origin = harness.app.base_reading.last_origin.expect("origin");
        let (index, block) = laid
            .blocks
            .iter()
            .enumerate()
            .find(|(_, block)| !block.media.is_empty())
            .expect("image block");
        let slot = &block.media[0];
        let button = slot
            .buttons
            .iter()
            .find(|button| button.kind == aimio_markdown::scene::ActionKind::MediaSourceToggle)
            .expect("source button");
        (origin, laid.tops[index], button.rect, block.id)
    };
    let point = (
        origin.0 + button.x + button.width * 0.5,
        origin.1 + top + button.y + button.height * 0.5,
    );
    harness.move_to(point);
    harness.settle();
    harness.click_at(point);
    harness.settle();
    assert_eq!(harness.app.display.expanded, Some(block_id));
    assert_eq!(
        harness.app.base_reading.source_target.get(&block_id),
        Some(&Some(0)),
        "HTML block image source targets media slot 0 instead of whole-block raw"
    );
    let laid = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("expanded layout");
    assert!(
        laid.blocks[0].text.contains("<img"),
        "expanded media source card shows the image tag: {:?}",
        laid.blocks[0].text
    );
    let _ = std::fs::remove_dir_all(&root);
}
