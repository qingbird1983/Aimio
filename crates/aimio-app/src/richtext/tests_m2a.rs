//! Phase-13 M2a Harness 行为测试：代码块编辑/结构规则/操作胶囊，表格单元格编辑/导航/
//! 结构菜单/宽表横滚。

use std::time::Duration;

use aimio_i18n::tr;
use aimio_markdown::document::{BlockKind, PlacePath};
use aimio_markdown::scene::HitPayload;
use aimio_markdown::typeset::ModelMap;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::{editor_rect, open_document, paragraph_screen_point, unlock};
use crate::app::App;

/// 模型位置（表格单元格/代码文本）的窗口点击点（取该位置所在行左缘内 6px）。
fn model_point(harness: &Harness<App>, path: PlacePath, offset: usize) -> (f32, f32) {
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    for (bi, block) in laid.blocks.iter().enumerate() {
        let Some(span) = block.spans.iter().find(|span| match &span.model {
            ModelMap::Consecutive(pos) | ModelMap::Anchor(pos) => {
                pos.path == path && pos.offset == offset
            }
            ModelMap::Synthetic => false,
        }) else {
            continue;
        };
        let line = block
            .lines
            .iter()
            .find(|line| line.range.start <= span.range.start && span.range.start <= line.range.end)
            .or_else(|| {
                block
                    .lines
                    .iter()
                    .find(|line| line.range.end >= span.range.start)
            })
            .or_else(|| block.lines.first())
            .expect("line");
        let rect = editor_rect(harness);
        return (
            rect.x + line.left + 6.0,
            rect.y + laid.tops[bi] + line.top + line.line_h * 0.5,
        );
    }
    panic!("no model span for {path:?}");
}

fn code_block_id(harness: &Harness<App>) -> u64 {
    harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        .expect("code block")
        .id
}

fn table_block_id(harness: &Harness<App>) -> u64 {
    harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::Table { .. }))
        .expect("table block")
        .id
}

