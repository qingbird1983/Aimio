//! 侧栏导航行统一标准（standards/07 §6）：主侧栏树行、底部设置入口、设置页返回
//! 与设置页左导航行的文字起点、高亮范围（左右 14 / 内高 28）与颜色（亮暗同口径）一致。

mod common;

use cpui_test::{Harness, Role, Setup};

fn pixel(snapshot: &cpui_render::Snapshot, width: f32, x: f32, y: f32) -> u32 {
    let scale = snapshot.width as f32 / width;
    let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
    snapshot.pixels[at] & 0x00ff_ffff
}

/// 在 `y` 这一行上找非底色的水平范围（x0, x1，右开）。
fn horizontal_span(snapshot: &cpui_render::Snapshot, width: f32, y: f32, bg: u32) -> (f32, f32) {
    // 扫到 278 为止：279 起是侧栏右缘发丝线 / 主区，不参与高亮范围。
    let xs: Vec<f32> = (0..279)
        .map(|x| x as f32)
        .filter(|&x| pixel(snapshot, width, x, y) != bg)
        .collect();
    (
        *xs.first().expect("horizontal highlight span"),
        xs.last().copied().expect("horizontal highlight span") + 1.,
    )
}

/// 在 `x` 这一列上找非底色的垂直范围（y0, y1，右开）；只扫中心上下 15px（不碰到相邻行）。
fn vertical_span(
    snapshot: &cpui_render::Snapshot,
    width: f32,
    x: f32,
    center: f32,
    bg: u32,
) -> (f32, f32) {
    let ys: Vec<f32> = ((center - 15.) as i32..=(center + 15.) as i32)
        .map(|y| y as f32)
        .filter(|&y| pixel(snapshot, width, x, y) != bg)
        .collect();
    (
        *ys.first().expect("vertical highlight span"),
        ys.last().copied().expect("vertical highlight span") + 1.,
    )
}

