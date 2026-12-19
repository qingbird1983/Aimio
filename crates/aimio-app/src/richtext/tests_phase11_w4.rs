//! Phase-11 W4 Harness 行为测试：剪贴板 Markdown/TSV 复制粘贴、代码块 pill/复制、
//! 行内公式浮层与图片/引用图面板、callout 面板与引用转换、frontmatter 展开/编辑/折叠。

use aimio_i18n::tr;
use aimio_richtext::{DocPos, InlineObject};
use cpui::{FontSystem, Key, Shortcut};
use cpui_test::{Harness, Role};

use super::display::DisplayKind;
use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use super::{chrome, clipboard};
use crate::app::App;

fn click_block(harness: &mut Harness<App>, needle: &str) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
}

fn fonts() -> FontSystem {
    FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts")
}

fn window_point(harness: &Harness<App>, x: f32, y: f32) -> (f32, f32) {
    let rect = editor_rect(harness);
    (rect.x + x, rect.y + y - harness.app.rich_editor.view_offset)
}

/// 行内对象 run 的起点、终点偏移与几何矩形（内容坐标）。
fn object_hit(
    harness: &Harness<App>,
    matcher: impl Fn(&InlineObject) -> bool,
) -> (DocPos, usize, (f32, f32, f32, f32)) {
    let state = &harness.app.rich_editor;
    let block = state
        .blocks
        .iter()
        .find(|block| {
            block
                .runs
                .iter()
                .any(|run| run.marks.inline.as_ref().is_some_and(&matcher))
        })
        .expect("object block");
    let run = block
        .runs
        .iter()
        .find(|run| run.marks.inline.as_ref().is_some_and(&matcher))
        .expect("object run");
    let pos = DocPos {
        block: block.id,
        path: block.path.clone(),
        offset: run.range.start,
    };
    let rect = chrome::object_rect_state(state, &pos, &fonts()).expect("object rect");
    (pos, run.range.end, rect)
}

fn click_object(harness: &mut Harness<App>, matcher: impl Fn(&InlineObject) -> bool) {
    let (_, _, (x, y, w, h)) = object_hit(harness, matcher);
    let point = window_point(harness, x + w * 0.5, y + h * 0.5);
    harness.click_at(point);
    harness.settle();
}

