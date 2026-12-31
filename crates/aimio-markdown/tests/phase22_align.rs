//! Phase-22 对齐口径：无显式 HTML align 时，段落图片流（徽标行）、HTML 徽标行与独占图片块跟随
//! 文档默认对齐（左）；仅显式 `<p align="center">` / `<div align="center">` 继承时才居中
//! （gpui-kit README 徽标左对齐 vs ArcMD README 居中，均按 GitHub 语义）。

use aimio_markdown::document::import;
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec};
use aimio_markdown::scene::Color;
use aimio_markdown::typeset::{
    DisplayOptions, Item, LaidDoc, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle,
    SourceDisplay, UiState,
};

mod common;

use common::MockTextWide as MockText;

const DATA_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

struct SmallCodec;

impl RasterCodec for SmallCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(60, 30, vec![255u8; 60 * 30 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

fn layout_with(markdown: &str, editing: bool) -> LaidDoc {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let codec = SmallCodec;
    let doc = import(markdown).expect("import");
    let env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &codec,
        localizer: &KeyLocalizer,
        width: 400.0,
        options: DisplayOptions {
            editing,
            ..DisplayOptions::default()
        },
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    LayoutCache::default().layout(&doc, &env, None, &UiState::default())
}

fn layout(markdown: &str) -> LaidDoc {
    layout_with(markdown, false)
}

fn image_x(laid: &LaidDoc, alt: &str) -> f32 {
    laid.blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .find_map(|item| match item {
            Item::Image {
                rect, alt: label, ..
            } if label == alt => Some(rect.x),
            _ => None,
        })
        .unwrap_or_else(|| panic!("image `{alt}`"))
}

#[test]
fn unlabeled_document_badge_rows_and_images_align_left() {
    let markdown = format!(
        "[English](./README.md) | [简体中文](./README.zh-CN.md)\n\n\
[![Build]({DATA_PNG})](https://ci.example) [![Docs]({DATA_PNG})](https://docs.example)\n\n\
[![Listed on Awesome MyGo]({DATA_PNG})](https://awesomemygo.dev/apps/arcmd)\n\n\
<a href=\"https://a.example\"><img src=\"{DATA_PNG}\" alt=\"HtmlA\"></a>\n\
<a href=\"https://b.example\"><img src=\"{DATA_PNG}\" alt=\"HtmlB\"></a>\n"
    );
    let laid = layout(&markdown);
    // 无 align 的 gpui-kit 式文档：段落徽标行/单徽标独占段/HTML 徽标行都左对齐（不再默认居中）。
    // 两图行首图 x=0，次图紧随 60 + 8 间距 = 68（居中时首图会是 136）。
    for alt in ["Build", "HtmlA"] {
        assert!(
            image_x(&laid, alt).abs() < 1.0,
            "`{alt}` starts at left edge: x={}",
            image_x(&laid, alt)
        );
    }
    for alt in ["Docs", "HtmlB"] {
        assert!(
            (image_x(&laid, alt) - 68.0).abs() < 1.0,
            "`{alt}` follows the first badge at 68: x={}",
            image_x(&laid, alt)
        );
    }
    let listed = image_x(&laid, "Listed on Awesome MyGo");
    assert!(
        listed.abs() < 1.0,
        "exclusive badge follows left alignment: x={listed}"
    );
}

#[test]
fn explicit_center_inheritance_centers_badges() {
    let markdown = format!(
        "<div align=\"center\">\n\n\
[![Build]({DATA_PNG})](https://ci.example) [![Docs]({DATA_PNG})](https://docs.example)\n\n\
[![Listed on Awesome MyGo]({DATA_PNG})](https://awesomemygo.dev/apps/arcmd)\n\n\
<a href=\"https://a.example\"><img src=\"{DATA_PNG}\" alt=\"HtmlA\"></a>\n\
<a href=\"https://b.example\"><img src=\"{DATA_PNG}\" alt=\"HtmlB\"></a>\n\n\
</div>\n\n\
Tail [after](https://after.example)\n"
    );
    let laid = layout(&markdown);
    // 两张 60 宽徽标 + 8 间距：row_w = 128 → (400 - 128) / 2 = 136。
    let build = image_x(&laid, "Build");
    assert!(
        (build - 136.0).abs() < 1.0,
        "explicit center badge row: x={build}"
    );
    let listed = image_x(&laid, "Listed on Awesome MyGo");
    assert!(
        (listed - 170.0).abs() < 1.0,
        "explicit center exclusive badge: x={listed}"
    );
    let html_a = image_x(&laid, "HtmlA");
    assert!(
        (html_a - 136.0).abs() < 1.0,
        "explicit center HTML badges: x={html_a}"
    );
}

#[test]
fn centered_html_block_stays_centered_without_leaking_to_following_markdown() {
    let markdown = format!(
        "<p align=\"center\">\n  \
<img src=\"{DATA_PNG}\" width=\"60\" alt=\"GPUI Kit logo\" />\n  <br>\n  <strong>GPUI Kit</strong>\n\
</p>\n\n\
[![Build]({DATA_PNG})](https://ci.example) [![Docs]({DATA_PNG})](https://docs.example)\n"
    );
    let laid = layout(&markdown);
    let logo = image_x(&laid, "GPUI Kit logo");
    assert!(
        (logo - 170.0).abs() < 1.0,
        "`<p align=center>` logo stays centered: x={logo}"
    );
    let build = image_x(&laid, "Build");
    assert!(
        build.abs() < 1.0,
        "closed `<p align=center>` does not leak to following badges: x={build}"
    );
}

/// 统一基座守卫：无展开源码卡 / 无光标 / 无标记时，编辑态与阅读态逐块同高同顶（ADR-0017）。
#[test]
fn editing_and_reading_share_block_heights_for_baseline_blocks() {
    let markdown = format!(
        "Para one\n\n\
## Heading\n\n\
- item one\n- item two\n\n\
> quote line\n\n\
```rust\nfn main() {{}}\n```\n\n\
| a | b |\n| --- | --- |\n|   |   |\n| c |   |\n\n\
<div align=\"center\">centered</div>\n\n\
<p align=\"center\"><strong>Bold</strong></p>\n\n\
$$\nE = mc^2\n$$\n\n\
```mermaid\ngraph LR\nA --> B\n```\n\n\
<img src=\"{DATA_PNG}\" alt=\"HtmlImg\">\n\n\
![Alt]({DATA_PNG})\n\n\
[![Badge]({DATA_PNG})](https://e.com)\n\n\
> [!NOTE]\n> hi there\n\n\
- [ ] task a\n- [x] task b\n\n\
Footnote[^1].\n\n\
[^1]: note body\n\n\
Tail paragraph\n"
    );
    let read = layout_with(&markdown, false);
    let edit = layout_with(&markdown, true);
    assert_eq!(read.blocks.len(), edit.blocks.len());
    for (i, (r, e)) in read.blocks.iter().zip(edit.blocks.iter()).enumerate() {
        assert!(
            (r.height - e.height).abs() < 0.01,
            "block {i} height differs: read={} edit={}",
            r.height,
            e.height
        );
        assert!(
            (read.tops[i] - edit.tops[i]).abs() < 0.01,
            "block {i} top differs: read={} edit={}",
            read.tops[i],
            edit.tops[i]
        );
    }
    assert!(
        (read.total_height - edit.total_height).abs() < 0.01,
        "total height differs: read={} edit={}",
        read.total_height,
        edit.total_height
    );
}
