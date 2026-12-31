//! 编辑显示态：`DisplayOptions.editing = true` 公式 / Mermaid / 独占图片默认折叠源码
//! （Phase-22），`SourceDisplay.expanded` 指向块时媒体下方展开源码卡；HTML 编辑态默认渲染外观、
//! 源码卡展开后显示原始 raw；frontmatter 展开编辑态为源码框。

use aimio_markdown::document::import;
use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec};
use aimio_markdown::scene::Color;
use aimio_markdown::typeset::{
    ActionKind, DisplayOptions, Item, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle,
    SourceDisplay, UiState,
};

mod common;

// 固定宽度测量（ASCII 0.6em、非 ASCII 1.2em）来自共享桩；本文件用固定 200×100
// 位图解码桩与特制 KeyLocalizer。
use common::MockTextWide as MockText;

const DATA_PNG: &str = "data:image/png;base64,iVBORw0KGgo=";

/// 固定 200×100 位图解码桩（PNG/JPEG/WebP 字节一律返回同尺寸 RGBA）。
struct SizedCodec;

impl RasterCodec for SizedCodec {
    fn decode(&self, _bytes: &[u8], _format: RasterFormat) -> Result<RasterImage, String> {
        RasterImage::from_rgba(200, 100, vec![255u8; 200 * 100 * 4])
            .ok_or_else(|| "size mismatch".to_owned())
    }
}

struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        match key {
            "richtext-image-remote" => "remote-image".to_owned(),
            "richtext-image-failed" => "failed-image".to_owned(),
            "preview-image-loading" => "loading".to_owned(),
            _ => format!("[{key}]"),
        }
    }
}

fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

fn env<'a>(
    style: &'a RenderStyle,
    codec: &'a dyn RasterCodec,
    width: f32,
    editing: bool,
) -> LayoutEnv<'a> {
    env_with(style, codec, width, editing, SourceDisplay::empty())
}

fn env_with<'a>(
    style: &'a RenderStyle,
    codec: &'a dyn RasterCodec,
    width: f32,
    editing: bool,
    display: &'a SourceDisplay,
) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        codec,
        localizer: &KeyLocalizer,
        width,
        options: DisplayOptions {
            editing,
            ..DisplayOptions::default()
        },
        display,
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    }
}

fn has_border(block: &aimio_markdown::typeset::LaidBlock) -> bool {
    block
        .items
        .iter()
        .any(|item| matches!(item, Item::Border { .. }))
}

fn text_items(block: &aimio_markdown::typeset::LaidBlock) -> Vec<&str> {
    block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn math_block_edit_shows_preview_and_unified_source_expansion() {
    let doc = import("$$\nE = mc^2\n$$\n").expect("import");
    let style = style();
    let codec = SizedCodec;
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &doc,
        &env(&style, &codec, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &doc,
        &env(&style, &codec, 400.0, true),
        None,
        &UiState::default(),
    );
    assert_eq!(read.blocks.len(), 1);
    assert_eq!(edit.blocks.len(), 1);
    let read_block = &read.blocks[0];
    let edit_block = &edit.blocks[0];

    // 阅读态：直接公式盒，无源码框。
    assert!(
        read_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Math { .. }))
    );
    assert!(!has_border(read_block));
    assert!(!read_block.text.contains("E = mc^2"));

    // 编辑态默认折叠：只有公式盒，无源码框、无源码文本，高度与阅读态一致。
    assert!(!has_border(edit_block));
    assert_eq!(edit_block.text, "");
    assert!(
        edit_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Math { .. }))
    );
    assert!((edit_block.height - read_block.height).abs() < 0.01);

    // 共享显示状态展开块级源码卡：公式预览照旧，下方追加统一源码卡（含整块源码）。
    let open = UiState::default();
    let math_display = SourceDisplay {
        expanded: Some(doc.blocks[0].id),
        ..Default::default()
    };
    let revealed = LayoutCache::default().layout(
        &doc,
        &env_with(&style, &codec, 400.0, true, &math_display),
        None,
        &open,
    );
    let revealed_block = &revealed.blocks[0];
    assert!(has_border(revealed_block));
    assert!(revealed_block.text.contains("E = mc^2"));
    assert!(revealed_block.source_card.is_some());
    assert!(revealed_block.height > read_block.height);
    let math_x = revealed_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Math { x, .. } => Some(*x),
            _ => None,
        })
        .expect("math preview");
    assert!(math_x >= 0.0);

    // 渲染失败：错误行 + 源码回退卡常显（不折叠、无公式盒）。
    let bad_doc = import("$$\n\\unknowncmd{x}\n$$\n").expect("import");
    let fallback = LayoutCache::default().layout(
        &bad_doc,
        &env(&style, &SizedCodec, 400.0, true),
        None,
        &UiState::default(),
    );
    let block = &fallback.blocks[0];
    assert!(
        !block
            .items
            .iter()
            .any(|item| matches!(item, Item::Math { .. }))
    );
    let fallback_card_h = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Fill { rect, .. } => Some(rect.height),
            _ => None,
        })
        .expect("fallback source card");
    assert!(fallback_card_h > 0.0);
    assert_eq!(block.text, "\\unknowncmd{x}");
}

