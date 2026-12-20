//! W2 双路径截图对比与阅读基座行为回归（内部回退开关驱动）。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_richtext::BlockKind;
use cpui::Shortcut;
use cpui::accesskit::Role;
use cpui_test::{Harness, Setup};

const CORPUS: &str = "# 标题一\n\n普通段落，包含 **粗体**、*斜体*、~~删除线~~、`行内代码`、==高亮== 与 [链接](https://example.com)。一段足够长的文字用来触发折行并在不同宽度下产生不同的行数，看看两种排版是否一致。\n\n## 二级标题\n\n- 列表项一\n- 列表项二\n  - 嵌套项甲\n  - 嵌套项乙\n- [ ] 未完成任务\n- [x] 已完成任务\n\n1. 有序一\n2. 有序二\n\n> 引用段落第一行\n>\n> 引用段落第二段\n\n---\n\n| 列一 | 列二 | 列三 |\n| --- | :---: | ---: |\n| 甲 | 乙乙 | 丙丙丙 |\n| 短 | 稍长的单元格内容 | 尾部 |\n\n```rust\nfn main() {\n    let value = 42;\n    println!(\"value = {value}\");\n}\n```\n\n脚注引用[^a]。\n\n[^a]: 脚注一正文。\n\n<div align=\"center\">居中的 HTML 文本</div>\n\n<table><tr><th>甲</th><th>乙</th></tr><tr><td>一</td><td>二</td></tr></table>\n";

const COMPLEX: &str = "---\ntitle: Demo\nauthor: Aimio\n---\n\n> [!NOTE] 提示标题\n> 提示块正文第一段。\n>\n> 提示块正文第二段。\n\n脚注引用[^a]与第二个[^b]。\n\n[^a]: 脚注一正文。\n[^b]: 脚注二正文，带 `code`。\n\n行内公式 $a^2 + b^2 = c^2$ 在段落中。\n\n$$\nE = mc^2\n$$\n\n<div align=\"center\">居中的 HTML 文本</div>\n\n<table><tr><th>甲</th><th>乙</th></tr><tr><td>一</td><td>二</td></tr></table>\n\n引用式链接 [docs][d] 与图略。\n\n[d]: https://example.com/docs\n";

const EXTRA: &str = "# Extra\n\n键帽 <kbd>Ctrl</kbd> 与下标 H<sub>2</sub>O 与上标 x<sup>2</sup> 在段落中，后面跟着长文字确保折行行为与预览一致需要足够长才能跨越多行显示。\n\n再次引用[^a]以及未定义引用[^missing]。\n\n> [!WARNING]\n> Callout 内嵌列表：\n>\n> - 项一\n> - 项二\n>\n> 以及后续段落。\n\n> 外层引用\n>\n> > 内层引用\n>\n> 外层尾段\n\n- 任务一 [ ]\n- 任务二 [x]\n- 嵌套\n  - 深层项\n\n```python\ndef add(a, b):\n    return a + b\n\nprint(add(1, 2))\n```\n\n```mermaid\ngraph TD\nA-->B\nB-->C\n```\n\n| 左 | 中 | 右 |\n|:---|:---:|---:|\n| 甲<br>乙 | `code` | [link](https://example.com) |\n\n<div align=\"center\">\n\n居中段落一\n\n</div>\n\n左对齐段落。\n\n[^a]: 脚注一正文。\n";

const IMAGE: &str =
    "![图标描述](brand.png \"标题\")\n\n行内图片 ![x](brand.png) 结尾。\n\n![无题注](brand.png)\n";

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-w2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, markdown).unwrap();
    if markdown.contains("brand.png") {
        let source =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
        std::fs::copy(source, root.join("brand.png")).unwrap();
    }
    (root, path)
}

fn open_doc(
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
    harness.app.config_file = None;
    wait_loaded(&mut harness);
    (harness, root)
}

