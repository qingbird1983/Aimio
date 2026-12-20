//! Phase-12 W1 影子对比工具：旧预览（BlockWindow 顶层块高）vs 统一基座 `layout_doc`。
//!
//! 对比口径：预览 `BlockWindow::measured_heights()` 记录的是「块前间距 + 块自身高」；基座
//! 以 `tops[i] - (tops[i-1] + h[i-1]) + h[i]` 还原同一口径后逐块比较（容差 0.01px）。
//! 覆盖多宽度 × 亮/暗与块/行内特性语料；未覆盖特性会以差异暴露，不静默跳过。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_richtext::{BlockKind, RichDoc, import};
use cpui::FontSystem;
use cpui_test::{Harness, Setup};

use super::LayoutCache;
use super::types::DisplayOptions;

use crate::app::App;
use crate::preview::document_theme::ReadingStyle;

const TOLERANCE: f32 = 0.01;

const CORE: &str = "# 标题一\n\n普通段落，包含 **粗体**、*斜体*、~~删除线~~、`行内代码`、==高亮== 与 [链接](https://example.com)。一段足够长的文字用来触发折行并在不同宽度下产生不同的行数，看看两种排版是否一致。\n\n## 二级标题\n\n- 列表项一\n- 列表项二\n  - 嵌套项甲\n  - 嵌套项乙\n- [ ] 未完成任务\n- [x] 已完成任务\n\n1. 有序一\n2. 有序二\n\n> 引用段落第一行\n>\n> 引用段落第二段\n\n---\n\n| 列一 | 列二 | 列三 |\n| --- | :---: | ---: |\n| 甲 | 乙乙 | 丙丙丙 |\n| 短 | 稍长的单元格内容 | 尾部 |\n\n```rust\nfn main() {\n    let value = 42;\n    println!(\"value = {value}\");\n}\n```\n";

const COMPLEX: &str = "---\ntitle: Demo\nauthor: Aimio\n---\n\n> [!NOTE] 提示标题\n> 提示块正文第一段。\n>\n> 提示块正文第二段。\n\n脚注引用[^a]与第二个[^b]。\n\n[^a]: 脚注一正文。\n[^b]: 脚注二正文，带 `code`。\n\n$$\nE = mc^2\n$$\n\n行内公式 $a^2 + b^2 = c^2$ 在段落中。\n\n<div align=\"center\">居中的 HTML 文本</div>\n\n<table><tr><th>甲</th><th>乙</th></tr><tr><td>一</td><td>二</td></tr></table>\n\n引用式链接 [docs][d] 与图略。\n\n[d]: https://example.com/docs\n";

const EXTRA: &str = "# Extra\n\n键帽 <kbd>Ctrl</kbd> 与下标 H<sub>2</sub>O 与上标 x<sup>2</sup> 在段落中，后面跟着长文字确保折行行为与预览一致需要足够长才能跨越多行显示。\n\n再次引用[^a]以及未定义引用[^missing]。\n\n> [!WARNING]\n> Callout 内嵌列表：\n>\n> - 项一\n> - 项二\n>\n> 以及后续段落。\n\n> 外层引用\n>\n> > 内层引用\n>\n> 外层尾段\n\n- 任务一 [ ]\n- 任务二 [x]\n- 嵌套\n  - 深层项\n\n```python\ndef add(a, b):\n    return a + b\n\nprint(add(1, 2))\n```\n\n```mermaid\ngraph TD\nA-->B\nB-->C\n```\n\n| 左 | 中 | 右 |\n|:---|:---:|---:|\n| 甲<br>乙 | `code` | [link](https://example.com) |\n\n<div align=\"center\">\n\n居中段落一\n\n</div>\n\n左对齐段落。\n\n[^a]: 脚注一正文。\n";

const IMAGE: &str =
    "![图标描述](brand.png \"标题\")\n\n行内图片 ![x](brand.png) 结尾。\n\n![无题注](brand.png)\n";

