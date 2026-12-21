//! Phase-13 M1b：行内对象锚点与场景命中、链接面板上下文查询与行内公式事务。

use std::rc::Rc;

use aimio_markdown::document::{
    BlockKind, DocPos, DocSelection, InlineObject, LinkContextMode, OBJECT_CHAR, PlacePath,
    RichEditor, import, link_context,
};
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaHandle, MediaProvider,
    TextEngine,
};
use aimio_markdown::scene::{Color, FontMetrics, FontSpec, HitPayload, Scene};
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
    fn load_image(&self, request: &ImageRequest<'_>) -> Option<ImageAsset> {
        if request.url.is_empty()
            || request.url.starts_with("http://")
            || request.url.starts_with("https://")
        {
            return None;
        }
        Some(ImageAsset {
            handle: MediaHandle::new(Rc::new(1u32)),
            width: 120.0,
            height: 60.0,
        })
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
        Some(MathAsset {
            handle: MediaHandle::new(Rc::new(2u32)),
            width: 30.0,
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
        Err("no diagram".to_owned())
    }
}

struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

fn lay(doc: &aimio_markdown::document::RichDoc) -> LaidDoc {
    let style = RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329));
    let text = MockText;
    let media = MockMedia;
    let localizer = KeyLocalizer;
    let env = LayoutEnv {
        style: &style,
        text: &text,
        media: &media,
        localizer: &localizer,
        width: 800.0,
        options: DisplayOptions {
            editing: true,
            ..Default::default()
        },
        base_path: None,
        scale_factor: 1.0,
    };
    LayoutCache::default().layout(doc, &env, None, &UiState::default())
}

fn scene_of(laid: &LaidDoc) -> Scene {
    let localizer = KeyLocalizer;
    aimio_markdown::scene::build(laid, (0.0, 3000.0), &UiState::default(), &localizer)
}

fn positions(
    doc: &aimio_markdown::document::RichDoc,
    mut test: impl FnMut(&InlineObject) -> bool,
) -> Vec<DocPos> {
    let mut out = Vec::new();
    for block in &doc.blocks {
        for run in &block.text.runs {
            if let Some(object) = &run.marks.inline
                && test(object)
            {
                out.push(DocPos {
                    block: block.id,
                    path: PlacePath::Text,
                    offset: run.range.start,
                });
            }
        }
    }
    out
}

#[test]
fn inline_objects_produce_anchored_scene_hits() {
    let markdown = "Use $x^2$ and ![alt](pic.png) and ![r][ref].\n\n![block](pic2.png)\n\n| A |\n|---|\n| ![t](pic3.png) |\n\n$$\nE = mc^2\n$$\n\n[ref]: https://e.test/pic.png\n";
    let doc = import(markdown).unwrap();
    let laid = lay(&doc);
    let scene = scene_of(&laid);

    let math_pos = positions(&doc, |object| matches!(object, InlineObject::Math(_)))
        .into_iter()
        .next()
        .expect("math object");
    let math_hit = scene
        .hits
        .iter()
        .find(|hit| matches!(&hit.payload, HitPayload::InlineObject { pos } if *pos == math_pos))
        .expect("inline math hit");
    assert!(
        math_hit.rect.width >= 30.0,
        "math hit rect={:?}",
        math_hit.rect
    );
    assert!(
        laid.blocks
            .iter()
            .flat_map(|block| &block.items)
            .any(|item| matches!(
                item,
                Item::Math {
                    anchor: Some(pos),
                    ..
                } if *pos == math_pos
            )),
        "inline math item carries anchor"
    );

    let image_pos = positions(
        &doc,
        |object| matches!(object, InlineObject::Image { url, .. } if url == "pic.png"),
    )
    .into_iter()
    .next()
    .expect("inline image object");
    assert!(
        scene.hits.iter().any(|hit| matches!(
            &hit.payload,
            HitPayload::ImageLightbox {
                anchor: Some(pos),
                ..
            } if *pos == image_pos
        )),
        "loaded inline image hit keeps model anchor"
    );

    // 远程引用图未就绪 → 占位对象仍有锚点命中，指向 ImageRef run。
    let ref_pos = positions(
        &doc,
        |object| matches!(object, InlineObject::ImageRef { identifier, .. } if identifier == "ref"),
    )
    .into_iter()
    .next()
    .expect("image ref object");
    assert!(
        scene
            .hits
            .iter()
            .any(|hit| matches!(&hit.payload, HitPayload::InlineObject { pos } if *pos == ref_pos)),
        "pending image placeholder keeps object hit"
    );

    // 独占图片块（`BlockKind::Image`）不是行内对象：无模型锚点，编辑入口留待 M2。
    assert!(
        doc.blocks
            .iter()
            .any(|block| matches!(block.kind, BlockKind::Image { .. }))
    );
    assert!(
        scene.hits.iter().any(|hit| matches!(
            &hit.payload,
            HitPayload::ImageLightbox {
                alt,
                anchor: None,
                ..
            } if alt.contains("block")
        )),
        "standalone image block carries no inline-object anchor"
    );

    // 表格单元格内图片与块公式不进入对象编辑入口（无 anchor / 无 InlineObject 命中）。
    assert!(
        laid.blocks
            .iter()
            .flat_map(|block| &block.items)
            .any(|item| matches!(
                item,
                Item::Image { anchor: None, .. } | Item::A11yImage { anchor: None, .. }
            )),
        "table image carries no editable anchor"
    );
    let math_block = doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::MathBlock { .. }))
        .expect("math block");
    assert!(
        !scene.hits.iter().any(|hit| matches!(
            &hit.payload,
            HitPayload::InlineObject { pos } if pos.block == math_block.id
        )),
        "block formula is not an inline object hit"
    );
}

