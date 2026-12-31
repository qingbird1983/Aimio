//! Phase-13 M1b Harness 行为测试：链接面板（新建/回显/修改/移除/引用转内联/拒绝）、
//! 行内公式浮层与行内图片/引用图面板（命中来自基座 `Scene.hits`）。

use aimio_i18n::tr;
use aimio_markdown::document::{DocPos, DocSelection, InlineObject, LinkContextMode, OBJECT_CHAR};
use aimio_markdown::scene::HitPayload;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::{editor_rect, open_document, paragraph_screen_point, unlock};
use crate::app::App;

fn click_block(harness: &mut Harness<App>, needle: &str) {
    let (x, y) = paragraph_screen_point(harness, needle);
    harness.click_at((x, y));
    harness.settle();
}

/// 基座 `Scene.hits` 中匹配对象锚点的命中中心（窗口坐标）。
fn object_hit_center(harness: &Harness<App>, test: impl Fn(&InlineObject) -> bool) -> (f32, f32) {
    let editor = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich editor");
    let hit = harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| {
            let pos = match &hit.payload {
                HitPayload::InlineObject { pos } => pos.clone(),
                HitPayload::ImageLightbox {
                    anchor: Some(pos), ..
                } => pos.clone(),
                _ => return None,
            };
            let object = editor
                .doc
                .text_at(&pos)?
                .runs
                .iter()
                .find(|run| run.range.start == pos.offset)?
                .marks
                .inline
                .clone()?;
            test(&object).then_some(hit.rect)
        })
        .expect("anchored object hit in scene");
    let rect = editor_rect(harness);
    (
        rect.x + hit.x + hit.width * 0.5,
        rect.y + hit.y + hit.height * 0.5,
    )
}

fn click_object(harness: &mut Harness<App>, test: impl Fn(&InlineObject) -> bool) {
    let (x, y) = object_hit_center(harness, test);
    harness.click_at((x, y));
    harness.settle();
}

fn object_pos(harness: &Harness<App>, test: impl Fn(&InlineObject) -> bool) -> DocPos {
    let editor = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich editor");
    let hits = &harness.app.rich_editor.scene_hits;
    hits.iter()
        .find_map(|hit| {
            let pos = match &hit.payload {
                HitPayload::InlineObject { pos } => pos.clone(),
                HitPayload::ImageLightbox {
                    anchor: Some(pos), ..
                } => pos.clone(),
                _ => return None,
            };
            let object = editor
                .doc
                .text_at(&pos)?
                .runs
                .iter()
                .find(|run| run.range.start == pos.offset)?
                .marks
                .inline
                .clone()?;
            test(&object).then_some(pos)
        })
        .expect("object position from scene hit")
}

