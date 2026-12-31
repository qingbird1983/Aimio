//! Phase-13 M2b：callout 头命中/正文编辑、frontmatter/HTML 编辑态源码框与脚注正文编辑。

use aimio_markdown::document::{
    BlockKind, CalloutKind, DocPos, DocSelection, EditKind, PlacePath, RichEditor, import,
};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, HitPayload, Point, Scene};
use aimio_markdown::typeset::{Item, LaidDoc, SourceDisplay, UiState};

mod common;

use common::{MockText, scene_of};

/// 本文件口径：700px 宽阅读列（转发共享桩）。
fn lay(doc: &aimio_markdown::document::RichDoc, editing: bool, ui: &UiState) -> LaidDoc {
    common::lay(doc, 700.0, editing, ui)
}

fn lay_open(doc: &aimio_markdown::document::RichDoc, block: u64) -> LaidDoc {
    let mut display = SourceDisplay::EMPTY;
    display.expand(block);
    common::lay_with_display(doc, 700.0, true, &UiState::default(), &display)
}

fn actions(scene: &Scene) -> Vec<(ActionKind, u64)> {
    scene
        .hits
        .iter()
        .filter_map(|hit| match &hit.payload {
            HitPayload::Action { kind, scope, .. } => Some((*kind, *scope)),
            _ => None,
        })
        .collect()
}

fn hit_point(laid: &LaidDoc, pos: &DocPos) -> Point {
    let rect = query::caret_rect(laid, &MockText, pos).expect("caret rect");
    Point::new(rect.x + 8.0, rect.y + rect.height * 0.5)
}

#[test]
fn callout_head_action_and_children_editable() {
    let doc = import("> [!NOTE] 标题\n> 正文段落\n\nTail\n").unwrap();
    let callout_id = doc.blocks[0].id;
    let BlockKind::Blockquote { callout: Some(_) } = &doc.blocks[0].kind else {
        panic!("callout block");
    };
    let child = DocPos {
        block: callout_id,
        path: PlacePath::child(0, PlacePath::Text),
        offset: 0,
    };
    assert!(query::caret::editable_pos(&doc, &child));
    assert!(query::caret::editable_selection(
        &doc,
        &DocSelection::caret(child.clone())
    ));

    // 编辑态 callout 头部生成 CalloutEdit 命中；阅读态不生成。
    let edit = lay(&doc, true, &UiState::default());
    let edit_scene = scene_of(&edit, &UiState::default());
    assert!(
        actions(&edit_scene)
            .iter()
            .any(|(kind, scope)| *kind == ActionKind::CalloutEdit && *scope == callout_id),
        "callout header action: {:?}",
        actions(&edit_scene)
    );
    let read = lay(&doc, false, &UiState::default());
    let read_scene = scene_of(&read, &UiState::default());
    assert!(
        actions(&read_scene)
            .iter()
            .all(|(kind, _)| *kind != ActionKind::CalloutEdit),
        "reading callout keeps no edit action"
    );

    // 正文可点击落光标并编辑。
    let hit = query::caret::hit_editable_pos(&edit, &doc, &MockText, hit_point(&edit, &child))
        .expect("click callout body");
    assert_eq!(hit.path, PlacePath::child(0, PlacePath::Text));
    let mut editor = RichEditor::new(doc.clone());
    editor.select_caret(DocPos {
        offset: "正文段落".len(),
        ..child
    });
    editor.type_text("!").expect("type into callout body");
    assert!(editor.export().contains("> 正文段落!"));
    assert!(editor.undo());
    assert_eq!(editor.export(), "> [!NOTE] 标题\n> 正文段落\n\nTail\n");

    // 改类型/标题与转普通引用均经 set_callout_head 一步撤销。
    editor
        .set_callout_head(callout_id, Some((CalloutKind::Warning, Some("新标题"))))
        .expect("set head");
    assert!(
        editor
            .export()
            .starts_with("> [!WARNING] 新标题\n> 正文段落")
    );
    assert!(editor.undo());
    assert!(editor.export().starts_with("> [!NOTE] 标题\n"));
    editor
        .set_callout_head(callout_id, None)
        .expect("remove callout");
    assert!(
        editor.export().starts_with("> 正文段落"),
        "removed callout head leaves a plain quote: {:?}",
        editor.export()
    );
    assert!(!editor.export().contains("[!"));
}

