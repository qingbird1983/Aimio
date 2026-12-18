//! 顶栏左侧动作（Q-157）：添加文件夹入口只在资料库分组行尾 `+`；
//! 顶栏左上只留侧栏开关（文档页、侧栏展开或收起都不再出现添加文件夹图标）。
//! 另锁顶栏底部分界线口径：源码 / 分栏有发丝线，预览没有。

mod common;

use cpui::Shortcut;
use cpui_test::Role;

/// 顶栏左侧按钮数（左上固定动作在 x<100 内；右侧布局/翻译/窗控不在统计内）。
fn left_top_buttons(harness: &cpui_test::Harness<impl cpui::App>) -> usize {
    harness
        .all(Role::Button)
        .into_iter()
        .filter(|button| button.rect().y < 48. && button.rect().x < 100.)
        .count()
}

#[test]
fn document_top_bar_keeps_only_the_sidebar_toggle_with_sidebar_open_or_hidden() {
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
        1,
        "document page top bar must only keep the sidebar toggle"
    );

    // 收起侧栏：顶栏仍只有侧栏开关，不再冒出添加文件夹图标。
    harness.shortcut(Shortcut::command(']'));
    harness.settle();
    assert_eq!(
        left_top_buttons(&harness),
        1,
        "collapsed-sidebar top bar must only keep the sidebar toggle"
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
    let (x, y) = (640.0, 48.0);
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