#[test]
fn link_panel_new_edit_remove_ref_and_validation() {
    // 非空选区：预填文字，三字段 + 标题；URL 默认自动聚焦。
    let (mut harness, root) = open_document("m1b-link-sel", "Hello world\n");
    unlock(&mut harness);
    click_block(&mut harness, "Hello");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    {
        let link = harness.app.rich_editor.link_edit.as_ref().expect("panel");
        assert_eq!(link.mode, LinkContextMode::NewSelected);
        assert_eq!(link.text, "Hello world");
        assert!(link.url.is_empty());
    }
    let inputs = harness.all(Role::TextInput);
    assert_eq!(inputs.len(), 3);
    for input in &inputs {
        let rect = input.rect();
        assert!(
            rect.w > 80.0 && rect.x >= 0.0 && rect.x + rect.w <= 1300.5,
            "link panel input stays inside window: {rect:?}"
        );
    }
    harness.click(Role::TextInput, tr("richtext-link-title-label"));
    harness.settle();
    harness.type_text("Title");
    harness.settle();
    harness.click(Role::TextInput, tr("richtext-link-url-label"));
    harness.settle();
    harness.type_text("https://e.test");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "[Hello world](https://e.test \"Title\")\n"
    );
    assert!(harness.app.rich_editor.link_edit.is_none());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "Hello world\n");
    let _ = std::fs::remove_dir_all(&root);

    // 光标在已有链接内：回显、改 URL/文字、移除链接。
    let (mut harness, root) = open_document("m1b-link-edit", "[link](https://old.test \"Old\")\n");
    unlock(&mut harness);
    click_block(&mut harness, "link");
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    {
        let link = harness.app.rich_editor.link_edit.as_ref().expect("panel");
        assert_eq!(link.mode, LinkContextMode::EditExisting);
        assert_eq!(link.text, "link");
        assert_eq!(link.url, "https://old.test");
        assert_eq!(link.title, "Old");
    }
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("https://new.test");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "[link](https://new.test \"Old\")\n"
    );
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    harness.click(Role::TextInput, tr("richtext-link-text-label"));
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("renamed");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "[renamed](https://new.test \"Old\")\n"
    );
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    harness.click(Role::Button, tr("richtext-link-remove-action"));
    harness.settle();
    assert_eq!(harness.app.text.text(), "renamed\n");
    let _ = std::fs::remove_dir_all(&root);

    // 空选区新建链接：校验失败保持面板并 toast；补齐后写入。
    let (mut harness, root) = open_document("m1b-link-new", "ab\n");
    unlock(&mut harness);
    click_block(&mut harness, "ab");
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Right);
    harness.settle();
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert_eq!(
        harness.app.rich_editor.link_edit.as_ref().unwrap().mode,
        LinkContextMode::NewAtCaret
    );
    harness.type_text("https://n.test");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.get(Role::Status, tr("richtext-link-text-required"));
    assert_eq!(harness.all(Role::TextInput).len(), 3, "panel stays open");
    assert_eq!(harness.app.text.text(), "ab\n");
    harness.click(Role::TextInput, tr("richtext-link-text-label"));
    harness.settle();
    harness.type_text("NEW");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.text.text(), "a[NEW](https://n.test)b\n");
    let _ = std::fs::remove_dir_all(&root);

    // 引用链接回显 ref_target，填写 URL 后转 Inline。
    let (mut harness, root) = open_document("m1b-link-ref", "[ref][id]\n\n[id]: https://e.test\n");
    unlock(&mut harness);
    click_block(&mut harness, "ref");
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    {
        let link = harness.app.rich_editor.link_edit.as_ref().expect("panel");
        assert_eq!(link.mode, LinkContextMode::EditExisting);
        assert_eq!(link.text, "ref");
        assert_eq!(link.ref_target.as_deref(), Some("id"));
        assert!(link.url.is_empty());
    }
    harness.type_text("https://new.test");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("[ref](https://new.test)")
    );
    let _ = std::fs::remove_dir_all(&root);

    // 跨块选区拒绝并 toast，不打开面板。
    let (mut harness, root) = open_document("m1b-link-cross", "a\n\nb\n");
    unlock(&mut harness);
    click_block(&mut harness, "a");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(harness.app.rich_editor.link_edit.is_none());
    harness.get(Role::Status, tr("richtext-edit-unsupported"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn inline_math_popup_edits_cancels_and_opens_on_object_selection() {
    let markdown = "Use $x^2$ here\n";
    let (mut harness, root) = open_document("m1b-math", markdown);
    unlock(&mut harness);

    // 单击行内公式仅落光标，不弹浮层。
    click_object(&mut harness, |object| {
        matches!(object, InlineObject::Math(_))
    });
    assert!(
        harness.app.rich_editor.math_edit.is_none(),
        "single click on inline math only selects"
    );

    // 对象选区按 Enter 打开公式浮层（不改选区/不拆段）。
    let select_math = |harness: &mut Harness<App>| {
        let math_pos = object_pos(harness, |object| matches!(object, InlineObject::Math(_)));
        let end = DocPos {
            offset: math_pos.offset + OBJECT_CHAR.len_utf8(),
            ..math_pos.clone()
        };
        harness
            .app
            .rich_editor
            .editor
            .as_mut()
            .unwrap()
            .set_selection(DocSelection::new(math_pos, end));
        harness.settle();
    };
    select_math(&mut harness);
    assert!(
        harness.app.rich_editor.focused,
        "canvas focused before Enter"
    );
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.rich_editor.math_edit.is_some(),
        "Enter on object selection opens popup"
    );
    harness.get(Role::MultilineTextInput, tr("richtext-inline-math-label"));
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("a+b");
    harness.settle();
    assert_eq!(
        harness
            .app
            .rich_editor
            .math_edit
            .as_ref()
            .map(|edit| edit.tex.as_str()),
        Some("a+b")
    );
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(harness.app.text.text(), "Use $a+b$ here\n");
    assert!(harness.app.rich_editor.math_edit.is_none());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // Esc 取消不改文档。
    select_math(&mut harness);
    harness.key(Key::Enter);
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness.app.rich_editor.math_edit.is_none(),
        "Esc closes math popup"
    );
    assert_eq!(harness.app.text.text(), markdown);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn inline_image_click_no_longer_opens_bare_edit_bar() {
    let markdown =
        "Use $x^2$ and ![alt](pic.png) and ![r][ref].\n\n[ref]: https://e.test/pic.png\n";
    let (mut harness, root) = open_document("m1b-inline", markdown);
    unlock(&mut harness);

    // 点击行内图片 / 引用图不再从顶部弹出裸态编辑条；文档保持不变。
    for hits_image in [true, false] {
        click_object(&mut harness, |object| match object {
            InlineObject::Image { url, .. } if hits_image => url == "pic.png",
            InlineObject::ImageRef { identifier, .. } if !hits_image => identifier == "ref",
            _ => false,
        });
        harness.settle();
        assert!(
            harness.all(Role::TextInput).is_empty(),
            "no bare image edit bar on click"
        );
        assert_eq!(
            harness.app.text.text(),
            "Use $x^2$ and ![alt](pic.png) and ![r][ref].\n\n[ref]: https://e.test/pic.png\n"
        );
    }
    // 点击行内公式仅落光标，不再弹锚定浮层（右键「编辑公式」/对象选区 Enter 才打开）。
    click_object(&mut harness, |object| {
        matches!(object, InlineObject::Math(_))
    });
    assert!(
        harness.app.rich_editor.math_edit.is_none(),
        "inline math click only selects"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn long_math_tex_wraps_and_popup_fits_rendered_formula() {
    let long = format!("{}a+b", "x_{1}+".repeat(100));
    let markdown = format!("Use ${long}$ here\n");
    let (mut harness, root) = open_document("m1b-math-wrap", &markdown);
    unlock(&mut harness);
    let (ux, uy) = paragraph_screen_point(&harness, "Use");
    harness.click_at((ux, uy));
    harness.settle();
    let math_pos = object_pos(&harness, |object| matches!(object, InlineObject::Math(_)));
    let end = DocPos {
        offset: math_pos.offset + OBJECT_CHAR.len_utf8(),
        ..math_pos.clone()
    };
    harness
        .app
        .rich_editor
        .editor
        .as_mut()
        .unwrap()
        .set_selection(DocSelection::new(math_pos, end));
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.rich_editor.math_edit.is_some(),
        "long inline formula popup opens"
    );
    let input = harness
        .get(Role::MultilineTextInput, tr("richtext-inline-math-label"))
        .rect();
    let preview = harness
        .get(Role::Image, tr("richtext-inline-math-preview"))
        .rect();
    assert!(input.h > 50.0, "long formula wraps: {input:?}");
    assert!(
        preview.w > 600.0,
        "popup widens for wide formula: {preview:?}"
    );
    assert!(
        input.y + input.h <= preview.y + 1.0,
        "input overlaps preview"
    );
    assert!(
        preview.x >= 0.0 && preview.x + preview.w <= 1300.0,
        "preview fits window: {preview:?}"
    );
    harness.key(Key::Enter);
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_none(), "Enter submits");
    assert!(harness.app.text.text().contains(&long));
    let _ = std::fs::remove_dir_all(&root);
}