fn preview_heights(
    _tag: &str,
    markdown: &str,
    width: u32,
    height: u32,
    dark: bool,
    root: &std::path::Path,
) -> (Vec<f32>, f32) {
    let _ = std::fs::remove_dir_all(root);
    std::fs::create_dir_all(root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, markdown).unwrap();
    if markdown.contains("brand.png") {
        let source =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
        std::fs::copy(source, root.join("brand.png")).unwrap();
    }
    let setup = Setup::new()
        .size(width, height)
        .theme(crate::theme(dark))
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = Harness::with(
        setup,
        crate::boot::offscreen("preview", Some(path), Some(root.to_path_buf()), dark),
    );
    harness.app.config_file = None;
    // 影子对比的对照面固定为旧预览路径（W2 起阅读页默认走统一基座）。
    harness.app.base_reading.enabled = false;
    harness.frame();
    let deadline = Instant::now() + Duration::from_secs(20);
    while harness.app.source_doc.is_none() {
        assert!(Instant::now() < deadline, "document parse timeout");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    // 让窗口高度覆盖整篇：滚动若干次回填高度表，确保未测量的块也落地。
    harness.settle();
    let mut rounds = 0;
    while harness.app.block_window.measured_heights().len()
        < harness
            .app
            .source_doc
            .as_ref()
            .map_or(0, |d| d.blocks().len())
        && rounds < 8
    {
        let step = height as f32 * 0.8;
        harness.scroll_at((width as f32 * 0.5, height as f32 * 0.5), 0.0, -step);
        harness.settle();
        rounds += 1;
    }
    // 等本地图片异步解码完成并触发重排（若语料含图片）。
    let mut stable = 0;
    let mut last = harness.app.block_window.measured_heights().to_vec();
    let wait_deadline = Instant::now() + Duration::from_secs(10);
    while stable < 8 && Instant::now() < wait_deadline {
        harness.frame();
        std::thread::sleep(Duration::from_millis(5));
        let now = harness.app.block_window.measured_heights().to_vec();
        if now == last && !now.is_empty() {
            stable += 1;
        } else {
            stable = 0;
            last = now;
        }
        let _ = harness.app.block_window.measured_heights().len();
    }
    let typo = harness.app.typography();
    let sidebar = if harness.app.sidebar_visible(width as f32) {
        harness.app.sidebar_width
    } else {
        0.0
    };
    let column = crate::workspace::reading_geometry::geometry(
        width as f32 - sidebar,
        harness.app.config.body_width,
        true,
        &typo,
    )
    .column;
    (harness.app.block_window.measured_heights().to_vec(), column)
}

fn visible_preview_heights(doc: &RichDoc, raw: &[f32]) -> Vec<(BlockKind, f32)> {
    let mut out = Vec::new();
    for (index, block) in doc.blocks.iter().enumerate() {
        if matches!(block.kind, BlockKind::Definition { .. }) {
            continue;
        }
        let height = raw.get(index).copied().unwrap_or(0.0);
        out.push((block.kind.clone(), height));
    }
    out
}

fn base_outer_heights(laid: &super::LaidDoc) -> Vec<f32> {
    let mut out = Vec::new();
    for (index, block) in laid.blocks.iter().enumerate() {
        let gap = if index == 0 {
            0.0
        } else {
            laid.tops[index] - (laid.tops[index - 1] + laid.blocks[index - 1].height)
        };
        out.push(gap + block.height);
    }
    out
}

fn run_case(name: &str, markdown: &str, widths: &[u32], darks: &[bool]) -> usize {
    let fonts = FontSystem::new(&crate::preview::fonts::document_fonts()).expect("fonts");
    let doc = import(markdown).expect("import");
    let mut mismatches = 0usize;
    let root: PathBuf =
        std::env::temp_dir().join(format!("aimio-w1-shadow-{name}-{}", std::process::id()));
    for &dark in darks {
        for &width in widths {
            let style = ReadingStyle::new(dark, 16, 1.625);
            let (preview_raw, column) = preview_heights(name, markdown, width, 1600, dark, &root);
            let mut cache = LayoutCache::default();
            cache.set_base_path(Some(root.clone()));
            let laid = cache.layout(&doc, &style, &fonts, column, DisplayOptions::default());
            let base = base_outer_heights(&laid);
            let preview = visible_preview_heights(&doc, &preview_raw);
            let label = format!("{name} w={width} col={column:.0} dark={dark}");
            if preview.len() != base.len() {
                eprintln!(
                    "[COUNT] {label}: preview_blocks={} base_blocks={} preview_raw_len={}",
                    preview.len(),
                    base.len(),
                    preview_raw.len()
                );
                mismatches += preview.len().abs_diff(base.len());
            }
            let count = preview.len().min(base.len());
            for index in 0..count {
                let (kind, preview_h) = &preview[index];
                let base_h = base[index];
                let diff = base_h - preview_h;
                if diff.abs() > TOLERANCE {
                    mismatches += 1;
                    eprintln!(
                        "[DIFF] {label} block[{index}] kind={kind:?} preview={preview_h:.2} base={base_h:.2} diff={diff:+.2}"
                    );
                }
            }
        }
    }
    mismatches
}

#[test]
fn shadow_preview_vs_base_corpus() {
    let mut total = 0usize;
    total += run_case("core", CORE, &[720, 1000, 1300], &[false, true]);
    total += run_case("complex", COMPLEX, &[720, 1000, 1300], &[false, true]);
    total += run_case("extra", EXTRA, &[720, 1000, 1300], &[false, true]);
    total += run_case("image", IMAGE, &[720, 1000, 1300], &[false, true]);
    eprintln!("W1 shadow mismatches: {total}");
    assert_eq!(total, 0, "preview vs unified base differs on corpus");
}
