//! Phase-12 M4a 核心编辑显示态：`DisplayOptions.editing = true` 下源码框/预览/折叠态
//! （Math/HTML/Image/Frontmatter/Mermaid）由同一排版内核产出，阅读态路径不变。

use std::rc::Rc;

use aimio_markdown::document::import;
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaHandle, MediaProvider,
    TextEngine,
};
use aimio_markdown::scene::{Color, FontMetrics, FontSpec};
use aimio_markdown::typeset::{DisplayOptions, Item, LayoutCache, LayoutEnv, RenderStyle, UiState};

struct MockText;

impl TextEngine for MockText {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        let unit = font.size * 0.6;
        text.chars()
            .map(|ch| if ch.is_ascii() { unit } else { unit * 2.0 })
            .sum()
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        FontMetrics {
            ascent: font.size * 0.8,
            descent: font.size * 0.2,
            line_gap: 0.0,
            x_height: font.size * 0.5,
            cap_height: font.size * 0.7,
            cell: font.size * 0.6,
        }
    }
}

struct MockMedia {
    math: bool,
    loaded_image: bool,
    failed_image: bool,
    mermaid: bool,
}

impl Default for MockMedia {
    fn default() -> Self {
        Self {
            math: true,
            loaded_image: true,
            failed_image: false,
            mermaid: true,
        }
    }
}

impl MediaProvider for MockMedia {
    fn load_image(&self, _request: &ImageRequest<'_>) -> Option<ImageAsset> {
        self.loaded_image.then(|| ImageAsset {
            handle: MediaHandle::new(Rc::new(1u32)),
            width: 200.0,
            height: 100.0,
        })
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        self.failed_image.then(|| "decode failed".to_owned())
    }

    fn layout_math(
        &self,
        _source: &str,
        _display: bool,
        _size: f32,
        _color: Color,
    ) -> Option<MathAsset> {
        self.math.then(|| MathAsset {
            handle: MediaHandle::new(Rc::new(7u32)),
            width: 24.0,
            ascent: 12.0,
            descent: 4.0,
        })
    }

    fn layout_mermaid(
        &self,
        _source: &str,
        _width: f32,
        _background: Color,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        if self.mermaid {
            Ok(DiagramAsset {
                handle: MediaHandle::new(Rc::new(9u32)),
                width: 80.0,
                height: 40.0,
            })
        } else {
            Err("boom".to_owned())
        }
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
    media: &'a MockMedia,
    width: f32,
    editing: bool,
) -> LayoutEnv<'a> {
    LayoutEnv {
        style,
        text: &MockText,
        media,
        localizer: &KeyLocalizer,
        width,
        options: DisplayOptions {
            editing,
            ..DisplayOptions::default()
        },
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
fn math_block_edit_shows_source_box_and_preview() {
    let doc = import("$$\nE = mc^2\n$$\n").expect("import");
    let style = style();
    let media = MockMedia::default();
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &doc,
        &env(&style, &media, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &doc,
        &env(&style, &media, 400.0, true),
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

    // 编辑态：源码框（可定位模型文本）+ 下方公式预览。
    assert!(has_border(edit_block));
    assert_eq!(edit_block.text, "E = mc^2");
    let card_h = edit_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(rect.height),
            _ => None,
        })
        .expect("source box border");
    let (math_x, math_baseline) = edit_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Math { x, baseline_y, .. } => Some((*x, *baseline_y)),
            _ => None,
        })
        .expect("math preview");
    assert!(
        math_baseline > card_h,
        "formula preview sits below the source box"
    );
    assert!(math_x >= 0.0);
    assert!(edit_block.height > read_block.height);
    assert!(edit_block.spans.iter().any(|span| matches!(
        span.model,
        aimio_markdown::typeset::ModelMap::Consecutive(_)
    )));

    // 无公式结果时只有源码框（换媒体后端需清缓存：媒体状态不入块缓存键）。
    let no_math = MockMedia {
        math: false,
        ..MockMedia::default()
    };
    let only_box = LayoutCache::default().layout(
        &doc,
        &env(&style, &no_math, 400.0, true),
        None,
        &UiState::default(),
    );
    assert!(has_border(&only_box.blocks[0]));
    assert!(
        !only_box.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Math { .. }))
    );
    assert!((only_box.blocks[0].height - card_h).abs() < 0.01);
}

#[test]
fn html_block_edit_shows_source_box_and_plain_preview() {
    let raw = "<p>Hello <b>World</b></p>";
    let doc = import(&format!("{raw}\n")).expect("import");
    let style = style();
    let media = MockMedia::default();
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &doc,
        &env(&style, &media, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &doc,
        &env(&style, &media, 400.0, true),
        None,
        &UiState::default(),
    );
    assert_eq!(read.blocks.len(), 1);
    assert_eq!(edit.blocks.len(), 1);

    let read_block = &read.blocks[0];
    assert!(read_block.text.contains("Hello World"));
    assert!(!read_block.text.contains("<p>"));

    let edit_block = &edit.blocks[0];
    assert_eq!(
        edit_block.text, raw,
        "source box text maps to source offsets"
    );
    assert!(has_border(edit_block));
    let texts = text_items(edit_block);
    assert!(texts.contains(&raw));
    assert!(
        texts.contains(&"Hello World"),
        "plain preview text below source box: {texts:?}"
    );
    assert!(
        !edit_block.spans.iter().any(|span| matches!(
            &span.model,
            aimio_markdown::typeset::ModelMap::Consecutive(pos) if pos.offset > 0
        )),
        "preview text is decorative, not model text"
    );
}

