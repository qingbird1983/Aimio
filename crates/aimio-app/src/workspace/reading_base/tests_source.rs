//! 阅读页共享源码显示与媒体槽目标回归。

use std::path::PathBuf;
use std::time::Duration;

use cpui_test::{Harness, Setup};

use super::tests::{open_doc, wait_loaded, write_doc};

fn open_motion_doc(tag: &str, markdown: &str) -> (Harness<crate::app::App>, PathBuf) {
    let (root, path) = write_doc(tag, markdown);
    let setup = Setup::new()
        .size(1000, 600)
        .motion(true)
        .theme(crate::theme(false))
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = Harness::with(
        setup,
        crate::boot::offscreen("preview", Some(path), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = None;
    wait_loaded(&mut harness);
    (harness, root)
}

#[test]
fn base_media_source_toggle_expands_with_fold_animation() {
    let markdown = "<p><img src=\"brand.png\" alt=\"Logo\"></p>\n";
    let (mut harness, root) = open_motion_doc("media-source-anim", markdown);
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
        let button = block
            .chrome
            .iter()
            .find(|chrome| chrome.kind == aimio_markdown::scene::ActionKind::MediaSourceToggle)
            .expect("block source button");
        (origin, laid.tops[index], button.rect, block.id)
    };
    let point = (
        origin.0 + button.x + button.width * 0.5,
        origin.1 + top + button.y + button.height * 0.5,
    );
    let closed_h = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("layout")
        .blocks[0]
        .height;
    harness.move_to(point);
    harness.settle();
    harness.click_at(point);
    harness.advance(Duration::from_millis(80));
    assert_eq!(harness.app.display.expanded, Some(block_id));
    let mid_h = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("animated layout")
        .blocks[0]
        .height;
    assert!(
        mid_h > closed_h + 0.5,
        "source card starts growing in mid animation: {closed_h} -> {mid_h}"
    );
    harness.settle();
    let open_h = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("open layout")
        .blocks[0]
        .height;
    assert!(
        open_h > mid_h + 0.5,
        "source card finishes taller: {mid_h} -> {open_h}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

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
        let button = block
            .chrome
            .iter()
            .find(|chrome| chrome.kind == aimio_markdown::scene::ActionKind::MediaSourceToggle)
            .expect("block source button");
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
