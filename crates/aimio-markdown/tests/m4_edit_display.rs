//! Phase-12 M4d 编辑显示态：`DisplayOptions.editing = true` 公式与 Mermaid 保留
//! 「源码 + 渲染同显」；M2b 起 HTML 编辑态为源码框、frontmatter 展开编辑态为源码框；
//! 图片及其他块族与阅读态一比一一致。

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
    fn load_image(&self, request: &ImageRequest<'_>) -> Option<ImageAsset> {
        if request.url.starts_with("http://") || request.url.starts_with("https://") {
            return None;
        }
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
fn image_stays_preview_and_html_frontmatter_sources_in_editing() {
    let style = style();
    let media = MockMedia::default();

    // 图片：编辑态与阅读态同一图片块（不再显示源码框/隐藏成源码）。
    let image_doc = import("![Alt text](pic.png)\n").expect("import");
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &image_doc,
        &env(&style, &media, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &image_doc,
        &env(&style, &media, 400.0, true),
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
    assert!(!text_items(edit_block).contains(&"![Alt text](pic.png)"));
    assert!((edit_block.height - read.blocks[0].height).abs() < 0.01);

    // 远程图片在编辑态同样走远程占位（不渲染成源码框）。
    let remote = import("![Remote logo](https://example.com/logo.png)\n").expect("import");
    let remote_edit = LayoutCache::default().layout(
        &remote,
        &env(&style, &media, 400.0, true),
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

    // HTML（M2b）：阅读态渲染展开预览；编辑态显示可编辑源码框（保留原文，不展开子块）。
    let html_doc = import("<p>Hello <b>World</b></p>\n").expect("import");
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &html_doc,
        &env(&style, &media, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &html_doc,
        &env(&style, &media, 400.0, true),
        None,
        &UiState::default(),
    );
    let read_block = &read.blocks[0];
    assert!(read_block.text.contains("Hello World"));
    assert!(!read_block.text.contains("<p>"));
    assert!(!has_border(read_block));
    let edit_block = &edit.blocks[0];
    assert_eq!(edit_block.text, "<p>Hello <b>World</b></p>");
    assert!(has_border(edit_block));

    // frontmatter：折叠编辑态保持阅读摘要行；展开编辑态为可编辑源码框（阅读态展开仍是键值卡）。
    let fm_doc = import("---\ntitle: Hello\ntags: [a]\n---\n\nbody\n").expect("import");
    let fm_id = fm_doc.blocks[0].id;
    let mut cache = LayoutCache::default();
    let read = cache.layout(
        &fm_doc,
        &env(&style, &media, 400.0, false),
        None,
        &UiState::default(),
    );
    let edit = cache.layout(
        &fm_doc,
        &env(&style, &media, 400.0, true),
        None,
        &UiState::default(),
    );
    assert_eq!(edit.blocks[0].text, read.blocks[0].text);
    assert!(!has_border(&edit.blocks[0]));
    assert!(text_items(&edit.blocks[0]).contains(&"title: Hello"));

    let mut open = UiState::default();
    open.block_mut(fm_id).frontmatter_open = true;
    let edit_open =
        LayoutCache::default().layout(&fm_doc, &env(&style, &media, 400.0, true), None, &open);
    assert!(
        edit_open.blocks[0].text.contains("title: Hello"),
        "expanded editing frontmatter is an editable source box"
    );
    assert!(has_border(&edit_open.blocks[0]));
    let read_open =
        LayoutCache::default().layout(&fm_doc, &env(&style, &media, 400.0, false), None, &open);
    assert!(text_items(&read_open.blocks[0]).contains(&"title"));
    assert!(text_items(&read_open.blocks[0]).contains(&"Hello"));
    assert!(
        !read_open.blocks[0].text.contains("title: Hello"),
        "reading expanded frontmatter stays a key-value card"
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

#[test]
fn editable_scope_and_basic_caret_navigation() {
    use aimio_markdown::document::{BlockKind, DocPos, DocSelection, PlacePath};
    use aimio_markdown::query::caret;

    let markdown = "# Title\n\nFirst line.\n\nSecond **para**.\n\n```rust\ncode here\n```\n\nThird para.\n\n> quote\n\n> [!NOTE]\n> note body\n\n$$\nE = mc^2\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n![Alt](pic.png)\n";
    let doc = import(markdown).expect("import");
    let style = style();
    let media = MockMedia::default();
    let laid = LayoutCache::default().layout(
        &doc,
        &env(&style, &media, 400.0, true),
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
    // M2a：普通代码块与表格单元格开放编辑；图片/callout 仍只读（Q-177/Q-178）。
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
    assert!(!caret::editable_pos(&doc, &at(image, 0)));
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

    // 选区范围：同段可编辑；M2a 起跨代码块可编辑；跨只读图片拒绝。
    let inside = DocSelection::new(at(second, 0), at(second, 3));
    assert!(caret::editable_selection(&doc, &inside));
    let crossing = DocSelection::new(at(second, 0), at(third, 0));
    assert!(caret::editable_selection(&doc, &crossing));
    let readonly = DocSelection::new(at(second, 0), at(image, 0));
    assert!(!caret::editable_selection(&doc, &readonly));
}
