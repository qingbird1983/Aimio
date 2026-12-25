//! Phase-22 链接标准：Markdown 文本链接与图片/徽标外层链接的识别与基础编辑。

use aimio_markdown::document::{
    DocPos, DocSelection, LinkContextMode, PlacePath, apply_link, export_markdown, import,
    link_context,
};
use aimio_markdown::scene::HitPayload;
use aimio_markdown::typeset::{Item, UiState};

mod common;

fn lay(doc: &aimio_markdown::document::RichDoc) -> aimio_markdown::typeset::LaidDoc {
    common::lay(doc, 700.0, true, &UiState::default())
}

fn text_links(laid: &aimio_markdown::typeset::LaidDoc) -> Vec<(String, String)> {
    laid.blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .filter_map(|item| match item {
            Item::Link { label, url, .. } => Some((label.clone(), url.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn arcmd_third_block_text_links_recognize_local_and_web_uniformly() {
    let markdown = "简体中文 · [English](README.en.md) · [官网](https://arcmd.wl.do/) · \
                    [CLI 文档](https://arcmd.wl.do/cli/) · \
                    [路线图](https://github.com/Ciao1019/ArcMD/issues/80)\n";
    let doc = import(markdown).unwrap();
    let laid = lay(&doc);
    let links = text_links(&laid);
    assert_eq!(links.len(), 4, "all four text links expose Item::Link");
    let expected = [
        ("English", "README.en.md"),
        ("官网", "https://arcmd.wl.do/"),
        ("CLI 文档", "https://arcmd.wl.do/cli/"),
        ("路线图", "https://github.com/Ciao1019/ArcMD/issues/80"),
    ];
    for ((label, url), (want_label, want_url)) in links.iter().zip(expected) {
        assert_eq!(label, want_label);
        assert_eq!(url, want_url);
    }

    // 本地相对链接与网络链接走同一应用事务：改名 + 改地址都写回。
    let block_id = doc.blocks[0].id;
    let text = &doc.blocks[0].text.text;
    let web_at = text.find("官网").expect("web label");
    let local_at = text.find("English").expect("local label");
    let step = |at: usize| text[at..].chars().next().unwrap().len_utf8();
    let web_pos = DocPos {
        block: block_id,
        path: PlacePath::Text,
        offset: web_at + step(web_at),
    };
    let local_pos = DocPos {
        block: block_id,
        path: PlacePath::Text,
        offset: local_at + step(local_at),
    };
    let context = link_context(&doc, &DocSelection::caret(web_pos.clone())).unwrap();
    assert_eq!(context.mode, LinkContextMode::EditExisting);
    assert_eq!(context.url, "https://arcmd.wl.do/");
    let plan = apply_link(
        &doc,
        &DocSelection::caret(web_pos),
        Some("官网"),
        Some("https://arcmd.wl.do/new"),
        None,
    )
    .unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(out.contains("[官网](https://arcmd.wl.do/new)"), "{out}");
    let plan = apply_link(
        &plan.doc_after,
        &DocSelection::caret(local_pos),
        Some("英文"),
        Some("README.en.md"),
        None,
    )
    .unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(out.contains("[英文](README.en.md)"), "{out}");
    assert!(out.contains("[官网](https://arcmd.wl.do/new)"), "{out}");
}

#[test]
fn html_badges_recognize_local_web_markdown_and_table_links() {
    let markdown = "<a href=\"mygo.json\"><img src=\"https://e.com/version.png\" alt=\"版本 0.9.5\"></a>\n\
                    <a href=\"https://github.com/egoist/mygo\"><img src=\"https://e.com/go.png\" alt=\"Go\"></a>\n\n\
                    [![Listed on Awesome MyGo](https://e.com/badge.svg)](https://awesomemygo.dev/apps/arcmd)\n\n\
                    <table>\n  <tr>\n    <td><a href=\"https://kestray.wl.do\"><img src=\"https://e.com/k.png\" alt=\"Kestray\" /></a></td>\n    <td><strong>支持 <a href=\"https://kestray.wl.do\">Kestray</a></strong></td>\n  </tr>\n</table>\n";
    let doc = import(markdown).unwrap();
    let laid = lay(&doc);
    let first = &laid.blocks[0];
    assert_eq!(first.media.len(), 2, "two html badges");
    let local = first.media[0].link.as_ref().expect("local href badge link");
    assert_eq!(local.url, "mygo.json");
    assert_eq!(local.name, "版本 0.9.5");
    let web = first.media[1].link.as_ref().expect("web href badge link");
    assert_eq!(web.url, "https://github.com/egoist/mygo");
    assert_eq!(web.index, 0, "inline raw-html image ordinal within its run");

    let markdown_badge = &laid.blocks[1];
    assert_eq!(markdown_badge.media.len(), 1);
    let badge = markdown_badge.media[0]
        .link
        .as_ref()
        .expect("markdown badge link");
    assert_eq!(badge.url, "https://awesomemygo.dev/apps/arcmd");
    assert_eq!(badge.name, "Listed on Awesome MyGo");

    let table_block = &laid.blocks[2];
    assert_eq!(table_block.media.len(), 1);
    let table_img = table_block.media[0]
        .link
        .as_ref()
        .expect("table badge link");
    assert_eq!(table_img.url, "https://kestray.wl.do");
    assert_eq!(table_img.name, "Kestray");
    assert_eq!(table_img.index, 0);

    // 场景命中：图片本体提供 ImageLinkOpen，文字链接提供 Link。
    let scene = common::scene_of(&laid, &UiState::default());
    let opened: Vec<(String, String)> = scene
        .hits
        .iter()
        .filter_map(|hit| match &hit.payload {
            HitPayload::ImageLinkOpen { name, url, .. } => Some((name.clone(), url.clone())),
            _ => None,
        })
        .collect();
    assert!(opened.contains(&("版本 0.9.5".to_owned(), "mygo.json".to_owned())));
    assert!(opened.contains(&("Kestray".to_owned(), "https://kestray.wl.do".to_owned())));
    assert!(scene.hits.iter().any(
        |hit| matches!(&hit.payload, HitPayload::Link { url, .. } if url == "https://kestray.wl.do")
    ));
}

#[test]
fn mixed_paragraph_markdown_badge_keeps_its_local_link() {
    let markdown = "Star 支持 [![本地徽标](https://e.com/local.svg)](LICENSE) 尾巴\n";
    let doc = import(markdown).unwrap();
    let laid = lay(&doc);
    let block = &laid.blocks[0];
    assert_eq!(block.media.len(), 1);
    let link = block.media[0]
        .link
        .as_ref()
        .expect("mixed paragraph badge link");
    assert_eq!(link.url, "LICENSE");
    assert_eq!(link.name, "本地徽标");
}