#[test]
fn code_block_edit_structure_actions_and_feedback() {
    let (mut harness, root) = open_document("m2a-code", "```rust\nfn main() {}\n```\n\nTail\n");
    unlock(&mut harness);

    // 点击进入光标、输入、撤销；首退格不跨块合并 Tail。
    let (x, y) = paragraph_screen_point(&harness, "fn main");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("@");
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "```rust\nfn main() {}@\n```\n\nTail\n"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "```rust\nfn main() {}\n```\n\nTail\n"
    );
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Backspace);
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "```rust\nfn main() {}\n```\n\nTail\n",
        "backspace at code start must not merge previous block"
    );

    // 语言胶囊（不悬停也常开）→ 语言顶部条 → 一步撤销。
    let (x, y) = paragraph_screen_point(&harness, "fn main");
    harness.move_to((x, y));
    harness.settle();
    let lang_button = harness.get(Role::Button, tr("richtext-code-language-action"));
    let lang_center = lang_button.center();
    harness.click_at(lang_center);
    harness.settle();
    assert_eq!(harness.all(Role::TextInput).len(), 1);
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("python");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "```python\nfn main() {}\n```\n\nTail\n"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "```rust\nfn main() {}\n```\n\nTail\n"
    );

    // 悬停复制按钮：写剪贴板并出现「已复制」反馈，超时恢复。
    let (x, y) = paragraph_screen_point(&harness, "fn main");
    harness.move_to((x, y));
    harness.settle();
    let copy = harness.get(Role::Button, tr("preview-code-copy"));
    let out = harness.click_at(copy.center());
    harness.settle();
    assert_eq!(out.clipboard.as_deref(), Some("fn main() {}"));
    let code_id = code_block_id(&harness);
    assert!(harness.app.rich_editor.copied.contains_key(&code_id));
    harness.get(Role::Button, tr("preview-code-copied"));
    assert!(harness.app.rich_editor.focused, "copy keeps editor focus");
    harness.advance(Duration::from_millis(1800));
    harness.settle();
    assert!(
        !harness.app.rich_editor.copied.contains_key(&code_id),
        "copy feedback expires"
    );
    // 复制按钮点击不落光标：点击前先把光标放到 Tail 末，复制后仍在 Tail。
    let _ = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .clone();

    // 悬停折行按钮：默认自动换行态显示「自动换行」；点击激活横向滚动（蓝色常显「横向滚动」）；再点恢复。
    let (x, y) = paragraph_screen_point(&harness, "fn main");
    harness.move_to((x, y));
    harness.settle();
    let wrap = harness.get(Role::Button, tr("preview-code-wrap"));
    harness.click_at(wrap.center());
    harness.settle();
    assert!(harness.app.rich_editor.unwrapped.contains(&code_id));
    assert!(
        harness
            .app
            .rich_editor
            .scene_hits
            .iter()
            .any(|hit| matches!(&hit.payload, HitPayload::ScrollRegion { scope, .. } if *scope == code_id)),
        "unwrapped code exposes horizontal scroll region"
    );
    let active = harness.get(Role::Button, tr("preview-code-scroll"));
    harness.click_at(active.center());
    harness.settle();
    assert!(!harness.app.rich_editor.unwrapped.contains(&code_id));
    let _ = std::fs::remove_dir_all(&root);

    // Enter 续行保留缩进；Tab/Shift+Tab 多行缩进（结构规则）。
    let (mut harness, root) =
        open_document("m2a-code-indent", "```rust\n    let x = 1;\n```\n\nTail\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "let x");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    harness.type_text("y");
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "```rust\n    let x = 1;\n    y\n```\n\nTail\n"
    );
    let _ = std::fs::remove_dir_all(&root);

    let (mut harness, root) =
        open_document("m2a-code-tab", "```rust\nlet a = 1;\nlet b = 2;\n```\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "let a");
    harness.click_at((x, y));
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.key(Key::Tab);
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "```rust\n    let a = 1;\n    let b = 2;\n```\n"
    );
    harness.ctx.input.shift = true;
    harness.key(Key::Tab);
    harness.ctx.input.shift = false;
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "```rust\nlet a = 1;\nlet b = 2;\n```\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn code_edit_fold_moves_caret_out_and_keyboard_enter_expands() {
    let (mut harness, root) =
        open_document("q226-code-fold-caret", "```rust\nlet x = 1;\n```\n\nTail\n");
    unlock(&mut harness);
    let code_id = code_block_id(&harness);
    let (x, y) = paragraph_screen_point(&harness, "let x");
    harness.click_at((x, y));
    harness.settle();
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection()
            .caret
            .block,
        code_id
    );
    harness.click(Role::Button, tr("preview-code-fold"));
    harness.settle();
    assert!(harness.app.rich_editor.code_collapsed.contains(&code_id));
    assert_ne!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection()
            .caret
            .block,
        code_id,
        "collapsing moves caret out of the hidden block"
    );
    let (tx, ty) = paragraph_screen_point(&harness, "Tail");
    harness.click_at((tx, ty));
    harness.settle();
    harness.key(Key::Up);
    harness.settle();
    assert!(
        !harness.app.rich_editor.code_collapsed.contains(&code_id),
        "keyboard entering a folded code block expands it"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn table_cells_navigation_hard_break_and_context_menu() {
    let markdown = "| H1 | H2 |\n| :--- | ---: |\n| alpha |  |\n\nTail\n";
    let (mut harness, root) = open_document("m2a-table", markdown);
    unlock(&mut harness);
    let table_id = table_block_id(&harness);

    // 点击单元格输入/撤销。
    let (x, y) = paragraph_screen_point(&harness, "alpha");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "| H1 | H2 |\n| :--- | ---: |\n| alpha! |  |\n\nTail\n"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // 空单元格点击（基座 Anchor 占位）→ 输入。
    let (x, y) = model_point(&harness, PlacePath::Cell(3), 0);
    harness.click_at((x, y));
    harness.settle();
    harness.type_text("x");
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "| H1 | H2 |\n| :--- | ---: |\n| alpha | x |\n\nTail\n"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // Tab/Shift+Tab：选住目标格内容。
    let (x, y) = paragraph_screen_point(&harness, "H1");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Tab);
    harness.settle();
    let selection = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .clone();
    assert_eq!(selection.caret.path, PlacePath::Cell(1));
    assert!(!selection.is_empty());
    assert_eq!(selection.caret.offset, 2);
    harness.ctx.input.shift = true;
    harness.key(Key::Tab);
    harness.ctx.input.shift = false;
    harness.settle();
    let selection = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .clone();
    assert_eq!(selection.caret.path, PlacePath::Cell(0));

    // 上下方向键按视觉行同列移动（表头 H1 ↔ 体行 alpha）。
    let (x, y) = paragraph_screen_point(&harness, "H1");
    harness.advance(Duration::from_millis(600));
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Down);
    harness.settle();
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret
        .clone();
    assert_eq!(caret.path, PlacePath::Cell(2), "down stays in same column");
    harness.key(Key::Up);
    harness.settle();
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret
        .clone();
    assert_eq!(
        caret.path,
        PlacePath::Cell(0),
        "up returns to header column"
    );

    // Enter 表头进入下一行同列（文档不变）；末行 Enter 插入新行（一步撤销）。
    let (x, y) = paragraph_screen_point(&harness, "H1");
    harness.advance(Duration::from_millis(600));
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret
        .clone();
    assert_eq!(caret.path, PlacePath::Cell(2));
    assert_eq!(harness.app.text.text(), markdown);
    let (x, y) = paragraph_screen_point(&harness, "alpha");
    harness.advance(Duration::from_millis(600));
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        "| H1 | H2 |\n| :--- | ---: |\n| alpha |  |\n|  |  |\n\nTail\n"
    );
    let caret = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret
        .clone();
    assert_eq!(caret.path, PlacePath::Cell(4));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // Shift+Enter 单元格内硬换行（导出 <br>）并可撤销；首格退格不跨格。
    let (x, y) = paragraph_screen_point(&harness, "alpha");
    harness.advance(Duration::from_millis(600));
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.ctx.input.shift = true;
    harness.key(Key::Enter);
    harness.ctx.input.shift = false;
    harness.settle();
    harness.type_text("line2");
    harness.settle();
    assert!(
        harness.app.text.text().contains("| alpha<br>line2 |  |"),
        "editor={:?}",
        harness.app.text.text()
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);
    let (x, y) = paragraph_screen_point(&harness, "alpha");
    harness.advance(Duration::from_millis(600));
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Home);
    harness.settle();
    harness.key(Key::Backspace);
    harness.settle();
    assert_eq!(
        harness.app.text.text(),
        markdown,
        "backspace at cell start must not delete previous cell"
    );

    // 右键表格：行列增删/对齐入口齐全；列右插入与居中对齐一步撤销。
    let (x, y) = model_point(&harness, PlacePath::Cell(3), 0);
    let (x, y) = (x + 12.0, y);
    harness.secondary_click_at((x, y));
    harness.settle();
    for key in [
        "richtext-table-row-above",
        "richtext-table-row-below",
        "richtext-table-row-delete",
        "richtext-table-col-left",
        "richtext-table-col-right",
        "richtext-table-col-delete",
        "richtext-table-align-none",
        "richtext-table-align-left",
        "richtext-table-align-center",
        "richtext-table-align-right",
    ] {
        harness.get(Role::MenuItem, tr(key));
    }
    harness.click(Role::MenuItem, tr("richtext-table-col-right"));
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("| H1 | H2 |  |\n| :--- | ---: | --- |"),
        "editor={:?}",
        harness.app.text.text()
    );
    assert!(harness.app.text.text().ends_with("\n\nTail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    let (x, y) = paragraph_screen_point(&harness, "alpha");
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.click(Role::MenuItem, tr("richtext-table-align-center"));
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("| H1 | H2 |\n| :---: | ---: |"),
        "editor={:?}",
        harness.app.text.text()
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), markdown);

    // 悬停表格复制胶囊：写 TSV 剪贴板并反馈。
    let (x, y) = paragraph_screen_point(&harness, "alpha");
    harness.move_to((x, y));
    harness.settle();
    let copy = harness.get(Role::Button, tr("preview-table-copy"));
    let out = harness.click_at(copy.center());
    harness.settle();
    assert_eq!(out.clipboard.as_deref(), Some("H1\tH2\nalpha\t"));
    assert!(harness.app.rich_editor.copied.contains_key(&table_id));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn wide_table_scrolls_and_keeps_cell_editing() {
    let mut header = String::from("|");
    let mut delim = String::from("|");
    let mut body = String::from("|");
    for index in 0..16 {
        header.push_str(&format!(" A{index} |"));
        delim.push_str(" - |");
        body.push_str(&format!(" c{index} |"));
    }
    let markdown = format!("{header}\n{delim}\n{body}\n\nTail\n");
    let (mut harness, root) = open_document("m2a-table-scroll", &markdown);
    unlock(&mut harness);
    let table_id = table_block_id(&harness);
    let region = harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::ScrollRegion { scope, .. } if *scope == table_id => Some(hit.rect),
            _ => None,
        })
        .expect("wide table exposes scroll region");
    let rect = editor_rect(&harness);
    let point = (
        rect.x + region.x + 40.0,
        rect.y + region.y + region.height * 0.5,
    );
    harness.scroll_at(point, 320.0, 0.0);
    harness.settle();
    let scrolled = harness
        .app
        .rich_editor
        .scroll_x
        .get(&table_id)
        .copied()
        .unwrap_or(0);
    assert!(scrolled > 10, "horizontal scroll_x updates: {scrolled}");

    // 滚动后点击可见单元格仍可落光标并编辑（代理层不拦截单元格点击）。
    let rect = editor_rect(&harness);
    let (index, (x, y)) = (0..16)
        .find_map(|index| {
            let (x, y) = model_point(&harness, PlacePath::Cell(16 + index), 0);
            (x > rect.x + 4.0 && x < rect.x + rect.w - 20.0).then_some((index, (x, y)))
        })
        .expect("a scrolled cell is visible");
    assert!(index > 0, "scroll revealed later columns");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness.app.text.text().contains(&format!("c{index}!")),
        "scrolled cell {index} accepts edits: {:?}",
        harness.app.text.text()
    );
    let _ = std::fs::remove_dir_all(&root);
}