#[test]
fn clipboard_copy_markdown_and_paste_structured_or_plain() {
    let markdown = "# Head\n\nAlpha **bold** end.\n\nTail\n";
    let (mut harness, root) = open_document("w4-copy", markdown);
    unlock(&mut harness);
    click_block(&mut harness, "Alpha");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    let copied = harness
        .shortcut(Shortcut::command('c'))
        .clipboard
        .expect("copy puts markdown on the clipboard");
    assert!(copied.contains("# Head"), "copied={copied:?}");
    assert!(copied.contains("**bold**"), "copied={copied:?}");
    assert!(copied.ends_with("Tail"), "copied={copied:?}");
    let _ = std::fs::remove_dir_all(&root);

    // 结构化 Markdown 列表粘贴 → 列表块；一步撤销恢复原文。
    let source = "Head\n\nTail\n";
    let (mut harness, root) = open_document("w4-paste-md", source);
    unlock(&mut harness);
    click_block(&mut harness, "Head");
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.text.push_str("- one\n- two\n");
    harness.shortcut(Shortcut::command('v'));
    harness.settle();
    assert!(
        harness.app.editor.contains("- one\n- two"),
        "editor={:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, source);

    // TSV 网格粘贴 → GFM 表格。
    click_block(&mut harness, "Head");
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.text.push_str("A\tB\n1\t2");
    harness.shortcut(Shortcut::command('v'));
    harness.settle();
    assert!(
        harness.app.editor.contains("| A | B |"),
        "editor={:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.contains("| 1 | 2 |"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, source);

    // 普通多行纯文本回退：保持硬换行/分段规则（不识别为结构）。
    click_block(&mut harness, "Head");
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.text.push_str("first line\nsecond line");
    harness.shortcut(Shortcut::command('v'));
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "Headfirst line  \nsecond line\n\nTail\n"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, source);

    // 粘贴为纯文本强制字面（不经结构化解析）：列表记号保留为普通文本。
    click_block(&mut harness, "Head");
    harness.key(Key::End);
    harness.settle();
    assert!(clipboard::paste_clipboard(
        &mut harness.app,
        "- a\n- b",
        true
    ));
    harness.app.sync_rich_to_app();
    harness.settle();
    assert!(
        harness.app.editor.contains("\\- a") && harness.app.editor.contains("\\- b"),
        "plain paste keeps literal markers: {:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);

    // 源码框内粘贴：结构化文本按源字符串插入（代码块/公式块不解析为块）。
    let (mut harness, root) = open_document("w4-paste-source", "```rust\nlet a;\n```\n");
    unlock(&mut harness);
    click_block(&mut harness, "let a;");
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.text.push_str("- x\n- y");
    harness.shortcut(Shortcut::command('v'));
    harness.settle();
    assert!(
        harness.app.editor.contains("- x\n- y"),
        "code source got literal paste: {:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.starts_with("```rust\nlet a;"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn code_block_pill_copy_button_and_menu() {
    let markdown = "```rust\nfn main() {}\n```\n\nTail\n";
    let (mut harness, root) = open_document("w4-code-chrome", markdown);
    unlock(&mut harness);
    let state = &harness.app.rich_editor;
    let index = state
        .blocks
        .iter()
        .position(|block| block.kind == DisplayKind::Code)
        .expect("code block");
    let block = &state.blocks[index];
    let layout = &state.cache.get(&block.key).expect("layout").layout;
    let pill = layout.chrome_pill.expect("pill rect");
    let copy = layout.chrome_copy.expect("copy rect");
    let origin_x = state.col_x + layout.card_x;
    let origin_y = state.ys[index];
    let copy_pt = window_point(
        &harness,
        origin_x + copy.x + copy.w * 0.5,
        origin_y + copy.y + copy.h * 0.5,
    );
    let pill_pt = window_point(
        &harness,
        origin_x + pill.x + pill.w * 0.5,
        origin_y + pill.y + pill.h * 0.5,
    );
    let id = block.own_id;
    let out = harness.press_at(copy_pt);
    harness.release_at(copy_pt);
    harness.settle();
    assert!(
        out.clipboard
            .as_deref()
            .is_some_and(|text| text.contains("fn main")),
        "copy button copies code: {:?}",
        out.clipboard
    );
    let (copied_id, until) = harness
        .app
        .rich_editor
        .copied_code
        .expect("copied state recorded");
    assert_eq!(copied_id, id);
    assert!(until > 0);

    // 语言 pill 点击 → 语言面板预填当前语言 → 改 python。
    harness.click_at(pill_pt);
    harness.settle();
    assert!(
        harness.app.rich_editor.lang_edit.is_some(),
        "pill opens language panel"
    );
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("python");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(harness.app.editor.starts_with("```python\nfn main() {}"));
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 右键菜单「复制代码」。
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "fn main");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-code-copy-action"));
    harness.click(Role::MenuItem, tr("richtext-code-copy-action"));
    harness.settle();
    assert!(harness.app.rich_editor.copied_code.is_some());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn inline_math_popup_and_image_ref_panels() {
    let markdown =
        "Use $x^2$ and ![alt](pic.png) and ![r][ref].\n\n[ref]: https://e.test/pic.png\n";
    let (mut harness, root) = open_document("w4-inline", markdown);
    unlock(&mut harness);

    // 点击公式胶囊 → 锚定浮层（TeX 输入 + 实时预览），改 TeX 应用一步撤销。
    click_object(&mut harness, |object| {
        matches!(object, InlineObject::Math(_))
    });
    assert!(
        harness.app.rich_editor.math_edit.is_some(),
        "clicking math chip opens popup"
    );
    assert_eq!(harness.all(Role::TextInput).len(), 1, "math popup input");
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
    assert_eq!(
        harness.app.editor,
        "Use $a+b$ and ![alt](pic.png) and ![r][ref].\n\n[ref]: https://e.test/pic.png\n"
    );
    assert!(harness.app.rich_editor.math_edit.is_none());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // Esc 取消不改文档。
    click_object(&mut harness, |object| {
        matches!(object, InlineObject::Math(_))
    });
    assert!(harness.app.rich_editor.math_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();
    assert!(
        harness.app.rich_editor.math_edit.is_none(),
        "Esc closes math popup"
    );
    assert_eq!(harness.app.editor, markdown);

    // 对象选区按 Enter 打开公式浮层（不改选区/不拆段）。
    let (math_pos, math_end, _) =
        object_hit(&harness, |object| matches!(object, InlineObject::Math(_)));
    let end = DocPos {
        offset: math_end,
        ..math_pos.clone()
    };
    {
        let editor = harness.app.rich_editor.editor.as_mut().unwrap();
        editor.select(math_pos.clone(), end);
    }
    harness.settle();
    assert!(
        chrome::selected_object(&harness.app).is_some(),
        "selection covers object"
    );
    assert!(
        harness.app.rich_editor.focused,
        "canvas focused before Enter"
    );
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.rich_editor.math_edit.is_some(),
        "Enter on object selection opens editor"
    );
    assert_eq!(harness.app.editor, markdown);
    harness.key(Key::Escape);
    harness.settle();

    // 点击行内图片胶囊 → 三字段（url/alt/title）；修改 title 后往返。
    click_object(&mut harness, |object| {
        matches!(object, InlineObject::Image { .. })
    });
    assert_eq!(harness.all(Role::TextInput).len(), 3, "image url/alt/title");
    let inputs = harness.all(Role::TextInput);
    let alt_pt = inputs[1].center();
    let title_pt = inputs[2].center();
    harness.click_at(alt_pt);
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("new alt");
    harness.settle();
    harness.click_at(title_pt);
    harness.settle();
    harness.type_text("Title");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.editor.contains("![new alt](pic.png \"Title\")"),
        "editor={:?}",
        harness.app.editor
    );

    // 点击引用图胶囊 → 标识/label/alt 面板；改标识与 alt。
    click_object(&mut harness, |object| {
        matches!(object, InlineObject::ImageRef { .. })
    });
    assert!(
        harness.app.rich_editor.image_edit.is_some(),
        "clicking image ref opens panel"
    );
    assert_eq!(harness.all(Role::TextInput).len(), 3, "image ref fields");
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("newref");
    harness.settle();
    let inputs = harness.all(Role::TextInput);
    harness.click_at(inputs[1].center());
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("new alt");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.editor.contains("![new alt][newref]"),
        "editor={:?}",
        harness.app.editor
    );

    // 右键菜单仍提供编辑入口。
    click_object(&mut harness, |object| {
        matches!(object, InlineObject::Math(_))
    });
    harness.key(Key::Escape);
    harness.settle();
    let (_, _, (x, y, _, _)) = object_hit(&harness, |object| {
        matches!(object, InlineObject::Image { .. })
    });
    let point = window_point(&harness, x + 4.0, y + 4.0);
    harness.secondary_click_at(point);
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-image-edit"));
    harness.get(Role::MenuItem, tr("richtext-inline-math-edit"));
    harness.key(Key::Escape);
    harness.settle();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn callout_panel_edits_and_converts_plain_quote() {
    let markdown = "> [!NOTE] Old title\n> body\n\n> plain quote\n";
    let (mut harness, root) = open_document("w4-callout", markdown);
    unlock(&mut harness);
    let click_head = |harness: &mut Harness<App>| {
        let point = {
            let state = &harness.app.rich_editor;
            let index = state
                .blocks
                .iter()
                .position(|block| block.kind == DisplayKind::CalloutHead)
                .expect("callout head");
            let block = &state.blocks[index];
            let layout = &state.cache.get(&block.key).expect("layout").layout;
            let rect = editor_rect(harness);
            (
                rect.x + state.col_x + layout.text_x + 6.0,
                rect.y + state.ys[index] + layout.line_h * 0.5 - state.view_offset,
            )
        };
        harness.click_at(point);
        harness.settle();
    };
    click_head(&mut harness);
    assert!(
        harness.app.rich_editor.callout_edit.is_some(),
        "clicking callout head opens panel"
    );
    assert_eq!(harness.all(Role::RadioGroup).len(), 1);
    harness.click(Role::RadioButton, tr("richtext-callout-warning"));
    harness.settle();
    harness.click(Role::TextInput, tr("richtext-callout-title-placeholder"));
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("New title");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.editor,
        "> [!WARNING] New title\n> body\n\n> plain quote\n"
    );
    assert!(harness.app.rich_editor.callout_edit.is_none());
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 清除（无 → 普通引用，头标题消失）。
    click_head(&mut harness);
    harness.click(Role::RadioButton, tr("richtext-callout-none"));
    harness.settle();
    harness.click(Role::Button, tr("richtext-link-apply"));
    harness.settle();
    assert!(
        !harness.app.editor.contains("[!"),
        "callout cleared: {:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.starts_with("> body\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 普通引用右键「转为提示块 ▸ 提示」。
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "plain quote");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-callout-convert"));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-callout-tip"));
    harness.settle();
    assert!(
        harness.app.editor.contains("> [!TIP]"),
        "quote converted to callout: {:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.contains("plain quote"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // callout 正文右键「编辑提示块…」入口。
    let (x, y) = paragraph_point(&harness, "body");
    harness.secondary_click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-callout-edit"));
    harness.click(Role::MenuItem, tr("richtext-callout-edit"));
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_none());
    let _ = std::fs::remove_dir_all(&root);
}
