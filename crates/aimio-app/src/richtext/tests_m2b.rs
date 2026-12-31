//! Phase-13 M2b Harness 行为测试：callout 正文编辑与头部面板，frontmatter/HTML 源码框编辑，
//! 脚注正文编辑。

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::Role;

use super::{open_document, paragraph_screen_point, unlock};

#[test]
fn callout_body_edit_and_header_panel() {
    let markdown = "> [!NOTE] 标题\n> 正文段落\n\nTail\n";
    let (mut harness, root) = open_document("m2b-callout", markdown);
    unlock(&mut harness);

    // 正文段落可点击落光标并编辑（一步撤销）。
    let (x, y) = paragraph_screen_point(&harness, "正文段落");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness.app.text.text().contains("> 正文段落!"),
        "editor={:?}",
        harness.app.text.text()
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // 点击 callout 头部（基座命中）→ 预设下拉：5 项、无标题输入、点选即应用（保留原标题/一步撤销）。
    let head = harness.get(Role::Button, tr("richtext-callout-edit"));
    harness.click_at(head.center());
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_some());
    assert!(
        harness.all(Role::TextInput).is_empty(),
        "preset dropdown has no title input"
    );
    for key in [
        "richtext-callout-note",
        "richtext-callout-tip",
        "richtext-callout-important",
        "richtext-callout-warning",
        "richtext-callout-caution",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-callout-warning"));
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("> [!WARNING] 标题\n> 正文段落"),
        "editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.rich_editor.callout_edit.is_none());
    assert!(harness.all(Role::MenuItem).is_empty());
    assert!(harness.app.rich_editor.focused);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // Esc 取消下拉：不动文档并回焦。
    let head = harness.get(Role::Button, tr("richtext-callout-edit"));
    harness.click_at(head.center());
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_none());
    assert_eq!(harness.app.text.text(), markdown);
    assert!(harness.app.rich_editor.focused);

    // 键盘：当前预设获焦，↓ 到下一项、Enter 选中即应用（一步撤销）。
    let head = harness.get(Role::Button, tr("richtext-callout-edit"));
    harness.click_at(head.center());
    harness.settle();
    harness.key(Key::Down);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("> [!TIP] 标题\n> 正文段落"),
        "editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.rich_editor.callout_edit.is_none());
    assert!(harness.app.rich_editor.focused);
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // 右键正文「编辑提示块…」→ 同一预设下拉，点选即应用（一步撤销）。
    let (x, y) = paragraph_screen_point(&harness, "正文段落");
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-callout-edit"));
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_some());
    harness.click(Role::MenuItem, tr("richtext-callout-important"));
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("> [!IMPORTANT] 标题\n> 正文段落"),
        "editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.rich_editor.callout_edit.is_none());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn frontmatter_sources_html_and_footnote_edit() {
    // frontmatter：摘要行展开 → 可编辑源码框 → 输入/撤销 → 折叠。
    let markdown = "---\ntitle: Hello\ntags: [a]\n---\n\nBody\n";
    let (mut harness, root) = open_document("m2b-frontmatter", markdown);
    unlock(&mut harness);
    assert_eq!(harness.app.rich_editor.frontmatter_open.len(), 0);
    let expand = harness.get(Role::Button, tr("richtext-frontmatter-expand"));
    harness.click_at(expand.center());
    harness.settle();
    assert_eq!(harness.app.rich_editor.frontmatter_open.len(), 1);
    let (x, y) = paragraph_screen_point(&harness, "title: Hello");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("---\ntitle: Hello!\ntags: [a]\n---\n\nBody\n"),
        "editor={:?}",
        harness.app.text.text()
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    // 非法 YAML 原样保留：追加未闭合方括号不丢内容。
    harness.type_text("[");
    harness.settle();
    assert!(
        harness.app.text.text().contains("title: Hello["),
        "invalid YAML stays verbatim: {:?}",
        harness.app.text.text()
    );
    assert!(harness.app.text.text().ends_with("---\n\nBody\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    let fold = harness.get(Role::Button, tr("richtext-frontmatter-fold"));
    harness.click_at(fold.center());
    harness.settle();
    assert!(harness.app.rich_editor.frontmatter_open.is_empty());
    let _ = std::fs::remove_dir_all(&root);

    // HTML：默认渲染外观、源码卡折叠；点渲染文本不展开，展开后点源码卡编辑。
    let html = "<p>Hello <b>World</b></p>\n\nBody\n";
    let (mut harness, root) = open_document("m2b-html", html);
    unlock(&mut harness);
    assert!(harness.app.display.expanded.is_none());
    let (x, y) = paragraph_screen_point(&harness, "Hello World");
    harness.click_at((x, y));
    harness.settle();
    assert!(
        harness.app.display.expanded.is_none(),
        "clicking rendered HTML text does not open source"
    );
    super::reveal_source_containing(&mut harness, "<p>Hello");
    let (x, y) = paragraph_screen_point(&harness, "<p>Hello");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("<p>Hello <b>World</b></p>!\n\nBody\n"),
        "editor={:?}",
        harness.app.text.text()
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), html);
    let _ = std::fs::remove_dir_all(&root);

    // 脚注定义正文可编辑。
    let foot = "Text[^1]\n\n[^1]: 脚注正文\n";
    let (mut harness, root) = open_document("m2b-footnote", foot);
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "脚注正文");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness.app.text.text().contains("[^1]: 脚注正文!"),
        "editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.text.text().starts_with("Text[^1]\n\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), foot);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn html_image_keeps_preview_and_is_not_editable() {
    use aimio_markdown::typeset::Item;
    // HTML 图片（本地/网络同口径）：编辑页保持原图片渲染，不退化源码框，点击不进入编辑。
    for (tag, markdown) in [
        (
            "m2b-html-local-image",
            "<p><img src=\"pic.png\" alt=\"Logo\"></p>\n\nTail\n",
        ),
        (
            "m2b-html-remote-image",
            "<img src=\"https://example.test/pic.png\" alt=\"Remote Logo\">\n\nTail\n",
        ),
    ] {
        let (mut harness, root) = open_document(tag, markdown);
        unlock(&mut harness);
        let laid = harness
            .app
            .rich_editor
            .laid
            .as_ref()
            .expect("base layout")
            .clone();
        let block = &laid.blocks[0];
        assert!(
            block
                .items
                .iter()
                .any(|item| matches!(item, Item::Image { .. } | Item::A11yImage { .. })),
            "html image keeps preview: {:?}",
            block.text
        );
        assert!(
            !block.text.contains("<img"),
            "editing html image must not show source: {:?}",
            block.text
        );
        assert!(
            !block
                .items
                .iter()
                .any(|item| matches!(item, Item::Border { .. })),
            "html image must not be wrapped in a source box"
        );
        if let Some(image) = block.items.iter().find_map(|item| match item {
            Item::Image { rect, .. } | Item::A11yImage { rect, .. } => Some(*rect),
            _ => None,
        }) {
            let rect = super::editor_rect(&harness);
            harness.click_at((
                rect.x + image.x + image.width * 0.5,
                rect.y + laid.tops[0] + image.y + image.height * 0.5,
            ));
            harness.settle();
        }
        assert_eq!(harness.app.text.text(), markdown);
        assert!(
            harness
                .app
                .rich_editor
                .laid
                .as_ref()
                .is_some_and(|laid| !laid.blocks[0].text.contains("<img")),
            "clicking image must keep preview, not source"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
