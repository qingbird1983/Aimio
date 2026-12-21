//! Phase-13 M2b：callout 头命中/正文编辑、frontmatter/HTML 编辑态源码框与脚注正文编辑。

use aimio_markdown::document::{
    BlockKind, CalloutKind, DocPos, DocSelection, EditKind, PlacePath, RichEditor, import,
};
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaProvider, TextEngine,
};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, Color, FontMetrics, FontSpec, HitPayload, Point, Scene};
use aimio_markdown::typeset::{
    DisplayOptions, Item, LaidDoc, LayoutCache, LayoutEnv, RenderStyle, UiState,
};

struct MockText;

impl TextEngine for MockText {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        font.size * 0.6 * text.chars().count() as f32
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

struct MockMedia;

impl MediaProvider for MockMedia {
    fn load_image(&self, _request: &ImageRequest<'_>) -> Option<ImageAsset> {
        None
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        None
    }

    fn layout_math(
        &self,
        _source: &str,
        _display: bool,
        _size: f32,
        _color: Color,
    ) -> Option<MathAsset> {
        None
    }

    fn layout_mermaid(
        &self,
        _source: &str,
        _width: f32,
        _background: Color,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        Err("no diagram".to_owned())
    }
}

struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

fn lay(doc: &aimio_markdown::document::RichDoc, editing: bool, ui: &UiState) -> LaidDoc {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let text = MockText;
    let media = MockMedia;
    let localizer = KeyLocalizer;
    let env = LayoutEnv {
        style: &style,
        text: &text,
        media: &media,
        localizer: &localizer,
        width: 700.0,
        options: DisplayOptions {
            editing,
            ..Default::default()
        },
        base_path: None,
        scale_factor: 1.0,
    };
    LayoutCache::default().layout(doc, &env, None, ui)
}

fn scene_of(laid: &LaidDoc, ui: &UiState) -> Scene {
    let localizer = KeyLocalizer;
    aimio_markdown::scene::build(laid, (0.0, 3000.0), ui, &localizer)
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
fn html_image_blocks_keep_preview_and_skip_editing() {
    // HTML 图片块：编辑态保持原图片渲染，不退化源码框；不可落入源码编辑（图片类编辑另开版）。
    let image = import("<p><img src=\"pic.png\" alt=\"Logo\"></p>\n\nTail\n").unwrap();
    let pos = DocPos {
        block: image.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(!query::caret::editable_pos(&image, &pos));
    assert!(!query::caret::editable_selection(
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
        "editing html image block must not show source: {:?}",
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
        "html image block is not editable"
    );

    // 纯文本 HTML 块仍为可编辑源码框；表格内含图片同样保持预览不退化源码。
    let mixed = import("<p>Hi <img src=\"pic.png\"></p>\n").unwrap();
    let mixed_pos = DocPos {
        block: mixed.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(!query::caret::editable_pos(&mixed, &mixed_pos));
    let mixed_edit = lay(&mixed, true, &UiState::default());
    assert!(
        !mixed_edit.blocks[0].text.contains("<img"),
        "mixed html image stays rendered: {:?}",
        mixed_edit.blocks[0].text
    );
    let text = import("<p>Hello <b>World</b></p>\n").unwrap();
    let text_pos = DocPos {
        block: text.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&text, &text_pos));
    let text_edit = lay(&text, true, &UiState::default());
    assert!(text_edit.blocks[0].text.contains("<p>Hello"));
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
    let mut open = UiState::default();
    open.block_mut(fm_id).frontmatter_open = true;
    let opened = lay(&fm, true, &open);
    let rect = query::caret_rect(&opened, &MockText, &fm_pos).expect("frontmatter source rect");
    assert!(rect.height > 1.0);
    let hit = query::caret::hit_editable_pos(
        &opened,
        &fm,
        &MockText,
        Point::new(rect.x + 4.0, rect.y + rect.height * 0.5),
    )
    .expect("click frontmatter source");
    assert_eq!(hit.block, fm_id);
    assert_eq!(hit.path, PlacePath::Text);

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

    // HTML：编辑态源码框可点击/编辑；阅读态展开预览无源码映射。
    let html = import("<p>Hello <b>World</b></p>\n\nTail\n").unwrap();
    let html_id = html.blocks[0].id;
    let html_pos = DocPos {
        block: html_id,
        path: PlacePath::Text,
        offset: 0,
    };
    assert!(query::caret::editable_pos(&html, &html_pos));
    let edit = lay(&html, true, &UiState::default());
    assert!(
        edit.blocks[0].text.contains("<p>Hello <b>World</b></p>"),
        "editing HTML renders source box: {:?}",
        edit.blocks[0].text
    );
    let hit = query::caret::hit_editable_pos(&edit, &html, &MockText, hit_point(&edit, &html_pos))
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
