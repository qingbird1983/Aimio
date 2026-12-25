//! Phase-22 统一链接标准：编辑页文字链接 / 本地与网络徽标 / HTML 表格徽标都识别链接并
//! 暴露统一编辑目标（Markdown 文本链接 + HTML 块 raw 文本链接 + 图片外层链接）。

use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, LinkContextMode, PlacePath, apply_link, export_markdown,
    html_text_link_context, import, inline_html_link_context, link_context, remove_image_link_at,
    remove_inline_html_link, set_html_text_link, set_image_link_at, set_inline_html_link,
};
use aimio_markdown::scene::HitPayload;
use aimio_markdown::typeset::{
    DisplayOptions, Item, LayoutCache, LayoutEnv, LinkEditTarget, RenderStyle, UiState,
};

mod common;

use common::MockText;

fn lay(doc: &aimio_markdown::document::RichDoc) -> aimio_markdown::typeset::LaidDoc {
    common::lay(doc, 700.0, true, &UiState::default())
}

fn edit_links(
    laid: &aimio_markdown::typeset::LaidDoc,
) -> Vec<(String, String, Option<LinkEditTarget>)> {
    laid.blocks
        .iter()
        .flat_map(|block| block.items.iter())
        .filter_map(|item| match item {
            Item::Link {
                label, url, edit, ..
            } => Some((label.clone(), url.clone(), edit.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn arcmd_third_block_text_links_edit_local_and_web_uniformly() {
    let markdown = "简体中文 · [English](README.en.md) · [官网](https://arcmd.wl.do/) · \
                    [CLI 文档](https://arcmd.wl.do/cli/) · \
                    [路线图](https://github.com/Ciao1019/ArcMD/issues/80)\n";
    let doc = import(markdown).unwrap();
    let laid = lay(&doc);
    let links = edit_links(&laid);
    assert_eq!(
        links.len(),
        4,
        "all four text links expose Item::Link: {links:?}"
    );
    let expected = [
        ("English", "README.en.md"),
        ("官网", "https://arcmd.wl.do/"),
        ("CLI 文档", "https://arcmd.wl.do/cli/"),
        ("路线图", "https://github.com/Ciao1019/ArcMD/issues/80"),
    ];
    for ((label, url, edit), (want_label, want_url)) in links.iter().zip(expected) {
        assert_eq!(label, want_label);
        assert_eq!(url, want_url);
        let Some(LinkEditTarget::Text(pos)) = edit else {
            panic!("text link exposes Text edit target: {edit:?}");
        };
        let context = link_context(&doc, &DocSelection::caret(pos.clone())).unwrap();
        assert_eq!(context.mode, LinkContextMode::EditExisting);
        assert_eq!(context.text, want_label);
        assert_eq!(context.url, want_url);
    }

    // 本地相对链接与网络链接走同一应用事务：改名 + 改地址都写回。
    let Some(LinkEditTarget::Text(local)) = links[0].2.clone() else {
        unreachable!();
    };
    let Some(LinkEditTarget::Text(web)) = links[1].2.clone() else {
        unreachable!();
    };
    let plan = apply_link(
        &doc,
        &DocSelection::caret(web),
        Some("官网"),
        Some("https://arcmd.wl.do/new"),
        None,
    )
    .unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(out.contains("[官网](https://arcmd.wl.do/new)"), "{out}");
    let plan = apply_link(
        &plan.doc_after,
        &DocSelection::caret(local),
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

    // 第二块 Markdown 徽标（图片在外层链接里）走独占图也识别。
    let markdown_badge = &laid.blocks[1];
    assert_eq!(markdown_badge.media.len(), 1);
    let badge = markdown_badge.media[0]
        .link
        .as_ref()
        .expect("markdown badge link");
    assert_eq!(badge.url, "https://awesomemygo.dev/apps/arcmd");
    assert_eq!(badge.name, "Listed on Awesome MyGo");

    // 第三块 HTML 表格：表格内徽标也识别外层链接，并有可编辑上下文（全图序 0）。
    let table_block = &laid.blocks[2];
    assert_eq!(table_block.media.len(), 1);
    let table_img = table_block.media[0]
        .link
        .as_ref()
        .expect("table badge link")
        .clone();
    assert_eq!(table_img.url, "https://kestray.wl.do");
    assert_eq!(table_img.name, "Kestray");
    assert_eq!(table_img.index, 0);
    let ctx = aimio_markdown::document::image_link_context_at(&doc, &table_img.pos, 0).unwrap();
    assert_eq!(ctx.url, "https://kestray.wl.do");
    let plan = set_image_link_at(
        &doc,
        &table_img.pos,
        0,
        "Kestray",
        "https://kestray.wl.do/new",
    )
    .unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(
        out.contains("<a href=\"https://kestray.wl.do/new\"><img src=\"https://e.com/k.png\" alt=\"Kestray\" /></a>"),
        "{out}"
    );
    // 表格内文字链接（第 1 个 `<a>`，第 0 个是空文本图片链接）不受影响。
    assert!(
        out.contains("<a href=\"https://kestray.wl.do\">Kestray</a>"),
        "{out}"
    );
    let plan = remove_image_link_at(&plan.doc_after, &table_img.pos, 0).unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(!out.contains("kestray.wl.do/new"), "{out}");
    assert!(
        out.contains("<a href=\"https://kestray.wl.do\">Kestray</a>"),
        "{out}"
    );

    // 场景命中：图片本体提供 ImageLinkOpen（编辑页点击弹统一浮层）。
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

#[test]
fn inline_html_text_links_in_paragraph_edit_and_remove_without_touching_neighbors() {
    let raw = "<sub>当前版本 0.9.5 · <a href=\"https://github.com/Ciao1019/ArcMD/releases\">全部安装包</a> · <a href=\"docs/building.md\">从源码构建</a> · <a href=\"docs/plugins.md\">插件规范</a></sub>";
    let doc = import(&format!("{raw}\n\nTail\n")).unwrap();
    let block = &doc.blocks[0];
    assert!(matches!(block.kind, BlockKind::Paragraph));
    let laid = lay(&doc);
    let links = edit_links(&laid);
    assert_eq!(links.len(), 3, "three inline html text links: {links:?}");
    for (label, _, edit) in &links {
        assert!(
            matches!(edit, Some(LinkEditTarget::InlineHtml(pos)) if pos.block == block.id),
            "inline html link edit target for {label}: {edit:?}"
        );
    }
    let Some(LinkEditTarget::InlineHtml(second)) = links[1].2.clone() else {
        unreachable!();
    };
    let context = inline_html_link_context(&doc, &second).unwrap();
    assert_eq!(context.text, "从源码构建");
    assert_eq!(context.url, "docs/building.md");

    // 改写第 2 个链接的名称与地址（本地相对 → 新本地相对）。
    let plan = set_inline_html_link(&doc, &second, "构建指南", "docs/build.md").unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(
        out.contains("<a href=\"docs/build.md\">构建指南</a>"),
        "{out}"
    );
    assert!(
        out.contains("<a href=\"https://github.com/Ciao1019/ArcMD/releases\">全部安装包</a>"),
        "neighbor links untouched: {out}"
    );
    assert!(
        out.contains("<a href=\"docs/plugins.md\">插件规范</a>"),
        "neighbor links untouched: {out}"
    );

    // 移除第 2 个链接：只去 `<a>`，名字文本保留且邻居不动。
    let laid2 = lay(&plan.doc_after);
    let links2 = edit_links(&laid2);
    let Some(LinkEditTarget::InlineHtml(second2)) = links2[1].2.clone() else {
        panic!("second link after rename: {links2:?}");
    };
    let plan = remove_inline_html_link(&plan.doc_after, &second2).unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(!out.contains("docs/build.md"), "{out}");
    assert!(out.contains("构建指南"), "{out}");
    assert!(
        out.contains("<a href=\"docs/plugins.md\">插件规范</a>"),
        "{out}"
    );
}

#[test]
fn html_table_badge_body_link_ordinal_follows_raw_anchor_order() {
    // 表格第一个 `<a>` 是图片外层（无可编辑文本），第二个 `<a>` 是文字链接：ordinal 按真实
    // `<a>` 出现顺序计数，写回必须命中文字链接而不是图片外层。
    let raw = "<table>\n<tr>\n<td><a href=\"https://kestray.wl.do\"><img src=\"https://e.com/k.png\" alt=\"Kestray\" /></a></td>\n<td><strong>支持 <a href=\"https://kestray.wl.do\">Kestray</a></strong></td>\n</tr>\n</table>";
    let doc = import(&format!("{raw}\n")).unwrap();
    let block = &doc.blocks[0];
    let laid = lay(&doc);
    let link = edit_links(&laid)
        .into_iter()
        .find(|(label, _, _)| label == "Kestray")
        .expect("table html text link");
    let Some(LinkEditTarget::HtmlText { block: id, ordinal }) = link.2 else {
        panic!("table text link must be HtmlText: {link:?}");
    };
    assert_eq!(id, block.id);
    assert_eq!(ordinal, 1);
    let context = html_text_link_context(&doc, id, ordinal).unwrap();
    assert_eq!(context.text, "Kestray");
    let plan = set_html_text_link(
        &doc,
        id,
        ordinal,
        "Kestray 官网",
        "https://kestray.wl.do/home",
    )
    .unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(
        out.contains("<a href=\"https://kestray.wl.do/home\">Kestray 官网</a>"),
        "{out}"
    );
    // 图片外层链接保持原 href 与标签结构。
    assert!(
        out.contains("<a href=\"https://kestray.wl.do\"><img src=\"https://e.com/k.png\" alt=\"Kestray\" /></a>"),
        "{out}"
    );
}

#[test]
fn html_link_edit_keeps_scene_hits_for_text_links_and_query_consistent() {
    let doc = import("<sub>前 <a href=\"a.md\">甲</a> 后</sub>\n").unwrap();
    let laid = lay(&doc);
    let scene = common::scene_of(&laid, &UiState::default());
    let hit = scene
        .hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Link {
                url,
                edit: Some(edit),
                ..
            } if url == "a.md" => Some(edit.clone()),
            _ => None,
        })
        .expect("html text link hit with edit target");
    let block = doc.blocks[0].id;
    assert!(
        matches!(hit, LinkEditTarget::InlineHtml(_)),
        "inline html link target: {hit:?}"
    );
    // Smart 标记下链接编辑目标仍是行内 HTML 链接。
    let style = RenderStyle::new(
        false,
        16,
        1.625,
        aimio_markdown::scene::Color::hex(0x1f2329),
    );
    let env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &common::EmptyCodec,
        localizer: &common::KeyLocalizer,
        width: 700.0,
        options: DisplayOptions {
            editing: true,
            mark_visibility: aimio_markdown::typeset::MarkVisibility::Smart,
            ..Default::default()
        },
        base_path: None,
        scale_factor: 1.0,
    };
    let mut ui = UiState::default();
    ui.block_mut(block).caret = Some(DocPos {
        block,
        path: PlacePath::Text,
        offset: 0,
    });
    let laid = LayoutCache::default().layout(&doc, &env, None, &ui);
    let links = edit_links(&laid);
    assert!(matches!(links[0].2, Some(LinkEditTarget::InlineHtml(_))));
}
