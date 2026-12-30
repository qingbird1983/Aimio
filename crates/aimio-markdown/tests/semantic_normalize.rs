//! Phase-12 M1：L1 语义归一与等价写法矩阵（02 §3/§4）。
//!
//! 约定：等价断言比较整个 `SemanticBlock`（不含原文范围/BlockId/语法来源），
//! 即「不同写法 → 相同语义节点/属性」。

use aimio_markdown::document::callout::{CalloutFold, CalloutKind};
use aimio_markdown::document::{import, meta::doc_meta};
use aimio_markdown::semantic::image::*;
use aimio_markdown::semantic::*;

fn norm(source: &str) -> SemanticDoc {
    let doc = import(source).expect("import");
    let meta = doc_meta(&doc);
    normalize(&doc, &meta)
}

fn visible(source: &str) -> Vec<SemanticBlock> {
    norm(source)
        .blocks
        .into_iter()
        .filter(|block| !matches!(block.family, BlockFamily::Definition { .. }))
        .collect()
}

fn single(source: &str) -> SemanticBlock {
    let mut blocks = visible(source);
    assert_eq!(
        blocks.len(),
        1,
        "expected exactly 1 visible block for {source:?}, got {blocks:#?}"
    );
    blocks.remove(0)
}

fn paragraph_inlines(source: &str) -> Vec<InlineNode> {
    let block = single(source);
    assert_eq!(
        block.family,
        BlockFamily::Paragraph,
        "expected paragraph for {source:?}"
    );
    block.inlines
}

fn styled(text: &str, style: TextStyle) -> InlineNode {
    InlineNode::Text {
        text: text.to_owned(),
        style,
    }
}

fn plain(text: &str) -> InlineNode {
    styled(text, TextStyle::default())
}

fn bold_style() -> TextStyle {
    TextStyle {
        bold: true,
        ..TextStyle::default()
    }
}

fn paragraph_block(inlines: Vec<InlineNode>, align: Option<Align>) -> Vec<SemanticBlock> {
    vec![SemanticBlock {
        family: BlockFamily::Paragraph,
        align,
        inlines,
        children: Vec::new(),
    }]
}

fn link(url: &str, title: Option<&str>, children: Vec<InlineNode>) -> InlineNode {
    InlineNode::Link {
        target: LinkTarget::Url {
            url: url.to_owned(),
            title: title.map(str::to_owned),
        },
        children,
        anchor: None,
        raw_html: false,
    }
}

// ---------- 行内文本样式 ----------

#[test]
fn bold_spellings_normalize_to_same_node() {
    let expected = paragraph_block(vec![styled("x", bold_style())], None);
    for source in ["**x**", "__x__", "<strong>x</strong>", "<b>x</b>"] {
        assert_eq!(visible(source), expected, "source: {source}");
    }
}

#[test]
fn italic_spellings_normalize_to_same_node() {
    let italic = TextStyle {
        italic: true,
        ..TextStyle::default()
    };
    let expected = paragraph_block(vec![styled("x", italic)], None);
    for source in ["*x*", "_x_", "<em>x</em>", "<i>x</i>"] {
        assert_eq!(visible(source), expected, "source: {source}");
    }
}

#[test]
fn delete_spellings_normalize_to_same_node() {
    let delete = TextStyle {
        delete: true,
        ..TextStyle::default()
    };
    let expected = paragraph_block(vec![styled("x", delete)], None);
    for source in ["~~x~~", "<del>x</del>", "<s>x</s>", "<strike>x</strike>"] {
        assert_eq!(visible(source), expected, "source: {source}");
    }
}

#[test]
fn highlight_spellings_normalize_to_same_node() {
    let highlight = TextStyle {
        highlight: true,
        ..TextStyle::default()
    };
    let expected = paragraph_block(vec![styled("x", highlight)], None);
    for source in ["==x==", "<mark>x</mark>"] {
        assert_eq!(visible(source), expected, "source: {source}");
    }
}

