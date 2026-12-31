//! `DisplayKey` 对显示选项、共享 `SourceDisplay` 与瞬态 reveal 的区分测试。

use aimio_markdown::typeset::{MarkerTransient, SourceDisplay};

use super::display_key;
use super::types::{DisplayOptions, MarkVisibility};

fn style() -> crate::preview::document_theme::ReadingStyle {
    crate::preview::document_theme::ReadingStyle::new(false, 16, 1.625)
}

fn key(
    style: &crate::preview::document_theme::ReadingStyle,
    options: DisplayOptions,
    display: &SourceDisplay,
    transient: &MarkerTransient,
) -> super::DisplayKey {
    display_key(800.0, style, options, display, transient)
}

#[test]
fn display_options_and_shared_state_change_layout_key() {
    let style = style();
    let empty = (SourceDisplay::EMPTY, MarkerTransient::EMPTY);
    let hidden = key(&style, DisplayOptions::default(), &empty.0, &empty.1);
    let shown = key(
        &style,
        DisplayOptions {
            mark_visibility: MarkVisibility::Shown,
            editing: false,
            ..DisplayOptions::default()
        },
        &empty.0,
        &empty.1,
    );
    let editing = key(
        &style,
        DisplayOptions {
            mark_visibility: MarkVisibility::Hidden,
            editing: true,
            ..DisplayOptions::default()
        },
        &empty.0,
        &empty.1,
    );
    let expanded = SourceDisplay {
        expanded: Some(1),
        ..Default::default()
    };
    let reveal = 0..2;
    let transient = MarkerTransient {
        reveal_ranges: vec![reveal],
    };
    let with_display = key(&style, DisplayOptions::default(), &expanded, &empty.1);
    let with_transient = key(&style, DisplayOptions::default(), &empty.0, &transient);
    assert_ne!(hidden, shown);
    assert_ne!(hidden, editing);
    assert_ne!(hidden, with_display);
    assert_ne!(hidden, with_transient);
    assert_ne!(with_display, with_transient);
}
