//! W4 测试：GitHub Callout 五调/自定义标题/子块、HTML align 跨顶层块、kbd/上下标行内样式。

use std::fs;
use std::path::PathBuf;

use cpui::Rect;
use cpui_test::{Harness, Role, Setup};

mod common;

fn write_doc(tag: &str, markdown: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("aimio-w4c-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("doc.md");
    fs::write(&file, markdown).unwrap();
    (root, file)
}

fn count_pixels(harness: &Harness<impl cpui::App>, rgb: u32) -> usize {
    harness
        .snapshot()
        .pixels
        .iter()
        .filter(|&&pixel| (pixel & 0x00ff_ffff) == rgb)
        .count()
}

fn ink_x_range(
    harness: &Harness<impl cpui::App>,
    rect: Rect,
    window_width: f32,
) -> Option<(f32, f32)> {
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / window_width;
    let x0 = (rect.x * scale).floor().max(0.) as usize;
    let y0 = (rect.y * scale).floor().max(0.) as usize;
    let x1 = ((rect.x + rect.w) * scale).ceil() as usize;
    let y1 = ((rect.y + rect.h) * scale).ceil() as usize;
    let width = snapshot.width as usize;
    let height = snapshot.height as usize;
    let mut min = usize::MAX;
    let mut max = 0usize;
    for y in y0..y1.min(height) {
        for x in x0..x1.min(width) {
            let pixel = snapshot.pixels[y * width + x] & 0x00ff_ffff;
            let (r, g, b) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
            if (r * 3 + g * 6 + b) / 10 < 180 {
                min = min.min(x);
                max = max.max(x);
            }
        }
    }
    (min != usize::MAX).then_some((min as f32 / scale, max as f32 / scale))
}

#[test]
fn callouts_render_five_tones_titles_and_sub_blocks() {
    let markdown = "\
> [!NOTE]
>
> 说明正文。

> [!TIP] 自定义标题
>
> - 要点甲
> - 要点乙

> [!IMPORTANT]
>
> 重要正文。

> [!WARNING]
>
> 警告正文。

> [!CAUTION]
>
> 小心正文。
";
    let (root, file) = write_doc("callouts", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1100, 1200),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let labels: Vec<String> = harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|el| el.name().map(str::to_owned))
        .collect();
    for expected in [
        "说明",
        "自定义标题",
        "要点甲",
        "要点乙",
        "重要",
        "警告",
        "小心",
        "说明正文。",
        "重要正文。",
        "警告正文。",
        "小心正文。",
    ] {
        assert!(
            labels.iter().any(|label| label.contains(expected)),
            "missing {expected}: {labels:?}"
        );
    }
    // 五种色调底/边框（亮色）都画出来了。
    for rgb in [0xf0f4ff, 0xf0fbef, 0xf6f1fe, 0xfff5eb, 0xfef1f1] {
        assert!(
            count_pixels(&harness, rgb) > 500,
            "callout fill #{rgb:06x} should paint"
        );
    }
    // 标记 `[!NOTE]` 本身不作为正文显示。
    assert!(!labels.iter().any(|label| label.contains("[!NOTE]")));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn html_align_propagates_across_top_level_markdown_blocks_until_close() {
    let markdown = "\
左对齐起始段

<div align=\"center\">

居中段落甲

居中段落乙

</div>

关闭后的左对齐段
";
    let (root, file) = write_doc("align", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1100, 800),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let labels: Vec<(String, Rect)> = harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|el| el.name().map(|name| (name.to_owned(), el.rect())))
        .collect();
    let find = |needle: &str| {
        labels
            .iter()
            .find(|(name, _)| name.contains(needle))
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("missing label {needle}: {labels:?}"))
    };
    let left = ink_x_range(&harness, find("左对齐起始段"), 1100.).expect("left ink");
    let center_a = ink_x_range(&harness, find("居中段落甲"), 1100.).expect("center a ink");
    let center_b = ink_x_range(&harness, find("居中段落乙"), 1100.).expect("center b ink");
    let after = ink_x_range(&harness, find("关闭后的左对齐段"), 1100.).expect("after ink");
    let mid = |range: (f32, f32)| (range.0 + range.1) / 2.0;
    assert!(
        mid(center_a) > mid(left) + 60.0,
        "block inside <div align=center> should center: {left:?} vs {center_a:?}"
    );
    assert!(
        mid(center_b) > mid(left) + 60.0,
        "second block keeps inherited center: {center_b:?}"
    );
    assert!(
        (mid(after) - mid(left)).abs() < 30.0,
        "closing </div> restores left alignment: {left:?} vs {after:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn html_table_renders_with_header_fill_and_cells() {
    let markdown = "\
<table>
<thead><tr><th>名称</th><th>值</th></tr></thead>
<tbody><tr><td>甲</td><td>1</td></tr><tr><td>乙</td><td>2</td></tr></tbody>
</table>
";
    let (root, file) = write_doc("html-table", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let labels: Vec<String> = harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|el| el.name().map(str::to_owned))
        .collect();
    for expected in ["名称", "值", "甲", "乙", "1", "2"] {
        assert!(
            labels.iter().any(|label| label.contains(expected)),
            "HTML table cell {expected} missing: {labels:?}"
        );
    }
    assert!(
        count_pixels(&harness, 0xf2f3f5) > 100,
        "HTML table header should use table_header fill"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn inline_kbd_sub_and_sup_tags_style_runs_without_raw_markers() {
    let markdown = "水 H<sub>2</sub>O 与 x<sup>2</sup>，按键 <kbd>Ctrl</kbd> + <kbd>S</kbd> 提交。\n\n<p>块内 H<sub>2</sub>O 与 <kbd>Esc</kbd></p>\n";
    let (root, file) = write_doc("inline-html", markdown);
    let mut harness = Harness::with(
        Setup::new().size(1100, 700),
        aimio_app::offscreen("preview", Some(file), Some(root.clone()), false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);
    let labels: Vec<String> = harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|el| el.name().map(str::to_owned))
        .collect();
    let paragraph = labels
        .iter()
        .find(|label| label.contains("水"))
        .unwrap_or_else(|| panic!("paragraph label not found: {labels:?}"));
    assert!(
        paragraph.contains("H2O") || paragraph.contains("H2"),
        "{paragraph:?}"
    );
    assert!(
        !paragraph.contains("<sub>"),
        "raw tag leaked: {paragraph:?}"
    );
    assert!(
        !paragraph.contains("<kbd>"),
        "raw tag leaked: {paragraph:?}"
    );
    let html_block = labels
        .iter()
        .find(|label| label.contains("块内"))
        .unwrap_or_else(|| panic!("HTML block paragraph not found: {labels:?}"));
    assert!(
        !html_block.contains("<kbd>") && !html_block.contains("<sub>"),
        "HTML block raw tag leaked: {html_block:?}"
    );
    // kbd 键帽面（取 code_header_fill 亮色 #f2f3f5）可见。
    assert!(
        count_pixels(&harness, 0xf2f3f5) > 100,
        "kbd keycap face should paint"
    );
    let _ = fs::remove_dir_all(&root);
}