#[test]
fn inline_code_and_kbd_sub_sup_normalize() {
    let expected = paragraph_block(vec![InlineNode::InlineCode { text: "x".into() }], None);
    for source in ["`x`", "<code>x</code>", "<samp>x</samp>", "<tt>x</tt>"] {
        assert_eq!(visible(source), expected, "source: {source}");
    }
    assert_eq!(
        paragraph_inlines("<kbd>x</kbd>"),
        vec![InlineNode::Kbd {
            children: vec![plain("x")]
        }]
    );
    // 行内 `<sub>/<sup>` 在导入期归一为 sub/sup 样式位（与方言 `~x~`/`^x^` 同路；
    // HTML 块内解析仍走 Sub/Sup 容器节点，两路在 L2 合流）。
    let sub_style = TextStyle {
        sub: true,
        ..TextStyle::default()
    };
    assert_eq!(
        paragraph_inlines("<sub>x</sub>"),
        vec![styled("x", sub_style)]
    );
    assert_eq!(paragraph_inlines("<sub>x</sub>"), paragraph_inlines("~x~"));
    let sup_style = TextStyle {
        sup: true,
        ..TextStyle::default()
    };
    assert_eq!(
        paragraph_inlines("<sup>x</sup>"),
        vec![styled("x", sup_style)]
    );
    assert_eq!(paragraph_inlines("<sup>x</sup>"), paragraph_inlines("^x^"));
}

// ---------- 链接 ----------

#[test]
fn link_spellings_normalize_to_same_node() {
    let url = "https://example.com";
    let expected = paragraph_block(vec![link(url, None, vec![plain("t")])], None);
    for source in [
        "[t](https://example.com)".to_owned(),
        "[t][ref]\n\n[ref]: https://example.com".to_owned(),
        format!("<a href=\"{url}\">t</a>"),
    ] {
        assert_eq!(visible(&source), expected, "source: {source}");
    }
}

#[test]
fn link_title_is_preserved_for_inline_and_html_forms() {
    let expected = paragraph_block(
        vec![link("https://example.com", Some("标题"), vec![plain("t")])],
        None,
    );
    assert_eq!(visible("[t](https://example.com \"标题\")"), expected);
    assert_eq!(
        visible("<a href=\"https://example.com\" title=\"标题\">t</a>"),
        expected
    );
}

#[test]
fn autolink_spellings_normalize_to_same_node() {
    let url = "https://example.com";
    let expected = paragraph_block(vec![link(url, None, vec![plain(url)])], None);
    for source in [
        format!("<{url}>"),
        format!("[{url}]({url})"),
        format!("<a href=\"{url}\">{url}</a>"),
        url.to_owned(),
    ] {
        assert_eq!(visible(&source), expected, "source: {source}");
    }
}

// ---------- 图片（02 §3/§4 等价写法与分类） ----------

fn remote_image(url: &str, alt: &str, presentation: ImagePresentation) -> ImageNode {
    ImageNode {
        alt: alt.to_owned(),
        title: None,
        source: url.to_owned(),
        origin: ImageOrigin::Remote,
        format: ImageFormat::Bitmap,
        link: None,
        presentation,
        sizing: ImageSizing::Natural,
        state: MediaState::Pending,
    }
}

fn image_block(image: ImageNode) -> Vec<SemanticBlock> {
    vec![SemanticBlock {
        family: BlockFamily::ImageBlock(image),
        align: None,
        inlines: Vec::new(),
        children: Vec::new(),
    }]
}

#[test]
fn block_image_spellings_normalize_to_same_semantic() {
    let url = "https://example.com/a.png";
    let expected = image_block(remote_image(url, "alt", ImagePresentation::Block));
    let sources = [
        "![alt](https://example.com/a.png)".to_owned(),
        "![alt][ref]\n\n[ref]: https://example.com/a.png".to_owned(),
        format!("<img src=\"{url}\" alt=\"alt\">"),
        format!(
            "<picture><source media=\"(prefers-color-scheme: dark)\" srcset=\"https://example.com/dark.png\"><img src=\"{url}\" alt=\"alt\"></picture>"
        ),
        format!("<div><img src=\"{url}\" alt=\"alt\"></div>"),
    ];
    for source in sources {
        assert_eq!(visible(&source), expected, "source: {source}");
    }
}

