//! 离屏页冒烟矩阵（standards/07 §6）：清单里的每个页面在亮/暗主题下都能渲染首帧，
//! 有可访问内容且确实画出了像素。新增离屏页面登记到 `common::PAGES` 即自动纳入。

mod common;

use cpui_test::Role;

#[test]
fn every_offscreen_page_renders_light_and_dark() {
    let (fixture, doc) = common::workspace("smoke");
    for page in common::PAGES {
        for dark in [false, true] {
            let workspace = Some(fixture.root.clone());
            let path = if *page == "gallery" || page.starts_with("gallery+") {
                Some(fixture.root.clone())
            } else if page.starts_with("settings")
                || *page == "empty"
                || *page == "library-overview"
            {
                None
            } else {
                Some(doc.clone())
            };
            let harness = common::open(page, path, workspace, dark, (1100, 760));

            let accessible = !harness.all(Role::Label).is_empty()
                || !harness.all(Role::Button).is_empty()
                || !harness.all(Role::TreeItem).is_empty();
            assert!(
                accessible,
                "{page} (dark={dark}) has nothing in the accessibility tree"
            );

            let snapshot = harness.snapshot();
            let background = snapshot.pixels.first().copied().unwrap_or(0) & 0x00ff_ffff;
            assert!(
                snapshot
                    .pixels
                    .iter()
                    .any(|pixel| (pixel & 0x00ff_ffff) != background),
                "{page} (dark={dark}) drew only the background"
            );
        }
    }
}
