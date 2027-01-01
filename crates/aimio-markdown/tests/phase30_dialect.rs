//! Phase-30 M1：L1 行内笔记方言归一（WikiLink / Obsidian 图片嵌入 / 行内标签）。
//!
//! 只断言语义节点与显示文字/源映射；工作区解析（M2）、渲染样式与交互（M3/M4）另行覆盖。

use aimio_markdown::document::{import, meta::doc_meta};
use aimio_markdown::semantic::source::InlineSource;
use aimio_markdown::semantic::*;

fn norm(source: &str) -> SemanticDoc {
    let doc = import(source).expect("import");
    let meta = doc_meta(&doc);
    normalize(&doc, &meta)
}

fn paragraph_inlines(source: &str) -> Vec<InlineNode> {
    let mut doc = norm(source);
    assert_eq!(doc.blocks.len(), 1, "expected 1 block for {source:?}");
    let block = doc.blocks.remove(0);
    assert_eq!(block.family, BlockFamily::Paragraph, "for {source:?}");
    block.inlines
}

fn wiki_of(node: &InlineNode) -> Option<(&str, Option<&str>, Option<&str>)> {
    match node {
        InlineNode::WikiLink {
            target,
            alias,
            anchor,
        } => Some((target.as_str(), alias.as_deref(), anchor.as_deref())),
        _ => None,
    }
}

#[test]
fn wikilink_spellings_normalize_to_wikilink_nodes() {
    let nodes = paragraph_inlines("见 [[指南]]、[[指南|别名]]、[[指南#安装]]、[[#本章]]。");
    let links: Vec<_> = nodes.iter().filter_map(wiki_of).collect();
    assert_eq!(
        links,
        vec![
            ("指南", None, None),
            ("指南", Some("别名"), None),
            ("指南", None, Some("安装")),
            ("", None, Some("本章")),
        ]
    );
    assert_eq!(wiki_link_label("指南", None, None), "指南");
    assert_eq!(wiki_link_label("指南", Some("别名"), None), "别名");
    assert_eq!(wiki_link_label("指南", None, Some("安装")), "指南");
    assert_eq!(wiki_link_label("", None, Some("本章")), "本章");
}

#[test]
fn wikilink_display_text_maps_back_to_model_offset() {
    let source = "前缀 [[指南|别名]] 后缀";
    let doc = import(source).expect("import");
    let meta = doc_meta(&doc);
    let groups = normalize_layout(&doc, &meta, false);
    let inlines = &groups[0].blocks[0].inlines;
    let wiki = inlines
        .iter()
        .find(|inline| matches!(inline.node, InlineNode::WikiLink { .. }))
        .expect("wikilink sourced inline");
    let model = &doc.blocks[0].text.text;
    let alias_offset = model.find("别名").expect("alias in model text");
    match &wiki.source {
        InlineSource::Text(pieces) => {
            assert_eq!(pieces.len(), 1);
            assert_eq!(pieces[0].len, "别名".len());
            assert_eq!(pieces[0].offset, Some(alias_offset));
        }
        other => panic!("unexpected wikilink source: {other:?}"),
    }
}

#[test]
fn obsidian_image_embed_normalizes_to_image_with_px_width() {
    let nodes = paragraph_inlines("前 ![[pic.png|300]] 与 ![[pic.png]] 后。");
    let images: Vec<_> = nodes
        .iter()
        .filter_map(|node| match node {
            InlineNode::Image(image) => Some(image),
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 2, "{nodes:#?}");
    assert_eq!(images[0].source, "pic.png");
    assert_eq!(images[0].sizing, ImageSizing::Px(300.0));
    assert_eq!(images[0].alt, "pic.png");
    assert_eq!(images[1].sizing, ImageSizing::Natural);
}

#[test]
fn non_image_embed_stays_literal_without_wikilink() {
    let nodes = paragraph_inlines("![[README]] 与 ![[pic.png|300x200]]");
    assert!(
        nodes
            .iter()
            .all(|node| !matches!(node, InlineNode::WikiLink { .. } | InlineNode::Image(_))),
        "{nodes:#?}"
    );
    let text: String = nodes
        .iter()
        .filter_map(|node| match node {
            InlineNode::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(text.contains("![[README]]"));
    assert!(text.contains("![[pic.png|300x200]]"));
}

#[test]
fn inline_tags_get_tag_style_and_keep_boundaries() {
    let nodes = paragraph_inlines("#标签/子 与 #2026-Q4 与 foo#bar 与 (url#a) 与 `#code`");
    let tags: Vec<&str> = nodes
        .iter()
        .filter_map(|node| match node {
            InlineNode::Text { text, style } if style.tag => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(tags, vec!["#标签/子", "#2026-Q4"]);
    let text: String = nodes
        .iter()
        .filter_map(|node| match node {
            InlineNode::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(text.contains("foo#bar"));
    assert!(text.contains("(url#a)"));
    // 行内代码不识别为标签（仍是 InlineCode）。
    assert!(nodes.iter().any(|node| matches!(
        node,
        InlineNode::InlineCode { text } if text == "#code"
    )));
}

#[test]
fn standalone_toc_paragraph_normalizes_to_table_of_contents() {
    let doc = norm("前文\n\n[TOC]\n\n## 标题\n\n[toc]\n\n段落 [TOC] 结束\n\n**[TOC]**");
    let families: Vec<&BlockFamily> = doc.blocks.iter().map(|block| &block.family).collect();
    assert!(matches!(families[1], BlockFamily::TableOfContents));
    assert!(matches!(families[3], BlockFamily::TableOfContents));
    // 行内出现与粗体包裹不算独占 `[TOC]` 段落。
    assert!(matches!(families[4], BlockFamily::Paragraph));
    assert!(matches!(families[5], BlockFamily::Paragraph));
    let source = import("[TOC]").expect("import");
    let meta = doc_meta(&source);
    let groups = normalize_layout(&source, &meta, false);
    assert!(matches!(
        groups[0].blocks[0].family,
        LayoutFamily::TableOfContents
    ));
}

#[test]
fn marker_reveal_ranges_cover_note_dialect_constructs() {
    use aimio_markdown::document::DocPos;
    use aimio_markdown::query;

    let markdown = "前缀 [[指南|别名]] 与 #标签 与 ![[pic.png|300]] 尾\n";
    let doc = import(markdown).expect("import");
    let source = doc.export().to_owned();
    let start = doc.editable_leaves()[0].0.clone();
    let text = doc.text_at(&start).expect("text").text.clone();
    let reveal = |needle: &str| -> Vec<String> {
        let at = text.find(needle).expect("needle");
        let caret = DocPos {
            offset: start.offset + at,
            ..start.clone()
        };
        query::marker_reveal_ranges(&doc, &caret)
            .into_iter()
            .map(|range| source[range].to_owned())
            .collect()
    };
    assert!(reveal("[[指南|别名]]").contains(&"[[指南|别名]]".to_owned()));
    assert!(reveal("#标签").contains(&"#标签".to_owned()));
    assert!(reveal("![[pic.png|300]]").contains(&"![[pic.png|300]]".to_owned()));
}

#[test]
fn heading_and_plain_text_do_not_become_tags() {
    let doc = norm("# 标题\n\n正文里#中间 词不算标签。");
    let heading = &doc.blocks[0];
    assert_eq!(heading.family, BlockFamily::Heading { level: 1 });
    let paragraph = &doc.blocks[1];
    assert!(
        paragraph.inlines.iter().all(|node| !matches!(
            node,
            InlineNode::Text { style, .. } if style.tag
        )),
        "{:#?}",
        paragraph.inlines
    );
}