#[test]
fn linked_image_spellings_normalize_to_same_semantic() {
    let url = "https://example.com/a.png";
    let target = "https://example.com/go";
    let mut image = remote_image(url, "alt", ImagePresentation::Block);
    image.link = Some(LinkTarget::Url {
        url: target.to_owned(),
        title: None,
    });
    let expected = image_block(image);
    let sources = [
        format!("[![alt]({url})]({target})"),
        format!("<a href=\"{target}\"><img src=\"{url}\" alt=\"alt\"></a>"),
        format!("<div><a href=\"{target}\"><img src=\"{url}\" alt=\"alt\"></a></div>"),
    ];
    for source in sources {
        assert_eq!(visible(&source), expected, "source: {source}");
    }
}

#[test]
fn image_title_and_inline_context_are_preserved() {
    let url = "https://example.com/a.png";
    let mut titled = remote_image(url, "alt", ImagePresentation::Block);
    titled.title = Some("标题".to_owned());
    let expected = image_block(titled);
    for source in [
        "![alt](https://example.com/a.png \"标题\")".to_owned(),
        format!("<img src=\"{url}\" alt=\"alt\" title=\"标题\">"),
    ] {
        assert_eq!(visible(&source), expected, "source: {source}");
    }

    let inline = remote_image(url, "a", ImagePresentation::Inline);
    let expected_inline = paragraph_block(
        vec![plain("前 "), InlineNode::Image(inline), plain(" 后")],
        None,
    );
    for source in [
        "前 ![a](https://example.com/a.png) 后".to_owned(),
        format!("前 <img src=\"{url}\" alt=\"a\"> 后"),
    ] {
        assert_eq!(visible(&source), expected_inline, "source: {source}");
    }
}

