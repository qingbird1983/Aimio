//! Q-201-A 结构守卫：链接/Callout/代码语言三条编辑辅助面板必须走统一锚定输入浮层宿主，
//! 不得回退到占正文流的顶部条；宿主必须保留外点遮罩/Esc/翻上定位能力。

use std::fs;
use std::path::PathBuf;

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    let path = crate_root().join("src").join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

#[test]
fn anchored_editor_panels_use_shared_overlay_host() {
    for (rel, entry) in [
        ("richtext/links.rs", "anchor_overlay::show("),
        ("richtext/callout_bar.rs", "anchor_overlay::show_aligned("),
        ("richtext/lang_bar.rs", "anchor_overlay::show("),
    ] {
        let src = read(rel);
        assert!(
            src.contains(entry),
            "{rel} must render through the shared anchor_overlay host (`{entry}`)"
        );
        assert!(
            !src.contains("fn render_bar("),
            "{rel} must not keep an in-flow top bar renderer"
        );
    }
    let host = read("ui/anchor_overlay.rs");
    for needle in [
        "Place::Anchored",
        "Place::Fill",
        "take_key(Key::Escape)",
        "motion::fold",
    ] {
        assert!(
            host.contains(needle),
            "anchor_overlay host must keep `{needle}`"
        );
    }
    let richtext = read("richtext/mod.rs");
    let render = read("richtext/render.rs");
    for forbidden in [
        "links::render_bar(",
        "lang_bar::render_bar(",
        "callout_bar::render_bar(",
    ] {
        assert!(
            !richtext.contains(forbidden) && !render.contains(forbidden),
            "richtext render must not draw flow bars: `{forbidden}`"
        );
    }
    assert!(
        render.contains("panels::render("),
        "richtext/render.rs must render anchored panels after the canvas"
    );
}

#[test]
fn link_hover_hint_stays_off_while_an_anchor_panel_is_open() {
    let hint = read("richtext/hits.rs");
    for guard in [
        "app.rich_editor.link_edit.is_some()",
        "app.rich_editor.lang_edit.is_some()",
        "app.rich_editor.callout_edit.is_some()",
    ] {
        assert!(
            hint.contains(guard),
            "link hover hint must not overlay an open anchored panel: missing `{guard}`"
        );
    }
}