fn wait_loaded(harness: &mut Harness<crate::app::App>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while harness.app.source_doc.is_none() {
        assert!(Instant::now() < deadline, "document parse timeout");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
}

fn render_shot(
    tag: &str,
    markdown: &str,
    width: u32,
    height: u32,
    dark: bool,
    base: bool,
) -> (Vec<u32>, u32, u32) {
    let (root, path) = write_doc(tag, markdown);
    let setup = Setup::new()
        .size(width, height)
        .theme(crate::theme(dark))
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = Harness::with(
        setup,
        crate::boot::offscreen("preview", Some(path), None, dark),
    );
    harness.app.config_file = None;
    harness.app.base_reading.enabled = base;
    // 构造时默认基座路径已渲染过一帧：切旧路径时先重画，保证后续帧与无障碍树同源。
    harness.frame();
    wait_loaded(&mut harness);
    for _ in 0..40 {
        harness.advance(Duration::from_millis(16));
    }
    let snapshot = harness.snapshot();
    let out = (snapshot.pixels.clone(), snapshot.width, snapshot.height);
    let _ = std::fs::remove_dir_all(&root);
    out
}

fn channel_diff(a: u32, b: u32) -> u8 {
    (a >> 16 & 0xff)
        .abs_diff(b >> 16 & 0xff)
        .max((a >> 8 & 0xff).abs_diff(b >> 8 & 0xff))
        .max((a & 0xff).abs_diff(b & 0xff)) as u8
}

/// 可见差异（任一通道差 > 8）：返回总数、首个坐标与逐行计数。
fn visible_diff_stats(
    a: &[u32],
    b: &[u32],
    width: usize,
) -> (usize, Option<(usize, usize)>, Vec<usize>) {
    let mut count = 0usize;
    let mut first = None;
    let mut rows = vec![0usize; a.len() / width.max(1)];
    for (index, (pa, pb)) in a.iter().zip(b.iter()).enumerate() {
        if channel_diff(*pa, *pb) > 8 {
            count += 1;
            if first.is_none() {
                first = Some((index % width, index / width));
            }
            rows[index / width] += 1;
        }
    }
    (count, first, rows)
}

/// 双路径截图门禁：四套语料 × 亮暗与旧预览逐像素对比。
///
/// 已知边界（≤10 个可见差异像素/图）：深色表格外框圆角与 callout 圆角的边框抗锯齿。
#[test]
fn base_matches_legacy_reading_screenshots() {
    let cases = [
        ("core", CORPUS),
        ("complex", COMPLEX),
        ("extra", EXTRA),
        ("image", IMAGE),
    ];
    for (case, markdown) in cases {
        for (name, dark) in [
            (format!("{case}-light"), false),
            (format!("{case}-dark"), true),
        ] {
            let (base, bw, bh) = render_shot(&name, markdown, 1000, 900, dark, true);
            let (old, ow, oh) = render_shot(&name, markdown, 1000, 900, dark, false);
            assert_eq!((bw, bh), (ow, oh));
            let (count, first, rows) = visible_diff_stats(&base, &old, bw as usize);
            let bands: Vec<(usize, usize)> = rows
                .iter()
                .enumerate()
                .filter(|(_, n)| **n > 0)
                .map(|(y, n)| (y, *n))
                .collect();
            assert!(
                count <= 10,
                "{name}: visible(>8)={count} first={first:?} rows={bands:?}"
            );
        }
    }
}

/// 徽标行回归：`<div align="center">` 内的连续 Markdown 链接包图片（`[![..](img)](url)`）
/// 必须按旧预览的流式行排布（横向换行、居中），不能逐张竖排。
#[test]
fn base_badge_rows_flow_like_legacy() {
    let markdown = "# 徽标\n\n<div align=\"center\">\n\n[![Stars](brand.png)](https://example.com)\n[![Forks](brand.png)](https://example.com)\n[![Issues](brand.png)](https://example.com)\n[![License](brand.png)](https://example.com)\n\n</div>\n\n<a href=\"https://example.com\"><img src=\"brand.png\" alt=\"HTML A\"></a>\n<img src=\"brand.png\" alt=\"HTML B\">\n<a href=\"https://example.com\"><img src=\"brand.png\" alt=\"HTML C\"></a>\n\n<br>\n\n<a href=\"https://example.com\"><img src=\"brand.png\" alt=\"下载甲\"></a>\n<a href=\"https://example.com\"><img src=\"brand.png\" alt=\"下载乙\"></a>\n\n正文段。\n";
    for (name, dark) in [("light", false), ("dark", true)] {
        let tag = format!("badge-{name}");
        let (base, bw, bh) = render_shot(&tag, markdown, 1000, 1100, dark, true);
        let (old, ow, oh) = render_shot(&tag, markdown, 1000, 1100, dark, false);
        assert_eq!((bw, bh), (ow, oh));
        let (count, first, rows) = visible_diff_stats(&base, &old, bw as usize);
        let bands: Vec<(usize, usize, usize, usize)> = rows
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 5)
            .map(|(y, n)| {
                let xs: Vec<usize> = (0..bw as usize)
                    .filter(|&x| {
                        channel_diff(base[y * bw as usize + x], old[y * bw as usize + x]) > 8
                    })
                    .collect();
                (y, *n, xs[0], *xs.last().unwrap())
            })
            .collect();
        assert!(
            count <= 10,
            "{name}: badge flow diff = {count} first={first:?} bands={bands:?}"
        );
    }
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

fn block_point(
    harness: &Harness<crate::app::App>,
    predicate: impl Fn(&BlockKind) -> bool,
) -> Option<(f32, f32)> {
    let origin = harness.app.base_reading.last_origin?;
    let laid = harness.app.base_reading.last_layout.as_ref()?;
    let rich = harness.app.source_rich.as_ref()?;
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

fn block_height(harness: &Harness<crate::app::App>, predicate: impl Fn(&BlockKind) -> bool) -> f32 {
    let laid = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("layout");
    let rich = harness.app.source_rich.as_ref().expect("rich");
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
    harness.settle();
    let copy_label = aimio_i18n::t!("preview-code-copy").to_string();
    let scroll_label = aimio_i18n::t!("preview-code-scroll").to_string();
    let out = harness.click(Role::Button, &copy_label);
    let copied = out.clipboard.unwrap_or_default();
    assert!(copied.contains("fn main"), "code copy: {copied:?}");
    // 切换不折行：块高变小并出现横向滚动区。
    harness.move_to(code_pt);
    harness.settle();
    harness.click(Role::Button, &scroll_label);
    harness.settle();
    let height_unwrapped = block_height(&harness, is_code);
    assert!(
        height_unwrapped < height_wrapped,
        "unwrapped should be shorter: {height_unwrapped} vs {height_wrapped}"
    );
    // 表格复制（悬停显示胶囊）。
    let is_table = |k: &BlockKind| matches!(k, BlockKind::Table { .. });
    let table_pt = block_point(&harness, is_table).expect("table block");
    harness.move_to(table_pt);
    harness.settle();
    let table_copy = aimio_i18n::t!("preview-table-copy").to_string();
    let out = harness.click(Role::Button, &table_copy);
    let tsv = out.clipboard.unwrap_or_default();
    assert!(
        tsv.contains("甲\t乙") && tsv.contains("一\t二"),
        "table copy: {tsv:?}"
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
    let has_value = laid.blocks[0]
        .items
        .iter()
        .any(|item| matches!(item, crate::md_base::Item::Text { text, .. } if text == "Demo"));
    assert!(has_value, "expanded entries should render values");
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
    let expected =
        crate::md_base::core_color(harness.app.reading_style(false).colors.code_pill_hover);
    let laid = harness
        .app
        .base_reading
        .last_layout
        .as_ref()
        .expect("layout");
    let hovered = laid.blocks.iter().any(|block| {
        let action = block.items.iter().find_map(|item| match item {
            crate::md_base::Item::Action {
                kind: crate::md_base::ActionKind::CodeCopy,
                rect,
                ..
            } => Some(*rect),
            _ => None,
        });
        action.is_some_and(|rect| {
            block.items.iter().any(|item| {
                matches!(item, crate::md_base::Item::Fill { rect: fill, color, .. } if *fill == rect && *color == expected)
            })
        })
    });
    assert!(hovered, "hovered code pill should use code_pill_hover fill");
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
        .next()
        .expect("footnote link");
    let r = link.rect();
    harness.click_at((r.x + r.w * 0.5, r.y + r.h * 0.5));
    harness.advance(Duration::from_millis(500));
    assert!(
        harness.app.preview_scroll > 10.0,
        "footnote reference should jump to definition: scroll={}",
        harness.app.preview_scroll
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
    let image = harness.get(Role::Image, "图标描述");
    let ir = image.rect();
    harness.click_at((ir.x + ir.w * 0.5, ir.y + ir.h * 0.5));
    harness.settle();
    assert!(harness.app.lightbox.is_open(), "image click opens lightbox");
    let _ = std::fs::remove_dir_all(&root);
}