#[test]
fn consecutive_inline_images_derive_badge_chain_presentation() {
    let source_md = "[![a](https://example.com/a.png)](https://example.com/l1) [![b](https://example.com/b.svg)](https://example.com/l2)";
    let source_html = "<a href=\"https://example.com/l1\"><img src=\"https://example.com/a.png\" alt=\"a\"></a> <a href=\"https://example.com/l2\"><img src=\"https://example.com/b.svg\" alt=\"b\"></a>";
    let md = visible(source_md);
    let html = visible(source_html);
    assert_eq!(md, html);
    let block = single(source_md);
    let images: Vec<&ImageNode> = block
        .inlines
        .iter()
        .filter_map(|node| match node {
            InlineNode::Image(image) => Some(image),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 2);
    assert!(
        images
            .iter()
            .all(|image| image.presentation == ImagePresentation::BadgeChain)
    );
    assert_eq!(
        images[0].link,
        Some(LinkTarget::Url {
            url: "https://example.com/l1".into(),
            title: None
        })
    );
    assert_eq!(images[1].format, ImageFormat::Svg);
}

#[test]
fn missing_image_reference_is_unresolved_slot() {
    // 未定义引用在 CommonMark 里退化为字面文本；此处直接构造模型层图片引用（表格/程序化导入同路径）。
    use aimio_markdown::document::BlockKind;
    let mut doc = import("![alt](x.png)").expect("import");
    doc.blocks[0].kind = BlockKind::Image {
        source: "![alt][missing]".into(),
    };
    let meta = doc_meta(&doc);
    let semantic = normalize(&doc, &meta);
    let BlockFamily::ImageBlock(image) = &semantic.blocks[0].family else {
        panic!("expected image block: {semantic:#?}");
    };
    assert_eq!(image.state, MediaState::UnresolvedRef);
    assert_eq!(image.origin, ImageOrigin::Unresolved);
    assert_eq!(image.alt, "alt");
}

#[test]
fn empty_image_source_is_missing_slot() {
    let block = single("![alt]()");
    let BlockFamily::ImageBlock(image) = block.family else {
        panic!("expected image block: {block:#?}");
    };
    assert_eq!(image.state, MediaState::Missing);
    assert_eq!(image.origin, ImageOrigin::Unresolved);
}

#[test]
fn html_table_cell_image_is_table_cell_presentation_with_width() {
    let html = "<table><thead><tr><th>A</th><th align=\"right\">B</th></tr></thead><tbody><tr><td>1</td><td><img src=\"https://example.com/a.png\" alt=\"a\" width=\"40\"></td></tr></tbody></table>";
    let block = single(html);
    let BlockFamily::Table(data) = block.family else {
        panic!("expected table: {block:#?}");
    };
    assert_eq!(data.rows.len(), 2);
    assert!(data.rows[0].header);
    assert!(!data.rows[1].header);
    assert_eq!(data.rows[0].cells[0].inlines, vec![plain("A")]);
    assert_eq!(data.rows[0].cells[1].align, Some(Align::Right));
    let InlineNode::Image(image) = &data.rows[1].cells[1].inlines[0] else {
        panic!("expected cell image: {:#?}", data.rows[1].cells[1].inlines);
    };
    assert_eq!(image.presentation, ImagePresentation::TableCell);
    assert_eq!(image.sizing, ImageSizing::Px(40.0));
    assert_eq!(image.origin, ImageOrigin::Remote);
}

// ---------- 换行与对齐 ----------

#[test]
fn hard_break_spellings_normalize_to_same_node() {
    let expected = paragraph_block(
        vec![plain("a"), InlineNode::Break { hard: true }, plain("b")],
        None,
    );
    for source in ["a  \nb", "a\\\nb", "a<br>b", "a<br/>b"] {
        assert_eq!(visible(source), expected, "source: {source:?}");
    }
    assert_eq!(
        visible("<br>"),
        paragraph_block(vec![InlineNode::Break { hard: true }], None)
    );
}

#[test]
fn html_align_spellings_normalize_to_same_align() {
    let expected = paragraph_block(vec![plain("居中")], Some(Align::Center));
    for source in [
        "<div align=\"center\">居中</div>",
        "<center>居中</center>",
        "<p style=\"text-align: center\">居中</p>",
        "<div style=\"text-align:center\">居中</div>",
        "<div align=\"center\">\n\n居中\n\n</div>",
    ] {
        assert_eq!(visible(source), expected, "source: {source}");
    }
    assert_eq!(visible("居中"), paragraph_block(vec![plain("居中")], None));
}

// ---------- 行内 HTML 颜色（research 44·C2） ----------

#[test]
fn html_span_style_color_becomes_text_style_color() {
    let inlines = paragraph_inlines(r#"<span style="color:#ff8800">橙色</span>"#);
    let InlineNode::Text { style, .. } = &inlines[0] else {
        panic!("expected text node: {inlines:#?}");
    };
    assert_eq!(style.color, Some(0xff8800));
    // Markdown 侧不产出颜色：普通文本节点无色。
    let InlineNode::Text { style, .. } = plain("橙色") else {
        panic!("expected text node");
    };
    assert_eq!(style.color, None);
}

// ---------- 块族 ----------

#[test]
fn heading_spellings_normalize_to_same_node() {
    let expected = vec![SemanticBlock {
        family: BlockFamily::Heading { level: 1 },
        align: None,
        inlines: vec![plain("标题")],
        children: Vec::new(),
    }];
    for source in ["# 标题", "<h1>标题</h1>"] {
        assert_eq!(visible(source), expected, "source: {source}");
    }
}

#[test]
fn code_math_lists_callout_frontmatter_footnotes_map_to_semantic_families() {
    let code = single("```rust\nfn main() {}\n```");
    assert_eq!(
        code.family,
        BlockFamily::CodeBlock {
            lang: Some("rust".into()),
            source: "fn main() {}".into()
        }
    );
    let mermaid = single("```mermaid\ngraph TD\nA-->B\n```");
    assert_eq!(
        mermaid.family,
        BlockFamily::Diagram {
            kind: DiagramKind::Mermaid,
            source: "graph TD\nA-->B".into()
        }
    );
    assert_eq!(
        paragraph_inlines("$x^2$"),
        vec![InlineNode::Math { tex: "x^2".into() }]
    );

    let list = single("- [x] 完成\n- [ ] 待办");
    assert_eq!(
        list.family,
        BlockFamily::List {
            ordered: false,
            start: None
        }
    );
    assert_eq!(list.children.len(), 2);
    assert_eq!(
        list.children[0].family,
        BlockFamily::ListItem {
            checked: Some(true)
        }
    );
    assert_eq!(list.children[0].children[0].inlines, vec![plain("完成")]);
    assert_eq!(
        list.children[1].family,
        BlockFamily::ListItem {
            checked: Some(false)
        }
    );

    let callout = single("> [!NOTE] 标题\n> 正文");
    assert_eq!(
        callout.family,
        BlockFamily::Callout {
            kind: CalloutKind::Note,
            title: Some("标题".into()),
            fold: CalloutFold::None,
        }
    );
    assert_eq!(callout.children.len(), 1);
    assert_eq!(callout.children[0].inlines, vec![plain("正文")]);

    // 折叠标记（Obsidian 方言，research 44·B1）：`-`/`+` 从标题剥离并归一。
    let collapsed = single("> [!TIP]-\n> 折叠正文");
    assert_eq!(
        collapsed.family,
        BlockFamily::Callout {
            kind: CalloutKind::Tip,
            title: None,
            fold: CalloutFold::Collapsed,
        }
    );
    let expanded = single("> [!WARNING]+ 顺手展开\n> 正文");
    assert_eq!(
        expanded.family,
        BlockFamily::Callout {
            kind: CalloutKind::Warning,
            title: Some("顺手展开".into()),
            fold: CalloutFold::Expanded,
        }
    );

    let blocks = visible("---\ntitle: T\n---\n\n正文");
    assert!(
        matches!(&blocks[0].family, BlockFamily::Frontmatter { raw } if raw.contains("title: T"))
    );
    assert_eq!(blocks[1].inlines, vec![plain("正文")]);

    let blocks = visible("正文[^1]\n\n[^1]: 注");
    assert_eq!(blocks[0].inlines.len(), 2);
    assert!(matches!(
        &blocks[0].inlines[1],
        InlineNode::FootnoteRef {
            identifier,
            number: Some(1),
            ..
        } if identifier == "1"
    ));
    let BlockFamily::FootnoteDef {
        identifier, number, ..
    } = &blocks[1].family
    else {
        panic!("expected footnote def: {blocks:#?}");
    };
    assert_eq!(identifier, "1");
    assert_eq!(*number, Some(1));
}

#[test]
fn gfm_table_normalizes_to_unified_table_semantic() {
    let block = single("| A | B |\n| :--- | ---: |\n| 1 | 2 |");
    let BlockFamily::Table(data) = block.family else {
        panic!("expected table: {block:#?}");
    };
    assert_eq!(data.rows.len(), 2);
    assert!(data.rows[0].header);
    assert!(!data.rows[1].header);
    assert_eq!(data.rows[0].cells[0].inlines, vec![plain("A")]);
    assert_eq!(data.rows[0].cells[0].align, Some(Align::Left));
    assert_eq!(data.rows[0].cells[1].align, Some(Align::Right));
    assert_eq!(data.rows[1].cells[0].inlines, vec![plain("1")]);
}

#[test]
fn thematic_break_spellings_normalize_to_same_node() {
    assert_eq!(visible("---"), visible("<hr>"));
    assert_eq!(single("---").family, BlockFamily::ThematicBreak);
}

#[test]
fn unknown_tags_and_scripts_do_not_leak_markup_into_semantics() {
    assert_eq!(
        paragraph_inlines("前<unknown>文</unknown>后"),
        vec![plain("前文后")]
    );
    let blocks = visible("<div><script>alert(1)</script>正文</div>");
    assert_eq!(blocks, paragraph_block(vec![plain("正文")], None));
}