#[test]
fn sidebar_rows_footer_and_back_follow_settings_nav_standard() {
    let width = 1100.;
    for dark in [false, true] {
        let tag = if dark {
            "rail-std-dark"
        } else {
            "rail-std-light"
        };
        let (fixture, doc) = common::workspace(tag);

        // 文档页：主侧栏选中行 + 底部设置入口。
        let mut rail = common::open(
            "document",
            Some(doc),
            Some(fixture.root.clone()),
            dark,
            (1100, 760),
        );
        // 文件树在工作区详情侧栏：点工作区名进详情，再点文档行选中它。
        let root_name = fixture
            .root
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        rail.click(Role::TreeItem, &root_name);
        rail.settle();
        rail.click(Role::TreeItem, "a.md");
        rail.settle();
        let selected = rail.get(Role::TreeItem, "a.md").rect();
        let settings_label = common::label("workspace-settings");
        let footer = rail.get(Role::Link, settings_label).rect();

        // 设置页：选中导航项（通用）+ 未选中导航项（外观）+ 左下返回入口。
        let mut settings = common::open("settings", None, None, dark, (1100, 760));
        let current = settings
            .get(Role::Link, common::label("settings-general"))
            .rect();
        let other = settings
            .get(Role::Link, common::label("settings-appearance"))
            .rect();
        let back = settings
            .get(Role::Link, common::label("settings-back"))
            .rect();

        // 链接盒是高亮整行：左缘 14；主侧栏内容宽 279、设置页 rail 宽 280。
        assert_eq!(footer.x, 14., "dark={dark}: footer row left");
        assert_eq!(footer.w, 251., "dark={dark}: footer row width");
        assert_eq!(back.x, 14., "dark={dark}: back row left");
        assert_eq!(back.w, 252., "dark={dark}: back row width");

        // 设置页左导航项的高亮盒:左缘 14、宽 252,高 28(与主侧栏同标准;
        // 主侧栏内容宽 = 280 - 1px 右缘发丝线,所以高亮右缘比设置页早 1px)。
        assert_eq!(current.x, 14., "dark={dark}: nav item left");
        assert_eq!(current.w, 252., "dark={dark}: nav item width");

        // 选中行：主侧栏文档行与设置页当前导航项同底色、同高亮范围。
        let rail_snapshot = rail.snapshot();
        let rail_y = selected.y + selected.h / 2.;
        let bg = pixel(rail_snapshot, width, 13., rail_y);
        let rail_sel = horizontal_span(rail_snapshot, width, rail_y, bg);
        assert_eq!(
            rail_sel,
            (14., selected.w - 14.),
            "dark={dark}: rail selected highlight inset"
        );
        assert_ne!(
            pixel(rail_snapshot, width, 15., rail_y),
            bg,
            "dark={dark}: rail selected row is filled"
        );

        let settings_snapshot = settings.snapshot();
        let current_y = current.y + current.h / 2.;
        let current_bg = pixel(settings_snapshot, width, 13., current_y);
        let current_span = horizontal_span(settings_snapshot, width, current_y, current_bg);
        assert_eq!(
            current_span,
            (current.x, current.x + current.w),
            "dark={dark}: nav selected highlight inset"
        );
        let current_fill = pixel(settings_snapshot, width, 15., current_y);
        assert_ne!(
            current_fill, current_bg,
            "dark={dark}: nav selected item is filled"
        );
        assert_eq!(
            pixel(rail_snapshot, width, 15., rail_y),
            current_fill,
            "dark={dark}: rail selected fill equals nav selected fill"
        );
        let current_v = vertical_span(settings_snapshot, width, 41., current_y, current_bg);
        assert_eq!(
            current_v.1 - current_v.0,
            28.,
            "dark={dark}: nav highlight height"
        );

        // 悬停：底部设置入口、设置页返回与未选中导航项同底色。
        let footer_center = (footer.x + footer.w / 2., footer.y + footer.h / 2.);
        rail.move_to(footer_center);
        rail.settle();
        let rail_snapshot = rail.snapshot();
        let footer_y = footer.y + footer.h / 2.;
        let footer_bg = pixel(rail_snapshot, width, 13., footer_y);
        let footer_span = horizontal_span(rail_snapshot, width, footer_y, footer_bg);
        assert_eq!(
            footer_span, rail_sel,
            "dark={dark}: footer hover highlight inset"
        );
        let footer_v = vertical_span(rail_snapshot, width, 41., footer_y, footer_bg);
        assert_eq!(
            footer_v.1 - footer_v.0,
            28.,
            "dark={dark}: footer highlight height"
        );
        let footer_fill = pixel(rail_snapshot, width, footer.x + 4., footer_y);
        assert_ne!(
            footer_fill, footer_bg,
            "dark={dark}: footer row lights up on hover"
        );

        let other_center = (other.x + other.w / 2., other.y + other.h / 2.);
        settings.move_to(other_center);
        settings.settle();
        let snapshot = settings.snapshot();
        let other_y = other.y + other.h / 2.;
        let other_bg = pixel(snapshot, width, 13., other_y);
        // Link 是整行盒(x=14);取图标槽与文字之间空隙(14+8+18+1)避开图标和字形。
        let other_fill = pixel(snapshot, width, other.x + 27., other_y);
        assert_eq!(
            other_fill, footer_fill,
            "dark={dark}: footer hover fill equals nav item hover fill"
        );
        let other_span = horizontal_span(snapshot, width, other_y, other_bg);
        assert_eq!(
            other_span, current_span,
            "dark={dark}: nav hover highlight width equals selected width"
        );
        let other_v = vertical_span(snapshot, width, 41., other_y, other_bg);
        assert_eq!(
            other_v.1 - other_v.0,
            28.,
            "dark={dark}: nav hover highlight height"
        );

        let back_center = (back.x + back.w / 2., back.y + back.h / 2.);
        settings.move_to(back_center);
        settings.settle();
        let snapshot = settings.snapshot();
        let back_y = back.y + back.h / 2.;
        let back_bg = pixel(snapshot, width, 13., back_y);
        let back_span = horizontal_span(snapshot, width, back_y, back_bg);
        assert_eq!(
            back_span, current_span,
            "dark={dark}: back hover highlight inset"
        );
        let back_fill = pixel(snapshot, width, back.x + 27., back_y);
        assert_eq!(
            back_fill, footer_fill,
            "dark={dark}: back hover fill equals footer hover fill"
        );
        let back_v = vertical_span(snapshot, width, 41., back_y, back_bg);
        assert_eq!(
            back_v.1 - back_v.0,
            28.,
            "dark={dark}: back highlight height"
        );
    }
}