#[test]
fn image_block_edit_shows_source_box_and_preview() {
    let source = "![Alt text](pic.png)";
    let doc = import(&format!("{source}\n")).expect("import");
    let style = style();
    let media = MockMedia::default();
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &doc,
        &env(&style, &media, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &doc,
        &env(&style, &media, 400.0, true),
        None,
        &UiState::default(),
    );

    let read_block = &read.blocks[0];
    assert!(
        read_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Image { .. }))
    );
    assert!(!has_border(read_block));

    let edit_block = &edit.blocks[0];
    assert_eq!(edit_block.text, source);
    assert!(has_border(edit_block));
    let card_h = edit_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(rect.height),
            _ => None,
        })
        .expect("source box border");
    let image = edit_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Image { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("image preview");
    assert!(image.y >= card_h, "image preview sits below source box");
    assert!((image.width - 200.0).abs() < 0.01);
    assert!((image.height - 100.0).abs() < 0.01);
    assert!(text_items(edit_block).contains(&"Alt text"));
}

#[test]
fn image_block_edit_remote_and_failed_use_placeholders() {
    let style = style();
    let mut cache = LayoutCache::default();

    let remote = import("![Remote logo](https://example.com/logo.png)\n").expect("import");
    let media = MockMedia::default();
    let edit = cache.layout(
        &remote,
        &env(&style, &media, 400.0, true),
        None,
        &UiState::default(),
    );
    let block = &edit.blocks[0];
    assert!(
        !block
            .items
            .iter()
            .any(|item| matches!(item, Item::Image { .. })),
        "remote image is not loaded in edit mode"
    );
    assert!(text_items(block).contains(&"remote-image"));
    assert!(block.items.iter().any(|item| matches!(
        item,
        Item::A11yImage { label, .. } if label == "Remote logo"
    )));

    let local = import("![Local](missing.png)\n").expect("import");
    let failed = MockMedia {
        loaded_image: false,
        failed_image: true,
        ..MockMedia::default()
    };
    let edit = LayoutCache::default().layout(
        &local,
        &env(&style, &failed, 400.0, true),
        None,
        &UiState::default(),
    );
    assert!(text_items(&edit.blocks[0]).contains(&"failed-image"));
}

#[test]
fn frontmatter_edit_summary_and_expanded_source_box() {
    let doc = import("---\ntitle: Hello\ntags: [a]\n---\n\nbody\n").expect("import");
    let style = style();
    let media = MockMedia::default();
    let mut cache = LayoutCache::default();
    let edit = cache.layout(
        &doc,
        &env(&style, &media, 400.0, true),
        None,
        &UiState::default(),
    );
    let collapsed = &edit.blocks[0];
    assert_eq!(collapsed.text, "title: Hello");
    assert!(
        !has_border(collapsed),
        "collapsed frontmatter is a summary row"
    );
    assert!(
        !collapsed
            .items
            .iter()
            .any(|item| matches!(item, Item::Action { .. }))
    );

    let mut ui = UiState::default();
    ui.block_mut(doc.blocks[0].id).frontmatter_open = true;
    let opened = cache.layout(&doc, &env(&style, &media, 400.0, true), None, &ui);
    let expanded = &opened.blocks[0];
    assert!(has_border(expanded), "expanded frontmatter is a source box");
    assert!(expanded.text.contains("title: Hello"));
    assert!(expanded.text.contains("tags"));
    assert!(expanded.items.iter().any(|item| matches!(
        item,
        Item::Icon {
            name: aimio_markdown::scene::IconName::ChevronUp,
            ..
        }
    )));

    // 阅读态仍走摘要 + 折叠按钮（不因编辑态而改变）。
    let read = cache.layout(
        &doc,
        &env(&style, &media, 400.0, false),
        None,
        &UiState::default(),
    );
    assert!(
        read.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Action { .. }))
    );
}

#[test]
fn mermaid_code_block_edit_shows_card_and_preview() {
    let source = "graph TD\nA-->B";
    let doc = import(&format!("```mermaid\n{source}\n```\n")).expect("import");
    let style = style();
    let media = MockMedia::default();
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &doc,
        &env(&style, &media, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &doc,
        &env(&style, &media, 400.0, true),
        None,
        &UiState::default(),
    );

    // 阅读态：直接图表块。
    let read_block = &read.blocks[0];
    assert!(
        read_block
            .items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(
        !read_block
            .items
            .iter()
            .any(|item| matches!(item, Item::FillCorners { .. }))
    );

    // 编辑态：代码卡（语言 pill Mermaid + 可定位源码）+ 下方图表预览。
    let edit_block = &edit.blocks[0];
    assert_eq!(edit_block.text, source);
    assert!(
        edit_block
            .items
            .iter()
            .any(|item| matches!(item, Item::FillCorners { .. }))
    );
    assert!(text_items(edit_block).contains(&"Mermaid"));
    let card_h = edit_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(rect.height),
            _ => None,
        })
        .expect("code card border");
    assert!(card_h > 0.0);
    let diagram_y = edit_block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mermaid { y, .. } => Some(*y),
            _ => None,
        })
        .expect("mermaid preview");
    assert!(diagram_y > 0.0);
    assert!(diagram_y >= card_h);
    assert!(edit_block.height > read_block.height);

    // 失败：代码卡 + 错误行，无图表盒（换媒体后端需清缓存）。
    let failing = MockMedia {
        mermaid: false,
        ..MockMedia::default()
    };
    let failed = LayoutCache::default().layout(
        &doc,
        &env(&style, &failing, 400.0, true),
        None,
        &UiState::default(),
    );
    let block = &failed.blocks[0];
    assert!(has_border(block));
    assert!(
        !block
            .items
            .iter()
            .any(|item| matches!(item, Item::Mermaid { .. }))
    );
    assert!(text_items(block).contains(&"⚠ boom"));
}
