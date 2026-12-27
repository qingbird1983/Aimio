//! 回归：宫格卡片在缩略图（真实文字渲染）就绪后单击即可打开文档。
//! 缩略树里的纯展示文本画布不得抢卡片命中层的点击（Q-161 P4 `inline_text`）。

mod common;

use cpui_test::{Harness, Role};

fn gallery_with_ready_thumbs(tag: &str) -> (common::Fixture, Harness<aimio_app::Offscreen>) {
    let text = "# 标题\n\n## 小节\n\n这是一段足够长的正文，用来让卡片缩略图覆盖纸张中部，\n\
                这样单击卡片中心就会落在缩略文字区域上。\n\n- 列表一\n- 列表二\n\n\
                再补一段正文，确保缩略区里有密集的段落文字。\n";
    let (fixture, _doc) = common::with_doc(tag, text);
    let mut harness = common::open(
        "gallery",
        Some(fixture.root.clone()),
        Some(fixture.root.clone()),
        false,
        (1440, 900),
    );
    // 缩略图由后台解析 + 淡入，等它真的画到卡片上再点。
    common::wait_until(&mut harness, common::WAIT_MS, "thumbnail rendered", |h| {
        h.all(Role::Label)
            .into_iter()
            .any(|label| label.name().is_some_and(|name| name.contains("足够长")))
    });
    (fixture, harness)
}

#[test]
fn clicking_a_ready_thumbnail_card_opens_the_document() {
    let (fixture, mut harness) = gallery_with_ready_thumbs("gallery-card-click");
    let card = harness.get(Role::Button, "doc").rect();
    let body = harness
        .all(Role::Label)
        .into_iter()
        .find(|label| label.name().is_some_and(|n| n.contains("足够长")))
        .expect("thumbnail rendered its paragraph text");
    // 点缩略正文文字的中心：修复前这里被文本画布命中，卡片收不到点击。
    assert!(body.rect().y > card.y && body.rect().y < card.y + card.h);
    let r = body.rect();
    harness.click_at((r.x + r.w * 0.5, r.y + r.h * 0.5));
    harness.settle();
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(common::WAIT_MS);
    while harness.find(Role::Button, "doc").is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "clicking the thumbnail area must open the document"
        );
        harness.frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = fixture;
}