#[test]
fn image_stays_preview_and_html_frontmatter_sources_in_editing() {
    let style = style();
    let codec = SizedCodec;

    // 图片：编辑态与阅读态同一图片块（不再显示源码框/隐藏成源码）。
    let image_md = format!("![Alt text]({DATA_PNG})\n");
    let image_doc = import(&image_md).expect("import");
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &image_doc,
        &env(&style, &codec, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &image_doc,
        &env(&style, &codec, 400.0, true),
        None,
        &UiState::default(),
    );
    let edit_block = &edit.blocks[0];
    assert!(!has_border(edit_block));
    assert!(
        edit_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Image { .. }))
    );
    assert!(
        !text_items(edit_block)
            .iter()
            .any(|text| text.contains("![Alt text]"))
    );
    // 编辑态独占图片与阅读态同排 alt 题注（不在编辑页藏掉预览页已有的内容）。
    assert!((edit_block.height - read.blocks[0].height).abs() < 0.5);
    assert!(text_items(edit_block).contains(&"Alt text"));

    // 远程图片在编辑态同样走远程占位（不渲染成源码框）。
    let remote = import("![Remote logo](https://example.com/logo.png)\n").expect("import");
    let remote_edit = LayoutCache::default().layout(
        &remote,
        &env(&style, &codec, 400.0, true),
        None,
        &UiState::default(),
    );
    assert!(
        !remote_edit.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Image { .. }))
    );
    assert!(remote_edit.blocks[0].items.iter().any(|item| matches!(
        item,
        Item::A11yImage { label, .. } if label == "Remote logo"
    )));
    assert!(!has_border(&remote_edit.blocks[0]));

    // HTML（M2b/Phase-22）：阅读与编辑默认都渲染展开外观；编辑态源码卡默认折叠，
    // 展开后显示原始 raw（纯文本 HTML 的源码卡可点击编辑）。
    let html_doc = import("<p>Hello <b>World</b></p>\n").expect("import");
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &html_doc,
        &env(&style, &codec, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &html_doc,
        &env(&style, &codec, 400.0, true),
        None,
        &UiState::default(),
    );
    let read_block = &read.blocks[0];
    assert!(read_block.text.contains("Hello World"));
    assert!(!read_block.text.contains("<p>"));
    assert!(!has_border(read_block));
    let edit_block = &edit.blocks[0];
    assert!(edit_block.text.contains("Hello World"));
    assert!(
        !edit_block.text.contains("<p>"),
        "raw stays folded by default"
    );
    assert!(!has_border(edit_block));
    let open = UiState::default();
    let html_display = SourceDisplay {
        expanded: Some(html_doc.blocks[0].id),
        ..Default::default()
    };
    let opened = cache.layout(
        &html_doc,
        &env_with(&style, &codec, 400.0, true, &html_display),
        None,
        &open,
    );
    let opened_block = &opened.blocks[0];
    assert!(opened_block.text.contains("<p>Hello <b>World</b></p>"));
    assert!(has_border(opened_block));

    // frontmatter：折叠编辑态保持阅读摘要行；展开编辑态为可编辑源码框（阅读态展开仍是键值卡）。
    let fm_doc = import("---\ntitle: Hello\ntags: [a]\n---\n\nbody\n").expect("import");
    let fm_id = fm_doc.blocks[0].id;
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &fm_doc,
        &env(&style, &codec, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &fm_doc,
        &env(&style, &codec, 400.0, true),
        None,
        &UiState::default(),
    );
    assert_eq!(edit.blocks[0].text, read.blocks[0].text);
    assert!(!has_border(&edit.blocks[0]));
    assert!(text_items(&edit.blocks[0]).contains(&"title: Hello"));

    let open = UiState::default();
    let fm_display = SourceDisplay {
        expanded: Some(fm_id),
        ..Default::default()
    };
    let edit_open = LayoutCache::default().layout(
        &fm_doc,
        &env_with(&style, &codec, 400.0, true, &fm_display),
        None,
        &open,
    );
    assert!(
        edit_open.blocks[0].text.contains("title: Hello"),
        "expanded frontmatter uses the shared source card"
    );
    assert!(has_border(&edit_open.blocks[0]));
    let read_open = LayoutCache::default().layout(
        &fm_doc,
        &env_with(&style, &codec, 400.0, false, &fm_display),
        None,
        &open,
    );
    assert!(
        read_open.blocks[0].text.contains("title: Hello"),
        "preview shares the same expanded source card geometry"
    );
    assert_eq!(read_open.blocks[0].height, edit_open.blocks[0].height);
    assert_eq!(read_open.blocks[0].text, edit_open.blocks[0].text);
}