#[test]
fn settings_nav_rows_activate_by_keyboard() {
    let width = 1100.;
    let mut settings = common::open("settings", None, None, false, (1100, 760));
    let general_name = common::label("settings-general");
    let appearance_name = common::label("settings-appearance");
    let general = settings.get(Role::Link, general_name).rect();
    let appearance = settings.get(Role::Link, appearance_name).rect();

    settings.click_at((general.x + 20., general.y + general.h / 2.));
    settings.settle();
    settings.key(cpui::Key::Tab);
    settings.settle();
    let focused = settings.focused();
    assert_eq!(
        focused.as_ref().and_then(|element| element.name()),
        Some(appearance_name),
        "Tab moves focus to the next settings nav row"
    );

    let y = appearance.y + appearance.h / 2.;
    let interior_x = appearance.x + appearance.w - 20.;
    let bg_x = 5.;
    let before = settings.snapshot();
    assert_eq!(
        pixel(before, width, interior_x, y),
        pixel(before, width, bg_x, y),
        "the focused but unselected nav row has no fill"
    );
    settings.key(cpui::Key::Enter);
    settings.settle();
    let after = settings.snapshot();
    assert_ne!(
        pixel(after, width, interior_x, y),
        pixel(after, width, bg_x, y),
        "Enter activates the focused settings nav row"
    );
}

#[test]
fn settings_nav_highlight_glides_between_rows() {
    let width = 1100.;
    let mut settings = Harness::with(
        Setup::new()
            .motion(true)
            .size(1100, 760)
            .theme(aimio_app::theme(false)),
        aimio_app::offscreen("settings", None, None, false),
    );
    settings.ctx.set_keymap(aimio_app::default_keymap());
    common::wait_idle(&mut settings, common::WAIT_MS);
    let general_name = common::label("settings-general");
    let appearance_name = common::label("settings-appearance");
    let general = settings.get(Role::Link, general_name).rect();
    let appearance = settings.get(Role::Link, appearance_name).rect();

    settings.click_at((general.x + 20., general.y + general.h / 2.));
    settings.settle();
    settings.move_to((700., 700.));
    settings.key(cpui::Key::Tab);
    settings.settle();
    settings.key(cpui::Key::Enter);

    let bg_x = 5.;
    let general_x = general.x + general.w - 20.;
    let appearance_x = appearance.x + appearance.w - 20.;
    let general_y = general.y + general.h / 2.;
    let appearance_y = appearance.y + appearance.h / 2.;
    settings.advance(std::time::Duration::from_millis(60));
    let mid = settings.snapshot();
    let bg = pixel(mid, width, bg_x, general_y);
    assert_ne!(
        pixel(mid, width, general_x, general_y),
        bg,
        "the old row still carries the highlight while the block starts moving"
    );
    assert_eq!(
        pixel(mid, width, appearance_x, appearance_y),
        bg,
        "the highlight block has not landed on the new row yet"
    );

    settings.advance(std::time::Duration::from_millis(900));
    let end = settings.snapshot();
    let bg = pixel(end, width, bg_x, general_y);
    assert_ne!(
        pixel(end, width, appearance_x, appearance_y),
        bg,
        "the highlight block rests on the newly selected row"
    );
    assert_eq!(
        pixel(end, width, general_x, general_y),
        bg,
        "the old row is clear once the glide has settled"
    );
}
