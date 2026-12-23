//! 菜单面板图标颜色（standards/07 §6）：默认浅灰，悬停到前景色（菜单面板 = 右键菜单 / 三点 /
//! 顶栏「更多」）。取「更多」菜单项图标区域的最深像素与面板底色的对比度，悬停后显著变大。

mod common;

use cpui::Rect;
use cpui_test::Role;

fn pixel(snapshot: &cpui_render::Snapshot, width: f32, x: f32, y: f32) -> u32 {
    let scale = snapshot.width as f32 / width;
    let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
    snapshot.pixels[at] & 0x00ff_ffff
}

fn lum(rgb: u32) -> i32 {
    let (r, g, b) = ((rgb >> 16) & 0xff, (rgb >> 8) & 0xff, rgb & 0xff);
    ((r * 3 + g * 6 + b) / 10) as i32
}

/// 菜单项图标盒（外框 18，左内边距 8）内像素与面板底色的最大亮度差（亮暗主题通用）。
fn icon_contrast(snapshot: &cpui_render::Snapshot, width: f32, row: Rect) -> i32 {
    let bg = lum(pixel(snapshot, width, row.x - 2., row.y + row.h / 2.));
    let top = row.y + (row.h - 18.) / 2.;
    let mut contrast = 0;
    for y in (top.ceil() as i32)..((top + 18.) as i32) {
        for x in ((row.x + 8.) as i32)..((row.x + 26.) as i32) {
            let diff = (lum(pixel(snapshot, width, x as f32, y as f32)) - bg).abs();
            contrast = contrast.max(diff);
        }
    }
    contrast
}

#[test]
fn menu_icons_are_ink_for_contrast() {
    let width = 1300.;
    for dark in [false, true] {
        let tag = if dark {
            "menu-icons-dark"
        } else {
            "menu-icons-light"
        };
        let (fixture, doc) = common::workspace(tag);
        let mut harness = common::open(
            "document",
            Some(doc),
            Some(fixture.root.clone()),
            dark,
            (1300, 820),
        );
        // 顶栏「更多」图标按钮（官方 aria 名）。
        harness.click(Role::Button, common::label("menu-more"));
        harness.settle();
        let label = common::label("menu-open-file");
        let row = harness.get(Role::MenuItem, label).rect();
        // 官方菜单项图标始终用前景墨色（无 muted→ink 的 hover 变色）。
        let contrast = icon_contrast(harness.snapshot(), width, row);
        assert!(
            contrast >= 30,
            "dark={dark}: menu icon should keep ink contrast: {contrast}"
        );
        harness.move_to((row.x + row.w / 2., row.y + row.h / 2.));
        harness.settle();
        let after = icon_contrast(harness.snapshot(), width, row);
        assert!(
            after >= 30,
            "dark={dark}: hovered menu icon keeps ink contrast: {after}"
        );
    }
}