#[test]
fn mermaid_code_block_edit_shows_card_and_preview() {
    let source = "graph TD\nA-->B";
    let doc = import(&format!("```mermaid\n{source}\n```\n")).expect("import");
    let style = style();
    let codec = SizedCodec;
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &doc,
        &env(&style, &codec, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &doc,
        &env(&style, &codec, 400.0, true),
        None,
        &UiState::default(),
    );

    // 阅读态：统一 Mermaid 代码家族卡片（图表 + 卡片外框/顶栏）。
    let read_block = &read.blocks[0];
    assert!(
        read_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(
        read_block
            .items
            .iter()
            .any(|item| matches!(item, Item::FillCorners { .. }))
    );
    assert!(
        read_block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::CodeFold)
    );

    // 编辑态默认折叠源码：图表卡片直接显示，无源码卡、无源码文本，高度与阅读态一致。
    let edit_block = &edit.blocks[0];
    assert_eq!(edit_block.text, "");
    assert!(
        edit_block
            .items
            .iter()
            .any(|item| matches!(item, Item::FillCorners { .. }))
    );
    assert!(
        edit_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!((edit_block.height - read_block.height).abs() < 0.01);
    assert!(
        edit_block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::CodeZoom)
    );
    assert!(
        edit_block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
    );

    // 展开态：图表卡片保持在上，统一块级源码卡独立排在下方（整块源码含围栏）。
    let open = UiState::default();
    let mermaid_display = SourceDisplay {
        expanded: Some(doc.blocks[0].id),
        ..Default::default()
    };
    let revealed = LayoutCache::default().layout(
        &doc,
        &env_with(&style, &SizedCodec, 400.0, true, &mermaid_display),
        None,
        &open,
    );
    let revealed_block = &revealed.blocks[0];
    let map = revealed_block
        .source_card
        .as_ref()
        .expect("unified block source card");
    assert!(
        revealed_block.text[map.text_range.clone()].contains(source),
        "unified source card shows the whole Mermaid block source: {:?}",
        revealed_block.text
    );
    assert!(
        revealed_block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::CodeLanguage && chrome.text == "Mermaid"),
        "card header keeps the Mermaid language name"
    );
    let (diagram_y, diagram_h) = revealed_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mermaid { y, vector, .. } => Some((*y, vector.height)),
            _ => None,
        })
        .expect("mermaid preview");
    assert!(diagram_y > 0.0);
    let source_top = revealed_block
        .lines
        .iter()
        .filter(|line| line.source_card)
        .map(|line| line.top)
        .fold(f32::INFINITY, f32::min);
    assert!(
        source_top > diagram_y + diagram_h,
        "source card sits below diagram"
    );
    let borders: Vec<(f32, f32, aimio_markdown::scene::Color)> = revealed_block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Border { rect, color, .. } => Some((rect.y, rect.height, *color)),
            _ => None,
        })
        .collect();
    assert!(
        borders.len() >= 2,
        "diagram card and unified source card keep separate borders"
    );
    assert!(borders.iter().any(|(y, _, _)| y.abs() < 0.01));
    assert!(
        borders.iter().any(|(y, h, c)| *y > diagram_y + diagram_h
            || (*y >= diagram_y + diagram_h && *h > 1.0 && *c == style.colors.code_border)),
        "source card border sits below the diagram"
    );
    assert!(revealed_block.height > read_block.height);

    // 失败：错误行 + 源码回退卡常显，无图表盒（核心拒绝非法图表源码）。
    let bad_mermaid = import("```mermaid\nnot a diagram\n```\n").expect("import");
    let failed = LayoutCache::default().layout(
        &bad_mermaid,
        &env(&style, &SizedCodec, 400.0, true),
        None,
        &UiState::default(),
    );
    let block = &failed.blocks[0];
    assert!(
        !block
            .items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(
        text_items(block).iter().any(|text| text.starts_with("⚠ ")),
        "error line shown: {:?}",
        text_items(block)
    );
    assert!(
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::Fill { .. }))
    );
    assert!(block.text.contains("not a diagram"));
}

