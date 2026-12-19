//! Phase-11 W5 Harness：编辑页无障碍与自绘控件语义复核（画布内 chrome 的透明可访问按钮、
//! 浮条/下拉、浮层面板、斜线菜单 role/label 与键盘触达）。

use std::time::Duration;

use aimio_i18n::tr;
use cpui::Key;
use cpui_test::{Harness, Role};

use super::tests::{editor_rect, open_document, paragraph_point, unlock};
use crate::app::App;

fn has_button_prefix(harness: &Harness<App>, prefix: &str) -> bool {
    harness
        .all(Role::Button)
        .iter()
        .any(|element| element.name().is_some_and(|name| name.starts_with(prefix)))
}

#[test]
fn self_drawn_chrome_exposes_accessible_buttons_and_actions() {
    let markdown = "---\ntitle: W5\n---\n\n> [!NOTE] 标题\n> 正文\n\n```rust\nfn main() {}\n```\n\nUse $x^2$ and ![alt](pic.png).\n";
    let (mut harness, root) = open_document("w5-a11y", markdown);
    unlock(&mut harness);
    let label = tr("richtext-editor-label");
    let canvas = harness.get(Role::MultilineTextInput, label);
    assert_eq!(canvas.name(), Some(label));

    // frontmatter 摘要行是展开按钮；展开后折叠按钮可点回收起。
    let expand = harness.get(Role::Button, tr("richtext-frontmatter-expand"));
    assert!(expand.rect().w > 100.0);
    harness.click(Role::Button, tr("richtext-frontmatter-expand"));
    harness.settle();
    assert_eq!(
        harness.app.rich_editor.blocks[0].kind,
        super::display::DisplayKind::Source(super::display::SourceKind::Frontmatter)
    );
    harness.get(Role::Button, tr("richtext-frontmatter-fold"));
    harness.click(Role::Button, tr("richtext-frontmatter-fold"));
    harness.settle();
    assert_eq!(
        harness.app.rich_editor.blocks[0].kind,
        super::display::DisplayKind::Frontmatter
    );

    // callout 头按钮打开编辑面板（分段控件 RadioGroup + 标题输入）。
    harness.get(Role::Button, tr("richtext-callout-edit"));
    harness.click(Role::Button, tr("richtext-callout-edit"));
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_some());
    harness.get(Role::RadioGroup, tr("richtext-callout-label"));
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.callout_edit.is_none());

    // 代码块：语言 pill 与复制按钮为可访问按钮；复制后标签切到「已复制代码」并回退。
    harness.get(Role::Button, tr("richtext-code-language-action"));
    harness.click(Role::Button, tr("richtext-code-language-action"));
    harness.settle();
    assert!(harness.app.rich_editor.lang_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();
    let copied = harness.click(Role::Button, tr("richtext-code-copy-action"));
    assert_eq!(copied.clipboard.as_deref(), Some("fn main() {}"));
    harness.settle();
    harness.get(Role::Button, tr("richtext-code-copied"));
    harness.advance(Duration::from_millis(1400));
    harness.frame();
    harness.get(Role::Button, tr("richtext-code-copy-action"));

    // 行内公式/图片胶囊为可访问按钮（名称带对象可读标签），点击打开对应编辑器。
    let math_prefix = tr("richtext-inline-math-edit");
    let image_prefix = tr("richtext-image-edit");
    assert!(has_button_prefix(&harness, math_prefix), "math chip button");
    assert!(
        has_button_prefix(&harness, image_prefix),
        "image chip button"
    );
    let math = harness
        .all(Role::Button)
        .into_iter()
        .find(|element| {
            element
                .name()
                .is_some_and(|name| name.starts_with(math_prefix))
        })
        .unwrap();
    assert!(math.name().unwrap().contains("$x^2$"));
    harness.click_at(math.center());
    harness.settle();
    assert!(harness.app.rich_editor.math_edit.is_some());
    harness.get(Role::Image, tr("richtext-inline-math-preview"));
    harness.key(Key::Escape);
    harness.settle();
    let image = harness
        .all(Role::Button)
        .into_iter()
        .find(|element| {
            element
                .name()
                .is_some_and(|name| name.starts_with(image_prefix))
        })
        .unwrap();
    harness.click_at(image.center());
    harness.settle();
    assert!(harness.app.rich_editor.image_edit.is_some());
    harness.key(Key::Escape);
    harness.settle();

    // 选区浮动条按钮与转换下拉项均有 aria 名称。
    let rect = editor_rect(&harness);
    let (x, y) = paragraph_point(&harness, "Use");
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
    harness.key(Key::Home);
    harness.settle();
    harness.ctx.input.shift = true;
    harness.key(Key::End);
    harness.ctx.input.shift = false;
    harness.settle();
    harness.get(Role::Button, tr("settings-editor-selection-bold"));
    harness.get(Role::Button, tr("richtext-menu-convert"));
    harness.click(Role::Button, tr("richtext-menu-convert"));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-target-heading-1"));
    harness.key(Key::Escape);
    harness.settle();

    // 斜杠菜单候选项暴露为 MenuItem 名称。
    harness.key(Key::Escape);
    harness.settle();
    click_paragraph_markdown(&mut harness, "Use");
    harness.key(Key::Home);
    harness.settle();
    harness.type_text("/");
    harness.settle();
    assert!(
        !harness.all(Role::MenuItem).is_empty(),
        "slash menu items expose MenuItem roles"
    );
    harness.get(Role::MenuItem, tr("richtext-target-heading-1"));
    harness.key(Key::Escape);
    harness.settle();
    let _ = std::fs::remove_dir_all(&root);
}

fn click_paragraph_markdown(harness: &mut Harness<App>, needle: &str) {
    let rect = editor_rect(harness);
    let (x, y) = paragraph_point(harness, needle);
    harness.click_at((rect.x + x, rect.y + y));
    harness.settle();
}
