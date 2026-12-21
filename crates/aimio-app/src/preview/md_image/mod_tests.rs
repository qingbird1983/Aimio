use super::*;

fn tiny_bitmap() -> ImageContent {
    ImageContent::Bitmap(Raster::new(
        Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("bitmap"),
    ))
}

#[test]
fn raster_reports_original_size_for_layout_but_scaled_storage_bytes() {
    let small = Bitmap::from_rgba(2, 2, vec![0u8; 16]).expect("scaled pixels");
    let raster = Raster::from_parts(small, (100, 50));
    assert_eq!(raster.size(), (100.0, 50.0));
    assert!(raster.is_downscaled());
    assert_eq!(raster.byte_len(), 16);
    let content = ImageContent::Bitmap(raster);
    assert_eq!(content.size(), (100.0, 50.0));
    assert_eq!(content.bytes(), 16);
}

#[test]
fn tiny_bitmap_helper_stays_valid() {
    assert!(tiny_bitmap().bytes() > 0);
}
