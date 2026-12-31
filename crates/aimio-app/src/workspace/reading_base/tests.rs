//! 阅读基座行为回归（覆盖层交互 / 选择 / 公式与脚注 / 链接 hover / 图表 / 图片）。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_markdown::document::BlockKind;
use cpui::Shortcut;
use cpui::accesskit::Role;
use cpui_test::{Harness, Setup};

const IMAGE: &str =
    "![图标描述](brand.png \"标题\")\n\n行内图片 ![x](brand.png) 结尾。\n\n![无题注](brand.png)\n";

pub(super) fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-w2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, markdown).unwrap();
    if markdown.contains("brand.png") {
        let source =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio.png");
        std::fs::copy(source, root.join("brand.png")).unwrap();
    }
    (root, path)
}

pub(super) fn open_doc(
    tag: &str,
    markdown: &str,
    width: u32,
    height: u32,
) -> (Harness<crate::app::App>, PathBuf) {
    let (root, path) = write_doc(tag, markdown);
    let setup = Setup::new()
        .size(width, height)
        .theme(crate::theme(false))
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = Harness::with(
        setup,
        crate::boot::offscreen("preview", Some(path), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = None;
    wait_loaded(&mut harness);
    (harness, root)
}

pub(super) fn wait_loaded(harness: &mut Harness<crate::app::App>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !harness.app.units_ready {
        assert!(Instant::now() < deadline, "document parse timeout");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
}

#[test]
fn base_renders_formula_and_mermaid_roles() {
    let markdown =
        "行内公式 $a^2 + b^2$ 在此。\n\n$$\nE = mc^2\n$$\n\n```mermaid\ngraph TD\nA-->B\n```\n";
    let (harness, root) = open_doc("roles", markdown, 1000, 1000);
    assert!(
        harness.app.base_reading.last_layout.is_some(),
        "base reading path should be active"
    );
    let names: Vec<String> = harness
        .all(Role::Image)
        .into_iter()
        .filter_map(|e| e.name().map(str::to_owned))
        .collect();
    assert!(
        names.iter().any(|n| n.contains("$a^2 + b^2$")),
        "inline formula role missing: {names:?}"
    );
    assert!(
        names.iter().any(|n| n.starts_with("formula:")),
        "block formula role missing: {names:?}"
    );
    assert!(
        names.iter().any(|n| n.starts_with("mermaid:")),
        "mermaid role missing: {names:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_selection_copy_and_double_click_work() {
    let markdown = "# 标题\n\n段落文本 复制我 结尾。\n";
    let (mut harness, root) = open_doc("select", markdown, 1000, 600);
    let label = harness
        .all(Role::Label)
        .into_iter()
        .find(|e| e.name().is_some_and(|n| n.contains("段落文本")))
        .expect("paragraph label");
    let rect = label.rect();
    let y = rect.y + rect.h * 0.5;
    harness.drag_at((rect.x + 1.0, y), (rect.x + rect.w - 1.0, y));
    let copied = harness
        .shortcut(Shortcut::command('c'))
        .clipboard
        .unwrap_or_default();
    assert!(
        copied.contains("段落文本") && copied.contains("结尾"),
        "drag selection copy: {copied:?}"
    );
    // Phase-29：阅读页选区写入文档会话唯一 SourceSelection（源字节），不再由 ReadingBase 持有。
    let editor = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich session");
    assert!(
        !editor.selection.is_empty(),
        "reading drag writes session selection"
    );
    assert_eq!(
        harness.app.text.selection(),
        editor.selection,
        "reading selection is the canonical session selection"
    );
    let slice = &editor.doc.source[editor.selection.range()];
    assert!(
        slice.contains("段落文本"),
        "source selection slice: {slice:?}"
    );
    // 双击选词：在“复制我”的中点双击。
    let probe = harness
        .all(Role::Label)
        .into_iter()
        .find(|e| e.name().is_some_and(|n| n.contains("段落文本")))
        .map(|e| e.rect())
        .unwrap_or(rect);
    let x_word = probe.x + probe.w * 0.45;
    harness.click_at((x_word, y));
    harness.click_at((x_word, y));
    let word = harness
        .shortcut(Shortcut::command('c'))
        .clipboard
        .unwrap_or_default();
    assert!(!word.is_empty(), "double click should select a word");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn reading_selection_survives_unlock_into_editing() {
    let markdown = "# 标题\n\n段落文本 复制我 结尾。\n";
    let (mut harness, root) = open_doc("unlock-selection", markdown, 1000, 600);
    let rect = harness
        .all(Role::Label)
        .into_iter()
        .find(|e| e.name().is_some_and(|n| n.contains("段落文本")))
        .expect("paragraph label")
        .rect();
    let y = rect.y + rect.h * 0.5;
    harness.drag_at((rect.x + 1.0, y), (rect.x + rect.w - 1.0, y));
    let before = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich session")
        .selection;
    assert!(!before.is_empty(), "reading drag writes session selection");
    harness.app.toggle_lock();
    harness.settle();
    assert!(!harness.app.page_locked, "unlocks into editing mode");
    let editor = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("rich session");
    assert_eq!(
        editor.selection, before,
        "unlock keeps the canonical selection"
    );
    assert_eq!(
        editor.doc_selection().caret.block,
        editor.doc.blocks[1].id,
        "selection resolves back to the clicked paragraph"
    );
    let _ = std::fs::remove_dir_all(&root);
}

pub(super) fn block_point(
    harness: &Harness<crate::app::App>,
    predicate: impl Fn(&BlockKind) -> bool,
) -> Option<(f32, f32)> {
    let origin = harness.app.base_reading.last_origin?;
    let laid = harness.app.base_reading.last_layout.as_ref()?;
    let rich = harness.app.rich_editor.editor.as_ref().map(|e| &e.doc)?;
    for (index, block) in laid.blocks.iter().enumerate() {
        let source = laid.sources.get(index).copied()?;
        let kind = &rich.blocks.get(source)?.kind;
        if predicate(kind) {
            let top = origin.1 + laid.tops[index];
            return Some((origin.0 + 80.0, top + (block.height * 0.5).min(40.0)));
        }
    }
    None
}

pub(super) fn block_height(
    harness: &Harness<crate::app::App>,
    predicate: impl Fn(&BlockKind) -> bool,
) -> f32 {
    let laid = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("layout");
    let rich = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .map(|e| &e.doc)
        .expect("rich");
    for (index, block) in laid.blocks.iter().enumerate() {
        let source = laid.sources[index];
        if predicate(&rich.blocks[source].kind) {
            return block.height;
        }
    }
    panic!("block not found");
}

#[test]
fn base_code_and_table_actions_work() {
    let markdown = "# 动作\n\n```rust\nfn main() {\n    let long = \"一条很长的代码行用来触发横向滚动与折行差异验证，长度需要明显超过正文列宽才能出现横向滚动条\";\n}\n```\n\n| 甲 | 乙 |\n| --- | --- |\n| 一 | 二 |\n";
    let (mut harness, root) = open_doc("actions", markdown, 1000, 700);
    let is_code = |k: &BlockKind| matches!(k, BlockKind::CodeBlock { .. });
    let code_pt = block_point(&harness, is_code).expect("code block");
    let height_wrapped = block_height(&harness, is_code);
    harness.move_to(code_pt);
    assert_eq!(
        harness.app.base_reading.cache.last_misses, 0,
        "hovering code must reuse cached layout (ephemeral chrome)"
    );
    harness.settle();
    let copy_label = aimio_i18n::t!("preview-code-copy").to_string();
    let wrap_label = aimio_i18n::t!("preview-code-wrap").to_string();
    let out = harness.click(Role::Button, &copy_label);
    let copied = out.clipboard.unwrap_or_default();
    assert!(copied.contains("fn main"), "code copy: {copied:?}");
    // 切换不折行：默认自动换行态点击「自动换行」，块高变小并出现横向滚动区（激活态「横向滚动」常显）。
    harness.move_to(code_pt);
    harness.settle();
    harness.click(Role::Button, &wrap_label);
    harness.settle();
    let height_unwrapped = block_height(&harness, is_code);
    assert!(
        height_unwrapped < height_wrapped,
        "unwrapped should be shorter: {height_unwrapped} vs {height_wrapped}"
    );
    // 预览模式表格隐藏右上悬停复制按钮（代码块复制保留）。
    let is_table = |k: &BlockKind| matches!(k, BlockKind::Table { .. });
    let table_pt = block_point(&harness, is_table).expect("table block");
    harness.move_to(table_pt);
    harness.settle();
    assert_eq!(
        harness.app.base_reading.cache.last_misses, 0,
        "hovering table must reuse cached layout (ephemeral chrome)"
    );
    let table_copy = aimio_i18n::t!("preview-table-copy").to_string();
    assert!(
        harness.find(Role::Button, &table_copy).is_none(),
        "preview hides table copy button"
    );
    let laid = harness.app.base_reading.last_layout.as_ref().unwrap();
    assert!(
        !laid.blocks.iter().any(|block| block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == aimio_markdown::scene::ActionKind::TableCopy)),
        "preview layout has no TableCopy chrome"
    );
    assert!(
        laid.blocks.iter().any(|block| block
            .chrome
            .iter()
            .any(|chrome| chrome.kind == aimio_markdown::scene::ActionKind::CodeCopy)),
        "preview keeps code copy chrome"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_html_table_hides_copy_icon_in_reading() {
    let markdown = "<table>\n<tr>\n<td><strong>支持 <a href=\"https://e.com/x\">Kestray</a></strong></td>\n</tr>\n</table>\n";
    let (mut harness, root) = open_doc("html-table-copy", markdown, 1000, 700);
    let table_pt =
        block_point(&harness, |k| matches!(k, BlockKind::HtmlBlock { .. })).expect("table block");
    harness.move_to(table_pt);
    harness.settle();
    let table_copy = aimio_i18n::t!("preview-table-copy").to_string();
    assert!(
        harness.find(Role::Button, &table_copy).is_none(),
        "reading HTML table hides copy button"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_frontmatter_toggle_expands_entries() {
    let markdown = "---\ntitle: Demo\nauthor: Aimio\n---\n\n正文。\n";
    let (mut harness, root) = open_doc("frontmatter", markdown, 1000, 600);
    let height_before = block_height(&harness, |k| matches!(k, BlockKind::Frontmatter { .. }));
    let expand = aimio_i18n::t!("richtext-frontmatter-expand").to_string();
    let _ = harness.click(Role::Button, &expand);
    harness.settle();
    let height_after = block_height(&harness, |k| matches!(k, BlockKind::Frontmatter { .. }));
    assert!(
        height_after > height_before + 10.0,
        "expanded frontmatter should grow: {height_after} vs {height_before}"
    );
    let laid = harness.app.base_reading.last_layout.as_ref().unwrap();
    assert!(
        laid.blocks[0].text.contains("title: Demo"),
        "expanded frontmatter uses the shared source card: {:?}",
        laid.blocks[0].text
    );
    assert!(
        harness.app.display.expanded == Some(laid.blocks[0].id),
        "preview toggle updates shared display state"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_link_hover_draws_underline_and_pill_uses_hover_color() {
    let (mut harness, root) = open_doc(
        "hover",
        "一段 [链接文字](https://example.com) 之后。\n\n```rust\nfn main() {}\n```\n",
        1000,
        600,
    );
    harness.move_to((5.0, 5.0));
    harness.settle();
    let before = harness.snapshot().pixels.clone();
    let link = harness.get(Role::Link, "链接文字").rect();
    harness.move_to((link.x + link.w * 0.5, link.y + link.h * 0.35));
    harness.settle();
    let after = harness.snapshot().pixels.clone();
    let width = harness.snapshot().width as f32;
    let mut changed = 0;
    for (index, (a, b)) in before.iter().zip(&after).enumerate() {
        let (x, y) = (index as f32 % width, index as f32 / width);
        if x >= link.x && x <= link.x + link.w && y >= link.y && y <= link.y + link.h {
            let d = (a >> 16 & 0xff)
                .abs_diff(b >> 16 & 0xff)
                .max((a >> 8 & 0xff).abs_diff(b >> 8 & 0xff))
                .max((a & 0xff).abs_diff(b & 0xff));
            if d > 8 {
                changed += 1;
            }
        }
    }
    assert!(changed > 0, "hovering a link should paint its underline");

    let code_point = block_point(&harness, |kind| matches!(kind, BlockKind::CodeBlock { .. }))
        .expect("code block");
    harness.move_to(code_point);
    harness.settle();
    let copy_label = aimio_i18n::t!("preview-code-copy").to_string();
    let copy = harness.get(Role::Button, &copy_label).rect();
    harness.move_to((copy.x + copy.w * 0.5, copy.y + copy.h * 0.5));
    harness.settle();
    let expected = aimio_markdown::render::colors::colors(false).code_pill_hover;
    // 悬停胶囊为静态 chrome：排版期算好几何/hover_fill，悬停瞬时换色由场景消费（不重排）。
    assert_eq!(
        harness.app.base_reading.action_hover.map(|(_, kind)| kind),
        Some(aimio_markdown::scene::ActionKind::CodeCopy),
        "button hover state captured"
    );
    let laid = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("layout");
    let hovered = laid.blocks.iter().any(|block| {
        block.chrome.iter().any(|chrome| {
            chrome.kind == aimio_markdown::scene::ActionKind::CodeCopy
                && chrome.hover_fill == Some(expected)
        })
    });
    assert!(
        hovered,
        "code copy chrome should carry code_pill_hover fill"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn base_footnote_jump_task_lock_and_image_lightbox() {
    let mut markdown = String::from("脚注引用[^a] 与任务：\n\n- [ ] 待办\n\n");
    for index in 0..40 {
        markdown.push_str(&format!("占位段落 {index}。\n\n"));
    }
    markdown.push_str("[^a]: 脚注正文。\n");
    let (mut harness, root) = open_doc("interact", &markdown, 1000, 600);
    let before = harness.app.source.clone();
    let checkbox = harness
        .all(Role::CheckBox)
        .into_iter()
        .next()
        .expect("task checkbox");
    let c = checkbox.rect();
    harness.click_at((c.x + c.w * 0.5, c.y + c.h * 0.5));
    harness.settle();
    assert_eq!(
        harness.app.source, before,
        "locked reading page ignores task toggles"
    );
    let link = harness
        .all(Role::Link)
        .into_iter()
        .find(|link| link.rect().y >= 48.)
        .expect("footnote link");
    let r = link.rect();
    harness.click_at((r.x + r.w * 0.5, r.y + r.h * 0.5));
    harness.advance(Duration::from_millis(500));
    assert!(
        harness.app.viewport.offset > 10.0,
        "footnote reference should jump to definition: scroll={}",
        harness.app.viewport.offset
    );
    let _ = std::fs::remove_dir_all(&root);

    let (mut harness, root) = open_doc(
        "hscroll",
        "| a | b | c | d | e | f | g |\n| - | - | - | - | - | - | - |\n| 1111 | 2222 | 3333 | 4444 | 5555 | 6666 | 7777 |\n",
        600,
        500,
    );
    let origin = harness.app.base_reading.last_origin.expect("origin");
    let laid = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("layout");
    let region = laid.blocks[0]
        .scrolls
        .first()
        .expect("wide table exposes scroll region")
        .rect;
    let point = (
        origin.0 + region.x + 40.0,
        origin.1 + laid.tops[0] + region.y + 20.0,
    );
    harness.scroll_at(point, 60.0, 0.0);
    harness.settle();
    let scroll_x = harness
        .app
        .base_reading
        .scroll_x
        .values()
        .copied()
        .max()
        .unwrap_or(0);
    assert!(
        scroll_x > 0,
        "horizontal wheel should scroll wide table: {scroll_x}"
    );
    let _ = std::fs::remove_dir_all(&root);

    let (mut harness, root) = open_doc("image-click", IMAGE, 1000, 900);
    // 本地图片改为后台解码（Q-211）：等后台任务回填后再点击真实图片。
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        harness.frame();
        if !harness.app.local_images.has_jobs() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "local image decode timed out"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.settle();
    let image = harness.get(Role::Image, "图标描述");
    let ir = image.rect();
    let at = (ir.x + ir.w * 0.5, ir.y + ir.h * 0.5);
    // 普通图单击不动作（Q-245 所有者复核修订），双击才打开查看器。
    harness.click_at(at);
    harness.settle();
    assert!(
        !harness.app.lightbox.is_open(),
        "single click on image must not open lightbox"
    );
    harness.click_at(at);
    harness.click_at(at);
    harness.settle();
    assert!(
        harness.app.lightbox.is_open(),
        "double click opens lightbox"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn wide_table_viewport_frame_keeps_left_and_right_borders() {
    let markdown = "| a | b | c | d | e | f | g |\n| - | - | - | - | - | - | - |\n| 1111 | 2222 | 3333 | 4444 | 5555 | 6666 | 7777 |\n";
    let (mut harness, root) = open_doc("wide-frame", markdown, 1280, 700);
    let origin = harness.app.base_reading.last_origin.expect("origin");
    let check_borders = |harness: &Harness<crate::app::App>, tag: &str| {
        let laid = harness.app.base_reading.last_layout.as_ref().unwrap();
        let block = &laid.blocks[0];
        let region = block
            .scrolls
            .first()
            .expect("wide table scroll region")
            .rect;
        assert!(
            block.items.iter().any(|item| matches!(
                item,
                crate::md_base::Item::Border { rect, .. }
                    if (rect.x - region.x).abs() < 0.5 && (rect.width - region.width).abs() < 0.5
            )),
            "{tag}: wide table border must span the viewport"
        );
        let snap = harness.snapshot();
        let (w, h) = (snap.width as usize, snap.height as usize);
        let y = ((origin.1 + laid.tops[0] + region.y + 30.0) as usize).min(h - 2);
        let left = (origin.0 + region.x) as usize;
        let right = (origin.0 + region.x + region.width) as usize - 1;
        let px = |x: usize| snap.pixels[y * w + x] & 0x00ff_ffff;
        assert_ne!(px(left), px(left - 1), "{tag}: left viewport border drawn");
        assert_ne!(
            px(right),
            px(right - 1),
            "{tag}: right viewport border drawn"
        );
    };
    check_borders(&harness, "initial");
    let laid = harness.app.base_reading.last_layout.as_ref().unwrap();
    let region = laid.blocks[0].scrolls.first().unwrap().rect;
    let point = (
        origin.0 + region.x + 40.0,
        origin.1 + laid.tops[0] + region.y + 20.0,
    );
    for _ in 0..30 {
        harness.scroll_at(point, 200.0, 0.0);
        harness.frame();
    }
    harness.settle();
    assert!(
        harness.app.base_reading.scroll_x.values().any(|&x| x > 0),
        "wide table scrolled"
    );
    check_borders(&harness, "scrolled");
    let _ = std::fs::remove_dir_all(&root);
}
