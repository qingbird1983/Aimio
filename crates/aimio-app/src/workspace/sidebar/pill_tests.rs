//! 详情首行胶囊宽度行为(Q-236 三轮):侧栏拉宽时完整显示仓库名,
//! 只有拉窄到放不下(胶囊顶到工具区上限)才截断。

use std::path::PathBuf;

use cpui_test::{Harness, Role, Setup};

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-pill-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

/// 长名工作区:宽侧栏(800)下胶囊不贴工具区上限(名字完整显示),
/// 窄侧栏(240)下胶囊贴上限(截断)。采样胶囊高亮底色的右端对比。
#[test]
fn detail_pill_shows_full_name_when_wide_and_truncates_when_tight() {
    let root = temp_root("grow");
    let name = "a-really-long-workspace-name-for-pill-width-verification";
    let ws = root.join(name);
    std::fs::create_dir_all(&ws).expect("mkdir");
    std::fs::write(ws.join("doc.md"), "# Doc\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1400, 800)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("document", None, Some(ws.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    // 列表页点长名工作区行进入详情页(首行胶囊随选中工作区)。
    harness.click(Role::TreeItem, name);
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);

    let pill_right = |harness: &mut Harness<crate::app::App>, width: f32| -> f32 {
        harness.app.sidebar_width = width;
        harness.settle();
        let row = harness.get(Role::TreeItem, name).rect();
        // 胶囊高亮(选中底色)是行内第一段连续色带:从左缘 14 起扫,遇 ≥5px 连续背景即断,
        // 不把右侧小三角/工具区算进来。
        let snapshot = harness.snapshot();
        let scale = snapshot.width as f32 / 1400.;
        let y = ((row.y + row.h / 2.) * scale) as usize;
        let stride = snapshot.width as usize;
        let bg = snapshot.pixels[y * stride + (5. * scale) as usize] & 0x00ff_ffff;
        let mut right = 0f32;
        let mut gap = 0;
        for px in 14..(row.w as i32) {
            let at = (px as f32 * scale) as usize;
            if snapshot.pixels[y * stride + at] & 0x00ff_ffff != bg {
                right = px as f32;
                gap = 0;
            } else {
                gap += 1;
                if gap >= 5 {
                    break;
                }
            }
        }
        right
    };

    let wide = pill_right(&mut harness, 800.);
    // 宽侧栏截图留档(tmp 自理):人工核对名字是否完整显示。
    let image = harness.snapshot();
    let rgba: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|&pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8, 0xff])
        .collect();
    let _ = std::fs::create_dir_all("../../tmp/shots");
    let _ = std::fs::write(
        "../../tmp/shots/pill-wide.png",
        cpui_render::png::encode(image.width, image.height, &rgba),
    );
    let tight = pill_right(&mut harness, 240.);
    // 宽侧栏:胶囊 = 固定件 + 全名实测宽,远小于上限(800 − 112 = 688),名字完整显示。
    assert!(
        wide < 500.,
        "wide sidebar shows the full name instead of clamping: pill right={wide}"
    );
    // 窄侧栏:胶囊顶到上限(240 − 112 = 128 → 高亮右缘 ≈ 142),名字截断。
    assert!(
        tight >= 135.,
        "tight sidebar clamps the pill at the toolbar limit: pill right={tight}"
    );
    std::fs::remove_dir_all(&root).ok();
}