#[test]
fn html_image_blocks_keep_preview_and_expand_editable_source() {
    // HTML 图片块：折叠编辑态保持原图片渲染、不退化源码框；编辑页全局可编辑——展开源码卡后 raw 可点击编辑。
    let image = import("<p><img src=\"pic.png\" alt=\"Logo\"></p>\n\nTail\n").unwrap();
    let image_id = image.blocks[0].id;
    let pos = DocPos {
        block: image_id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&image, &pos));
    assert!(query::caret::editable_selection(
        &image,
        &DocSelection::caret(pos.clone())
    ));
    let edit = lay(&image, true, &UiState::default());
    let block = &edit.blocks[0];
    assert!(
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::Image { .. } | Item::A11yImage { .. })),
        "html image block keeps preview items: {:?}",
        block.text
    );
    assert!(
        !block.text.contains("<img"),
        "folded html image block shows rendered preview, not source: {:?}",
        block.text
    );
    let center = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Image { rect, .. } | Item::A11yImage { rect, .. } => Some(Point::new(
                rect.x + rect.width * 0.5,
                rect.y + rect.height * 0.5,
            )),
            _ => None,
        })
        .expect("image item");
    assert!(
        query::caret::hit_editable_pos(&edit, &image, &MockText, center).is_none(),
        "folded html image preview has no caret target"
    );
    // 展开统一块级源码卡：raw 可编辑，点击经 `source_card_hit` 映射回整篇源字节。
    let opened = lay_open(&image, image_id);
    assert!(
        opened.blocks[0].text.contains("<p><img src=\"pic.png\""),
        "expanded html image block exposes editable raw: {}",
        opened.blocks[0].text
    );
    let source_start = image.blocks[0].source.start;
    let caret = query::source_card_caret_rect(&opened, &MockText, image_id, source_start)
        .expect("html raw source caret rect");
    let hit = query::source_card_hit(
        &opened,
        &MockText,
        Point::new(caret.x + 4.0, caret.y + caret.height * 0.5),
    )
    .expect("expanded html raw is clickable");
    assert_eq!(hit.block, image_id);
    assert_eq!(hit.range, image.blocks[0].source);

    // 混合 HTML 图片块同样折叠渲染预览、展开可编辑 raw；纯文本 HTML 块保持既有行为。
    let mixed = import("<p>Hi <img src=\"pic.png\"></p>\n").unwrap();
    let mixed_pos = DocPos {
        block: mixed.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&mixed, &mixed_pos));
    let mixed_edit = lay(&mixed, true, &UiState::default());
    assert!(
        !mixed_edit.blocks[0].text.contains("<img"),
        "folded mixed html image stays rendered: {:?}",
        mixed_edit.blocks[0].text
    );
    // 渲染出的 HTML 文本（所见所得外观）不可落光标：只有源码卡内的 raw 才可编辑。
    let rendered_line = mixed_edit.blocks[0]
        .lines
        .first()
        .expect("rendered html line");
    assert!(
        mixed_edit.blocks[0].text[rendered_line.range.clone()].contains("Hi"),
        "rendered preview line: {:?}",
        mixed_edit.blocks[0].text
    );
    let rendered_point = Point::new(
        rendered_line.left + 2.0,
        rendered_line.top + rendered_line.line_h * 0.5,
    );
    assert!(
        query::caret::hit_editable_pos(&mixed_edit, &mixed, &MockText, rendered_point).is_none(),
        "rendered HTML appearance cannot receive the caret (only the source card is editable)"
    );
    let mixed_id = mixed.blocks[0].id;
    let mixed_opened = lay_open(&mixed, mixed_id);
    assert!(
        mixed_opened.blocks[0]
            .text
            .contains("Hi <img src=\"pic.png\">"),
        "expanded mixed html block exposes editable raw: {}",
        mixed_opened.blocks[0].text
    );
    let expanded_preview = mixed_opened.blocks[0].lines.iter().find(|line| {
        let text = &mixed_opened.blocks[0].text[line.range.clone()];
        text.contains("Hi") && !text.contains("<p")
    });
    if let Some(line) = expanded_preview {
        let point = Point::new(line.left + 2.0, line.top + line.line_h * 0.5);
        assert!(
            query::caret::hit_editable_pos(&mixed_opened, &mixed, &MockText, point).is_none(),
            "expanded block keeps rendered appearance non-editable; only the raw card is"
        );
    }
    let text = import("<p>Hello <b>World</b></p>\n").unwrap();
    let text_id = text.blocks[0].id;
    let text_pos = DocPos {
        block: text_id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&text, &text_pos));
    let text_edit = lay(&text, true, &UiState::default());
    assert!(text_edit.blocks[0].text.contains("Hello World"));
    assert!(
        !text_edit.blocks[0].text.contains("<p>"),
        "editing HTML renders appearance by default: {:?}",
        text_edit.blocks[0].text
    );
    assert!(
        !text_edit.blocks[0]
            .items
            .iter()
            .any(|item| matches!(item, Item::Border { .. })),
        "source card starts collapsed"
    );
    let text_open = lay_open(&text, text_id);
    assert!(
        text_open.blocks[0]
            .text
            .contains("<p>Hello <b>World</b></p>")
    );
}

