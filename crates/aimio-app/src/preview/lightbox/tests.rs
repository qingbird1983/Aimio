use super::*;

fn meta(url: &str, alt: &str, source: Option<PathBuf>) -> ImageGalleryItem {
    ImageGalleryItem {
        url: url.to_owned(),
        alt: alt.to_owned(),
        title: None,
        link: None,
        source,
    }
}

fn raster(color: [u8; 4]) -> ImageContent {
    ImageContent::Bitmap(RasterImage::from_rgba(1, 1, color.to_vec()).expect("raster"))
}

#[test]
fn display_filename_prefers_local_source_then_url_segment() {
    let local = meta(
        "assets/pic.png",
        "图",
        Some(PathBuf::from("E:/doc/assets/pic.png")),
    );
    assert_eq!(display_filename(&local).as_deref(), Some("pic.png"));
    let remote = meta("https://x/a/b.png?q=1#f", "图", None);
    assert_eq!(display_filename(&remote).as_deref(), Some("b.png"));
    let data = meta("data:image/png;base64,AAAA", "图", None);
    assert_eq!(display_filename(&data), None);
}

#[test]
fn header_joins_filename_and_alt_and_truncates_long_text() {
    let item = Item::new_image(
        raster([1, 2, 3, 255]),
        &meta("a/b.png", "攻击率热力图", Some(PathBuf::from("dir/b.png"))),
    );
    assert_eq!(header_text(&item), "b.png · 攻击率热力图");
    let no_alt = Item::new_image(raster([1, 2, 3, 255]), &meta("a/b.png", "", None));
    assert_eq!(header_text(&no_alt), "b.png");
    let long = "图".repeat(100);
    let item = Item::new_image(raster([1, 2, 3, 255]), &meta("x.png", &long, None));
    let text = header_text(&item);
    assert!(text.ends_with('…'));
    assert_eq!(text.chars().count(), HEADER_MAX_CHARS);
}

#[test]
fn open_image_gallery_matches_current_item_and_degrades_to_single() {
    let mut lightbox = Lightbox::default();
    let a = meta("a.png", "A", None);
    let b = meta("b.png", "B", None);
    lightbox.open_image_gallery(
        vec![a.clone(), b.clone()],
        b.clone(),
        raster([0, 0, 255, 255]),
    );
    assert_eq!(lightbox.index, 1);
    assert_eq!(lightbox.gallery.len(), 2);

    // 图集里没有当前项：追加为末项并定位。
    let c = meta("c.png", "C", None);
    lightbox.open_image_gallery(
        vec![a.clone(), b.clone()],
        c.clone(),
        raster([0, 255, 0, 255]),
    );
    assert_eq!(lightbox.index, 2);
    assert_eq!(lightbox.gallery.len(), 3);

    // 空图集 → 单图退化。
    lightbox.open_image_gallery(Vec::new(), c.clone(), raster([0, 255, 0, 255]));
    assert_eq!(lightbox.index, 0);
    assert_eq!(lightbox.gallery.len(), 1);
    assert_eq!(lightbox.gallery[0], c);
}

#[test]
fn orientation_only_enabled_for_static_bitmaps_and_clears_pan() {
    let mut bitmap = Item::new_image(raster([1, 2, 3, 255]), &meta("a.png", "", None));
    assert!(bitmap.can_orient());
    bitmap.pan = (10.0, -5.0);
    bitmap.apply_orientation(geo::Orientation::default().rotate_cw());
    assert_eq!(bitmap.pan, (0.0, 0.0));
    assert_eq!(bitmap.display_size(), Some((1.0, 1.0)));
    let gif = Item::new_image(
        ImageContent::Gif(Rc::new(aimio_markdown::media::image::GifAnimation {
            width: 4,
            height: 3,
            frames: Vec::new(),
            total_bytes: 0,
        })),
        &meta("a.gif", "", None),
    );
    assert!(!gif.can_orient());
}
