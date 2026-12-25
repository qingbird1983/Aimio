//! Phase-22 统一链接标准（编辑页）：点击文字链接 / 图片徽标 / HTML 表格徽标 / 行内 HTML
//! 文本链接都弹同一「编辑链接」浮层；本地相对与网络链接一视同仁，写回与移除都只改目标。

use aimio_i18n::tr;
use aimio_markdown::document::PlacePath;
use aimio_markdown::typeset::Item;
use cpui::Shortcut;
use cpui_test::{Harness, Role};

use crate::app::App;

use super::{editor_rect, open_document, unlock};

fn link_point(harness: &Harness<App>, label: &str) -> (f32, f32) {
    let origin = editor_rect(harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    for (bi, block) in laid.blocks.iter().enumerate() {
        for item in &block.items {
            if let Item::Link { rect, label: l, .. } = item
                && l == label
            {
                return (
                    origin.x + rect.x + rect.width * 0.5,
                    origin.y + laid.tops[bi] + rect.y + rect.height * 0.5,
                );
            }
        }
    }
    panic!("link {label} not found in laid items");
}

fn media_point(harness: &Harness<App>, block_index: usize, media_index: usize) -> (f32, f32) {
    let origin = editor_rect(harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let rect = laid.blocks[block_index].media[media_index].rect;
    // 点在图片本体左侧 1/4 处：避开右上角悬浮胶囊按钮区域（按钮本身仍可点击）。
    (
        origin.x + rect.x + rect.width * 0.25,
        origin.y + laid.tops[block_index] + rect.y + rect.height * 0.5,
    )
}

fn set_field(harness: &mut Harness<App>, label: &str, value: &str) {
    harness.click(Role::TextInput, label);
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text(value);
    harness.settle();
}

#[test]
fn arcmd_third_block_text_links_open_uniform_panel_local_and_web() {
    let markdown = "简体中文 · [English](README.en.md) · [官网](https://arcmd.wl.do/) · \
                    [CLI 文档](https://arcmd.wl.do/cli/) · \
                    [路线图](https://github.com/Ciao1019/ArcMD/issues/80)\n\nTail\n";
    let (mut harness, root) = open_document("phase22-links-text", markdown);
    unlock(&mut harness);

    // 本地相对链接：点击文字弹统一浮层（名称 = 链接文字，地址 = 本地路径）。
    let (x, y) = link_point(&harness, "English");
    harness.click_at((x, y));
    harness.settle();
    {
        let edit = harness
            .app
            .rich_editor
            .image_link_edit
            .as_ref()
            .expect("text link panel");
        assert_eq!(edit.name, "English");
        assert_eq!(edit.url, "README.en.md");
    }
    assert!(harness.app.rich_editor.link_edit.is_none());
    set_field(&mut harness, tr("richtext-media-link-name-label"), "英文");
    set_field(&mut harness, tr("richtext-link-url-label"), "README.zh.md");
    harness.click(Role::Button, tr("richtext-media-link-apply"));
    harness.settle();
    assert!(
        harness.app.editor.contains("[英文](README.zh.md)"),
        "local link edited: {:?}",
        harness.app.editor
    );

    // 网络链接同样弹统一浮层；移除链接只保留文字。
    let (x, y) = link_point(&harness, "官网");
    harness.click_at((x, y));
    harness.settle();
    {
        let edit = harness
            .app
            .rich_editor
            .image_link_edit
            .as_ref()
            .expect("web link panel");
        assert_eq!(edit.name, "官网");
        assert_eq!(edit.url, "https://arcmd.wl.do/");
    }
    harness.click(Role::Button, tr("richtext-link-remove-action"));
    harness.settle();
    assert!(
        harness.app.editor.contains("· 官网 ·") && !harness.app.editor.contains("arcmd.wl.do/)"),
        "web link removed but text kept: {:?}",
        harness.app.editor
    );
    assert!(harness.app.rich_editor.image_link_edit.is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn badge_and_table_link_clicks_open_same_panel_and_write_back() {
    let markdown = "<a href=\"mygo.json\"><img src=\"https://e.com/v.png\" alt=\"版本 0.9.5\"></a>\n\n\
                    [![本地徽标](https://e.com/local.svg)](LICENSE)\n\n\
                    <table>\n  <tr>\n    <td><a href=\"https://kestray.wl.do\"><img src=\"https://e.com/k.png\" alt=\"Kestray\" /></a></td>\n    <td><strong>支持 <a href=\"https://kestray.wl.do\">Kestray</a></strong></td>\n  </tr>\n</table>\n\n\
                    Tail\n";
    let (mut harness, root) = open_document("phase22-links-badges", markdown);
    unlock(&mut harness);

    // HTML 本地链接徽标：点击图片本体直接弹面板（不再只依赖悬停胶囊按钮）。
    let (x, y) = media_point(&harness, 0, 0);
    harness.click_at((x, y));
    harness.settle();
    {
        let edit = harness
            .app
            .rich_editor
            .image_link_edit
            .as_ref()
            .expect("local badge panel");
        assert_eq!(edit.name, "版本 0.9.5");
        assert_eq!(edit.url, "mygo.json");
    }
    set_field(
        &mut harness,
        tr("richtext-link-url-label"),
        "mygo.json?raw=1",
    );
    harness.click(Role::Button, tr("richtext-media-link-apply"));
    harness.settle();
    assert!(
        harness.app.editor.contains("href=\"mygo.json?raw=1\""),
        "local badge link updated: {:?}",
        harness.app.editor
    );

    // Markdown 本地链接徽标：同样弹面板并可写回。
    let (x, y) = media_point(&harness, 1, 0);
    harness.click_at((x, y));
    harness.settle();
    {
        let edit = harness
            .app
            .rich_editor
            .image_link_edit
            .as_ref()
            .expect("markdown badge panel");
        assert_eq!(edit.name, "本地徽标");
        assert_eq!(edit.url, "LICENSE");
    }
    set_field(&mut harness, tr("richtext-link-url-label"), "LICENSE.md");
    harness.click(Role::Button, tr("richtext-media-link-apply"));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("[![本地徽标](https://e.com/local.svg)](LICENSE.md)"),
        "markdown badge link updated: {:?}",
        harness.app.editor
    );

    // HTML 表格内徽标：点击表格图片也弹同一面板并写回图片外层 `<a>`。
    let (x, y) = media_point(&harness, 2, 0);
    harness.click_at((x, y));
    harness.settle();
    {
        let edit = harness
            .app
            .rich_editor
            .image_link_edit
            .as_ref()
            .expect("table badge panel");
        assert_eq!(edit.name, "Kestray");
        assert_eq!(edit.url, "https://kestray.wl.do");
    }
    set_field(
        &mut harness,
        tr("richtext-link-url-label"),
        "https://kestray.wl.do/new",
    );
    harness.click(Role::Button, tr("richtext-media-link-apply"));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("<a href=\"https://kestray.wl.do/new\"><img src=\"https://e.com/k.png\" alt=\"Kestray\" /></a>"),
        "table badge link updated: {:?}",
        harness.app.editor
    );

    // HTML 表格内文字链接：点击文字也弹同一面板，只改文字链接不改图片链接。
    let (x, y) = link_point(&harness, "Kestray");
    harness.click_at((x, y));
    harness.settle();
    {
        let edit = harness
            .app
            .rich_editor
            .image_link_edit
            .as_ref()
            .expect("table text link panel");
        assert_eq!(edit.name, "Kestray");
        assert_eq!(edit.url, "https://kestray.wl.do");
    }
    set_field(
        &mut harness,
        tr("richtext-media-link-name-label"),
        "Kestray 官网",
    );
    set_field(
        &mut harness,
        tr("richtext-link-url-label"),
        "https://kestray.wl.do/home",
    );
    harness.click(Role::Button, tr("richtext-media-link-apply"));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("<a href=\"https://kestray.wl.do/home\">Kestray 官网</a>"),
        "table text link updated: {:?}",
        harness.app.editor
    );
    assert!(
        harness
            .app
            .editor
            .contains("<a href=\"https://kestray.wl.do/new\"><img src=\"https://e.com/k.png\" alt=\"Kestray\" /></a>"),
        "table badge link untouched by text link edit: {:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn inline_html_sub_link_click_opens_panel_and_removes_anchor_only() {
    let markdown = "<sub>当前版本 0.9.5 · <a href=\"https://github.com/Ciao1019/ArcMD/releases\">全部安装包</a> · <a href=\"docs/building.md\">从源码构建</a></sub>\n\nTail\n";
    let (mut harness, root) = open_document("phase22-links-sub", markdown);
    unlock(&mut harness);

    let (x, y) = link_point(&harness, "从源码构建");
    harness.click_at((x, y));
    harness.settle();
    {
        let edit = harness
            .app
            .rich_editor
            .image_link_edit
            .as_ref()
            .expect("inline html link panel");
        assert_eq!(edit.name, "从源码构建");
        assert_eq!(edit.url, "docs/building.md");
    }
    set_field(
        &mut harness,
        tr("richtext-media-link-name-label"),
        "构建指南",
    );
    set_field(&mut harness, tr("richtext-link-url-label"), "docs/build.md");
    harness.click(Role::Button, tr("richtext-media-link-apply"));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("<a href=\"docs/build.md\">构建指南</a>"),
        "inline html link updated: {:?}",
        harness.app.editor
    );
    assert!(
        harness
            .app
            .editor
            .contains("https://github.com/Ciao1019/ArcMD/releases"),
        "neighbor inline html link untouched: {:?}",
        harness.app.editor
    );

    // 再次点击改名后的链接 → 移除链接：只去 `<a>`，文字留下，邻居链接保留。
    let (x, y) = link_point(&harness, "构建指南");
    harness.click_at((x, y));
    harness.settle();
    assert!(harness.app.rich_editor.image_link_edit.is_some());
    harness.click(Role::Button, tr("richtext-link-remove-action"));
    harness.settle();
    assert!(
        !harness.app.editor.contains("docs/build.md"),
        "inline html anchor removed: {:?}",
        harness.app.editor
    );
    assert!(
        harness.app.editor.contains("构建指南"),
        "link text kept after removal: {:?}",
        harness.app.editor
    );
    assert!(
        harness.app.editor.contains("全部安装包"),
        "neighbor link untouched after removal: {:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn clicking_plain_text_after_link_click_still_places_caret() {
    let (mut harness, root) =
        open_document("phase22-links-caret", "Tail\n\n[English](README.en.md)\n");
    unlock(&mut harness);
    let (x, y) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((x, y));
    harness.settle();
    assert!(harness.app.rich_editor.image_link_edit.is_none());
    let editor = harness.app.rich_editor.editor.as_ref().unwrap();
    assert_eq!(editor.selection.caret.path, PlacePath::Text);
    let _ = std::fs::remove_dir_all(&root);
}