#[test]
fn editable_scope_and_basic_caret_navigation() {
    use aimio_markdown::document::{BlockKind, DocPos, DocSelection, PlacePath};
    use aimio_markdown::query::caret;

    let markdown = "# Title\n\nFirst line.\n\nSecond **para**.\n\n```rust\ncode here\n```\n\nThird para.\n\n> quote\n\n> [!NOTE]\n> note body\n\n$$\nE = mc^2\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n![Alt](pic.png)\n\n<p><img src=\"pic.png\"></p>\n";
    let doc = import(markdown).expect("import");
    let style = style();
    let codec = SizedCodec;
    let laid = LayoutCache::default().layout(
        &doc,
        &env(&style, &codec, 400.0, true),
        None,
        &UiState::default(),
    );
    let para = |needle: &str| {
        doc.blocks
            .iter()
            .find(|block| {
                matches!(block.kind, BlockKind::Paragraph) && block.text.text.contains(needle)
            })
            .expect("paragraph")
    };
    let first = para("First line");
    let second = para("Second");
    let third = para("Third");
    let at = |block: &aimio_markdown::document::Block, offset: usize| DocPos {
        block: block.id,
        path: PlacePath::Text,
        offset,
    };
    assert!(caret::editable_pos(&doc, &at(first, 0)));
    assert!(caret::editable_pos(&doc, &at(second, 0)));

    let heading = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Heading { .. }))
        .expect("heading");
    assert!(caret::editable_pos(&doc, &at(heading, 0)));

    let code = doc
        .blocks
        .iter()
        .find(|block| {
            matches!(block.kind, BlockKind::CodeBlock { .. })
                && block.text.text.contains("code here")
        })
        .expect("rust code block");
    // 普通代码块与表格单元格开放编辑；Phase-22 D2 起独占图片源码也可编辑（源码卡）。
    assert!(caret::editable_pos(&doc, &at(code, 0)));
    let table = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Table { .. }))
        .expect("table");
    assert!(caret::editable_pos(
        &doc,
        &DocPos {
            block: table.id,
            path: PlacePath::Cell(0),
            offset: 0,
        }
    ));
    let image = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Image { .. }))
        .expect("image");
    assert!(caret::editable_pos(&doc, &at(image, 0)));
    let math = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::MathBlock { .. }))
        .expect("math");
    assert!(caret::editable_pos(&doc, &at(math, 0)));
    let mermaid = doc
        .blocks
        .iter()
        .find(|block| {
            matches!(&block.kind, BlockKind::CodeBlock { lang } if lang.as_deref() == Some("mermaid"))
        })
        .expect("mermaid");
    assert!(caret::editable_pos(&doc, &at(mermaid, 0)));

    let quote = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Blockquote { callout: None }))
        .expect("quote");
    let quote_path = PlacePath::Child(0, Box::new(PlacePath::Text));
    assert!(caret::editable_pos(
        &doc,
        &DocPos {
            block: quote.id,
            path: quote_path,
            offset: 0,
        }
    ));
    let callout = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Blockquote { callout: Some(_) }))
        .expect("callout");
    let callout_path = PlacePath::Child(0, Box::new(PlacePath::Text));
    // M2b：callout 正文子段开放编辑（头部面板另行编辑类型/标题）。
    assert!(caret::editable_pos(
        &doc,
        &DocPos {
            block: callout.id,
            path: callout_path,
            offset: 0,
        }
    ));

    // 基础导航：右移一字符；第二段末尾右移进入可编辑代码块，代码块末尾右移到第三段开头。
    let one = caret::move_horizontal(&laid, &doc, &at(first, 0), true).expect("right");
    assert_eq!((one.block, one.offset), (first.id, 1));
    let second_end = at(second, second.text.text.len());
    let into_code =
        caret::move_horizontal(&laid, &doc, &second_end, true).expect("enter code block");
    assert_eq!((into_code.block, into_code.offset), (code.id, 0));
    let code_end = at(code, code.text.text.len());
    let after_code =
        caret::move_horizontal(&laid, &doc, &code_end, true).expect("leave code block");
    assert_eq!((after_code.block, after_code.offset), (third.id, 0));

    let end = caret::move_line_edge(&laid, &doc, &at(second, 0), true).expect("end");
    assert_eq!((end.block, end.offset), (second.id, second.text.text.len()));
    let home = caret::move_line_edge(&laid, &doc, &second_end, false).expect("home");
    assert_eq!((home.block, home.offset), (second.id, 0));

    let (down, _) =
        caret::move_vertical(&laid, &doc, &MockText, &at(first, 0), true, None).expect("down");
    assert_eq!((down.block, down.offset), (second.id, 0));
    let (up, _) =
        caret::move_vertical(&laid, &doc, &MockText, &at(second, 0), false, None).expect("up");
    assert_eq!((up.block, up.offset), (first.id, 0));

    // 选区范围：同段可编辑；跨代码块可编辑；跨含图 HTML 块也可编辑（编辑页全局不锁只读，源码卡均可编辑）。
    let inside = DocSelection::new(at(second, 0), at(second, 3));
    assert!(caret::editable_selection(&doc, &inside));
    let crossing = DocSelection::new(at(second, 0), at(third, 0));
    assert!(caret::editable_selection(&doc, &crossing));
    let html_img = doc
        .blocks
        .iter()
        .find(|block| matches!(&block.kind, BlockKind::HtmlBlock { raw } if raw.contains("<img")))
        .expect("html image block");
    let spanning = DocSelection::new(at(second, 0), at(html_img, 0));
    assert!(caret::editable_selection(&doc, &spanning));
}