#[test]
fn link_context_covers_new_existing_ref_and_rejections() {
    let doc = import("Hello world\n").unwrap();
    let id = doc.blocks[0].id;
    let pos = |offset: usize| DocPos {
        block: id,
        path: PlacePath::Text,
        offset,
    };
    let selected = link_context(&doc, &DocSelection::new(pos(0), pos(5))).expect("selection");
    assert_eq!(selected.mode, LinkContextMode::NewSelected);
    assert_eq!(selected.text, "Hello");
    assert!(selected.url.is_empty() && selected.ref_target.is_none());
    let at_caret = link_context(&doc, &DocSelection::caret(pos(0))).expect("caret");
    assert_eq!(at_caret.mode, LinkContextMode::NewAtCaret);
    assert!(at_caret.text.is_empty());

    let doc = import("[link](https://old.test \"Old\")\n").unwrap();
    let id = doc.blocks[0].id;
    let existing = link_context(
        &doc,
        &DocSelection::caret(DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 2,
        }),
    )
    .expect("existing");
    assert_eq!(existing.mode, LinkContextMode::EditExisting);
    assert_eq!(existing.text, "link");
    assert_eq!(existing.url, "https://old.test");
    assert_eq!(existing.title, "Old");
    assert_eq!(existing.ref_target, None);

    let doc = import("[ref][id]\n\n[id]: https://e.test\n").unwrap();
    let id = doc.blocks[0].id;
    let ref_link = link_context(
        &doc,
        &DocSelection::caret(DocPos {
            block: id,
            path: PlacePath::Text,
            offset: 1,
        }),
    )
    .expect("ref link");
    assert_eq!(ref_link.mode, LinkContextMode::EditExisting);
    assert_eq!(ref_link.text, "ref");
    assert!(ref_link.url.is_empty());
    assert_eq!(ref_link.ref_target.as_deref(), Some("id"));

    // 跨块选区、代码块、空白选区、含行内对象选区全部拒绝。
    let doc = import("a\n\nb\n").unwrap();
    let start = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    let end = DocPos {
        block: doc.blocks[1].id,
        path: PlacePath::Text,
        offset: 1,
    };
    assert!(link_context(&doc, &DocSelection::new(start, end)).is_err());

    let doc = import("```rs\ncode\n```\n").unwrap();
    let id = doc.blocks[0].id;
    assert!(
        link_context(
            &doc,
            &DocSelection::caret(DocPos {
                block: id,
                path: PlacePath::Text,
                offset: 1,
            })
        )
        .is_err()
    );

    let doc = import("   a\n").unwrap();
    let id = doc.blocks[0].id;
    let p = |offset: usize| DocPos {
        block: id,
        path: PlacePath::Text,
        offset,
    };
    assert!(link_context(&doc, &DocSelection::new(p(0), p(2))).is_err());

    let doc = import("a $x$ b\n").unwrap();
    let id = doc.blocks[0].id;
    let p = |offset: usize| DocPos {
        block: id,
        path: PlacePath::Text,
        offset,
    };
    assert!(link_context(&doc, &DocSelection::new(p(0), p(7))).is_err());
}

#[test]
fn rich_editor_set_inline_math_is_one_undoable_step() {
    let markdown = "Use $x^2$ here\n";
    let doc = import(markdown).unwrap();
    let id = doc.blocks[0].id;
    let offset = doc.blocks[0]
        .text
        .text
        .find(OBJECT_CHAR)
        .expect("object placeholder");
    let pos = DocPos {
        block: id,
        path: PlacePath::Text,
        offset,
    };
    let mut editor = RichEditor::new(doc);
    editor.set_inline_math(&pos, "a+b").expect("edit math");
    assert_eq!(editor.doc.export(), "Use $a+b$ here\n");
    assert!(editor.undo());
    assert_eq!(editor.doc.export(), markdown);
    assert!(!editor.undo(), "math edit is a single undo step");
}
