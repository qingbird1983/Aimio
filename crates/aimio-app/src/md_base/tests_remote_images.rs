//! md_base 远程图片注入/行内图片流测试（Phase-18 自 tests.rs 拆出守单文件上限）。

use aimio_markdown::document::import;
use cpui::FontSystem;

use super::types::DisplayOptions;

fn fonts() -> FontSystem {
    FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts")
}

fn style() -> crate::preview::document_theme::ReadingStyle {
    crate::preview::document_theme::ReadingStyle::new(false, 16, 1.625)
}

fn options() -> DisplayOptions {
    DisplayOptions::default()
}

#[test]
fn remote_image_cache_injection_replaces_placeholder() {
    let doc = import("![图标](https://example.com/a.png)\n").unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let before = cache.layout(&doc, &style, &fonts, 400.0, options());
    assert!(
        before.blocks[0]
            .items
            .iter()
            .all(|item| !matches!(item, super::types::Item::Image { .. })),
        "remote image starts as placeholder"
    );
    assert!(
        cache
            .remote_wanted()
            .iter()
            .any(|(url, _)| url == "https://example.com/a.png"),
        "layout records remote image demand"
    );
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
    let content = aimio_markdown::media::image::decode::load_file_scaled_raw(
        &path,
        None,
        &crate::md_base::CpuiCodec,
    )
    .unwrap()
    .into_content();
    assert!(cache.set_remote_image(
        "https://example.com/a.png".to_owned(),
        std::rc::Rc::new(content),
    ));
    let after = cache.layout(&doc, &style, &fonts, 400.0, options());
    assert!(
        after.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, super::types::Item::Image { .. })),
        "injected remote image renders as bitmap item"
    );
}

#[test]
fn consecutive_inline_images_flow_and_wrap() {
    let doc = import(
        "[![a](https://example.com/a.png)](https://example.com)\n[![b](https://example.com/b.png)](https://example.com)\n[![c](https://example.com/c.png)](https://example.com)\n[![d](https://example.com/d.png)](https://example.com)\n\n正文。\n",
    )
    .unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let _ = cache.layout(&doc, &style, &fonts, 300.0, options());
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
    let content = std::rc::Rc::new(
        aimio_markdown::media::image::decode::load_file_scaled_raw(
            &path,
            None,
            &crate::md_base::CpuiCodec,
        )
        .unwrap()
        .into_content(),
    );
    for url in [
        "https://example.com/a.png",
        "https://example.com/b.png",
        "https://example.com/c.png",
        "https://example.com/d.png",
    ] {
        assert!(cache.set_remote_image(url.to_owned(), content.clone()));
    }
    let laid = cache.layout(&doc, &style, &fonts, 300.0, options());
    let rects: Vec<aimio_markdown::scene::Rect> = laid.blocks[0]
        .items
        .iter()
        .filter_map(|item| match item {
            super::types::Item::Image { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(rects.len(), 4, "all badge images loaded: {rects:?}");
    let row = |index: usize| rects[index].y.round() as i32;
    assert_eq!(row(0), row(1), "first two images share flow row");
    assert_eq!(row(2), row(3), "last two images share wrapped row");
    assert!(row(2) > row(0), "third image wraps below: {rects:?}");
    assert!(rects[0].x < rects[1].x && rects[2].x < rects[3].x);
    assert!(
        (rects[1].y - rects[0].y).abs() < 0.01,
        "row aligned: {rects:?}"
    );
}

#[test]
fn raw_html_anchor_images_flow_without_text_splits() {
    let doc = import(
        "<a href=\"https://example.com\"><img src=\"https://example.com/a.png\" alt=\"a\"></a>\n<img src=\"https://example.com/b.png\" alt=\"b\">\n<a href=\"https://example.com\"><img src=\"https://example.com/c.png\" alt=\"c\"></a>\n",
    )
    .unwrap();
    let fonts = fonts();
    let style = style();
    let mut cache = super::LayoutCache::default();
    let _ = cache.layout(&doc, &style, &fonts, 430.0, options());
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
    let content = std::rc::Rc::new(
        aimio_markdown::media::image::decode::load_file_scaled_raw(
            &path,
            None,
            &crate::md_base::CpuiCodec,
        )
        .unwrap()
        .into_content(),
    );
    for url in [
        "https://example.com/a.png",
        "https://example.com/b.png",
        "https://example.com/c.png",
    ] {
        assert!(cache.set_remote_image(url.to_owned(), content.clone()));
    }
    let laid = cache.layout(&doc, &style, &fonts, 430.0, options());
    let block = &laid.blocks[0];
    let rects: Vec<aimio_markdown::scene::Rect> = block
        .items
        .iter()
        .filter_map(|item| match item {
            super::types::Item::Image { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(rects.len(), 3, "three raw html images: {rects:?}");
    assert_eq!(
        block.items.len(),
        3,
        "raw html anchor/close tags must not render as text: {:?}",
        block.items
    );
    assert!(
        rects.iter().all(|rect| (rect.y - rects[0].y).abs() < 0.01),
        "raw html images share one flow row: {rects:?}"
    );
    assert!(rects[0].x < rects[1].x && rects[1].x < rects[2].x);
}
