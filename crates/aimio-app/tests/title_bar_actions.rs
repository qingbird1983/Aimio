//! 顶栏左侧动作（Q-157）：添加文件夹入口只在资料库分组行尾 `+`；
//! 左上固定按钮组 = 侧栏开关 / 回到主页 / 后退 / 前进，侧栏展开或收起都常显示。
//! 另锁顶栏底部分界线口径：源码 / 分栏有发丝线，预览没有。

mod common;

use cpui::Shortcut;
use cpui_test::Role;

/// 顶栏左侧按钮数（左上固定动作在 x<160 内；右侧布局/翻译/窗控不在统计内）。
fn left_top_buttons(harness: &cpui_test::Harness<impl cpui::App>) -> usize {
    harness
        .all(Role::Button)
        .into_iter()
        .filter(|button| button.rect().y < 44. && button.rect().x < 160.)
        .count()
}

#[test]
fn document_top_bar_keeps_the_nav_buttons_with_sidebar_open_or_hidden() {
    let (fixture, doc) = common::with_doc("topbar-doc", "# A\n\nbody\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    assert_eq!(
        left_top_buttons(&harness),
        4,
        "document page top bar keeps the four fixed left buttons"
    );

    // 收起侧栏：左上按钮组仍全部显示。
    harness.shortcut(Shortcut::command(']'));
    harness.settle();
    assert_eq!(
        left_top_buttons(&harness),
        4,
        "collapsed-sidebar top bar keeps the four fixed left buttons"
    );
}

/// 左上四按钮同盒 32×32、间距 4（icon-system §2），悬停前景 6% 叠加在侧栏底上可见。
#[test]
fn left_nav_buttons_share_32_box_gap_4_and_show_hover_fill() {
    let (fixture, doc) = common::with_doc("topbar-hover", "# A\n\nbody\n");
    let mut harness = common::open(
        "document",
        Some(doc),
        Some(fixture.root.clone()),
        false,
        (1300, 820),
    );
    harness.settle();
    let labels = ["收起 / 展开侧栏 (Ctrl+])", "回到主页", "后退", "前进"];
    let rects: Vec<_> = labels
        .iter()
        .map(|name| harness.get(Role::Button, name).rect())
        .collect();
    assert_eq!(
        rects[0].x, 15.0,
        "toggle centers on the tree icon slot (Q-236)"
    );
    for pair in rects.windows(2) {
        assert_eq!(pair[0].w, 32.0, "uniform 32px icon box");
        assert_eq!(pair[1].w, 32.0, "uniform 32px icon box");
        assert_eq!(pair[0].h, 32.0);
        assert_eq!(pair[1].x - (pair[0].x + pair[0].w), 4.0, "gap is 4");
        assert_eq!(pair[0].y, pair[1].y, "buttons share one row");
    }
    let home = rects[1];
    let sample = (home.x + home.w / 2., home.y + 4.);
    let before = common::rgb_at(&harness, 1300.0, sample.0, sample.1);
    harness.move_to((home.x + home.w / 2., home.y + home.h / 2.));
    harness.settle();
    let after = common::rgb_at(&harness, 1300.0, sample.0, sample.1);
    assert_ne!(
        before, after,
        "hovering the home button must show a visible fill on the sidebar header"
    );
}

/// 源码 / 分栏页顶栏与页面之间有一根 1px 发丝分隔线；预览页不加。
#[test]
fn source_and_split_pages_have_a_hairline_under_the_top_bar() {
    let (fixture, doc) = common::with_doc("topbar-divider", "# A\n\nbody\n");
    let border = aimio_app::theme(false).border;
    let expected = (
        (border.r * 255.0 + 0.5) as u8,
        (border.g * 255.0 + 0.5) as u8,
        (border.b * 255.0 + 0.5) as u8,
    );
    let (x, y) = (640.0, 44.0); // hairline sits at the new BAR_HEIGHT (Q-236)
    for (page, has_divider) in [("editor", true), ("document", true), ("preview", false)] {
        let harness = common::open(
            page,
            Some(doc.clone()),
            Some(fixture.root.clone()),
            false,
            (1300, 820),
        );
        let got = common::rgb_at(&harness, 1300.0, x, y);
        if has_divider {
            assert_eq!(
                got, expected,
                "{page} layout should draw a hairline between top bar and page"
            );
        } else {
            assert_ne!(
                got, expected,
                "preview layout should not draw a top bar hairline"
            );
        }
    }
}