#[test]
fn frontmatter_html_sources_editable_and_footnote_body() {
    // frontmatter：折叠编辑态保持摘要（无源码映射）；展开编辑态为可编辑源码框。
    let fm = import("---\ntitle: Hello\ntags: [a]\n---\n\nbody\n").unwrap();
    let fm_id = fm.blocks[0].id;
    let fm_pos = DocPos {
        block: fm_id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&fm, &fm_pos));
    let closed = lay(&fm, true, &UiState::default());
    assert!(query::caret_rect(&closed, &MockText, &fm_pos).is_none());
    let opened = lay_open(&fm, fm_id);
    let source_start = fm.blocks[0].source.start;
    let rect = query::source_card_caret_rect(&opened, &MockText, fm_id, source_start)
        .expect("frontmatter source rect");
    assert!(rect.height > 1.0);
    let hit = query::source_card_hit(
        &opened,
        &MockText,
        Point::new(rect.x + 4.0, rect.y + rect.height * 0.5),
    )
    .expect("click frontmatter source");
    assert_eq!(hit.block, fm_id);
    assert_eq!(hit.range, fm.blocks[0].source);

    // 源码事务：修改保留其余块；空 frontmatter 源被拒绝且原内容不变。
    let mut editor = RichEditor::new(fm.clone());
    editor
        .edit_source_block(
            fm_id,
            "---\ntitle: Edited\ntags: [a]\n---",
            0,
            EditKind::Structure,
        )
        .expect("edit frontmatter");
    assert!(
        editor
            .export()
            .starts_with("---\ntitle: Edited\ntags: [a]\n---\n\nbody\n"),
        "editor={:?}",
        editor.export()
    );
    assert!(editor.undo());
    assert_eq!(
        editor.export(),
        "---\ntitle: Hello\ntags: [a]\n---\n\nbody\n"
    );
    let before = editor.export().to_owned();
    assert!(
        editor
            .edit_source_block(fm_id, "  \n", 0, EditKind::Structure)
            .is_err(),
        "empty frontmatter source rejected"
    );
    assert_eq!(editor.export(), before);

    // HTML：编辑态默认渲染外观；源码卡展开后可点击/编辑；阅读态展开预览无源码映射。
    let html = import("<p>Hello <b>World</b></p>\n\nTail\n").unwrap();
    let html_id = html.blocks[0].id;
    let html_pos = DocPos {
        block: html_id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&html, &html_pos));
    let folded = lay(&html, true, &UiState::default());
    assert!(folded.blocks[0].text.contains("Hello World"));
    assert!(
        !folded.blocks[0].text.contains("<p>"),
        "editing HTML default renders appearance: {:?}",
        folded.blocks[0].text
    );
    let edit = lay_open(&html, html_id);
    assert!(
        edit.blocks[0].text.contains("<p>Hello <b>World</b></p>"),
        "expanded HTML source card: {:?}",
        edit.blocks[0].text
    );
    let source_start = html.blocks[0].source.start;
    let rect = query::source_card_caret_rect(&edit, &MockText, html_id, source_start)
        .expect("html source caret rect");
    let hit = query::source_card_hit(
        &edit,
        &MockText,
        Point::new(rect.x + 4.0, rect.y + rect.height * 0.5),
    )
    .expect("click html source");
    assert_eq!(hit.block, html_id);
    let read = lay(&html, false, &UiState::default());
    assert!(read.blocks[0].text.contains("Hello World"));
    assert!(!read.blocks[0].text.contains("<p>"));
    let mut editor = RichEditor::new(html.clone());
    editor
        .edit_source_block(html_id, "<p>Edited</p>", 0, EditKind::Structure)
        .expect("edit html");
    assert!(editor.export().starts_with("<p>Edited</p>\n\nTail"));
    assert!(editor.undo());
    assert_eq!(editor.export(), "<p>Hello <b>World</b></p>\n\nTail\n");

    // 脚注定义正文可编辑（脚注标记与其余块不变）。
    let foot = import("Text[^1]\n\n[^1]: 脚注正文\n").unwrap();
    let foot_id = foot.blocks[1].id;
    let child = DocPos {
        block: foot_id,
        path: PlacePath::child(0, PlacePath::Text),
        offset: 0,
    };
    assert!(query::caret::editable_pos(&foot, &child));
    assert!(query::caret::editable_selection(
        &foot,
        &DocSelection::caret(child.clone())
    ));
    let mut editor = RichEditor::new(foot.clone());
    editor.select_caret(DocPos {
        offset: "脚注正文".len(),
        ..child.clone()
    });
    editor.type_text("!").expect("type footnote body");
    assert!(
        editor.export().contains("[^1]: 脚注正文!"),
        "editor={}",
        editor.export()
    );
    assert!(editor.undo());
    assert_eq!(editor.export(), "Text[^1]\n\n[^1]: 脚注正文\n");
}
