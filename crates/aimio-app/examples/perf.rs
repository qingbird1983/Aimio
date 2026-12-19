//! UI 帧耗基准:离屏渲染一篇文档,量「构建 + 离屏绘制」的每帧耗时。
//!
//! 与 `xtask bench` 互补:那边量解析/切分(后台链路),这里量 UI 线程一帧的真实成本。
//! 用 release 构建跑,p95 判定线 = 60 FPS 一帧 16.7ms,超预算退出码非零(standards/07 §6):
//!
//! ```text
//! cargo run -q --release -p aimio-app --example perf -- tmp/samples/long.md
//! ```
//!
//! 页面:`document` / `preview` 量稳态帧耗;`wysiwyg` 量解锁编辑页首帧(open)、稳态、
//! 滚动与单字输入帧耗。文档 ≥150KB 时行标签为 `wysiwyg_200k`;≥800KB 走大文档降级口径
//! (可打开、可滚动不卡死,不要求 16.7ms)。

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

/// 稳态 p95 帧耗预算（ms）。
const BUDGET_P95_MS: f64 = 16.7;
/// 大文档（≥800KB）降级口径：打开与滚动“不卡死”阈值（ms）。
const HEAVY_OPEN_MS: f64 = 4000.0;
const HEAVY_SCROLL_P95_MS: f64 = 50.0;

fn main() -> ExitCode {
    let path = std::env::args()
        .nth(1)
        .map_or_else(|| PathBuf::from("tmp/samples/long.md"), PathBuf::from);
    if !path.exists() {
        eprintln!(
            "缺少样本 {} ——先跑 `cargo run -q -p xtask -- samples`",
            path.display()
        );
        return ExitCode::from(2);
    }
    let mut ok = true;
    for page in ["document", "preview"] {
        ok &= run(page, &path);
    }
    ok &= run_wysiwyg(&path);
    ok &= run_wysiwyg_code();
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn stats(samples: &[f64]) -> (f64, f64, f64) {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let p50 = sorted[sorted.len() / 2];
    let p95 = sorted[(sorted.len() as f64 * 0.95) as usize - 1];
    let max = sorted[sorted.len() - 1];
    (p50, p95, max)
}

fn run(page: &str, path: &std::path::Path) -> bool {
    let setup = cpui_test::Setup::new()
        .size(1300., 820.)
        .theme(aimio_app::theme(false))
        .fonts(aimio_app::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        aimio_app::offscreen(page, Some(path.to_path_buf()), None, false),
    );
    // 首帧只建立窗口壳;文档在后台解析(10 万字约 130ms),给它时间落地,
    // 期间的帧也照画(真实应用同样每帧收割解析结果)。
    let mut open = 0.0f64;
    let deadline = Instant::now() + std::time::Duration::from_millis(1500);
    while Instant::now() < deadline {
        let start = Instant::now();
        harness.frame();
        open = open.max(start.elapsed().as_secs_f64() * 1000.);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // 预热:文本布局与图片缓存就位,避免把冷缓存当稳态。
    for _ in 0..5 {
        harness.frame();
    }
    let samples: Vec<f64> = (0..40)
        .map(|_| {
            let start = Instant::now();
            harness.frame();
            start.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    let (p50, p95, worst) = stats(&samples);
    let pass = p95 <= BUDGET_P95_MS;
    let verdict = if pass { "PASS" } else { "FAIL" };
    println!(
        "{page:13} open {open:6.1} ms   steady  p50 {p50:5.1}  p95 {p95:5.1}  max {worst:5.1} ms   budget {BUDGET_P95_MS:.1}   {verdict}",
    );
    pass
}

/// 解锁编辑页（WYSIWYG）帧耗基准：首帧打开、稳态、滚动、单字输入。
fn run_wysiwyg(path: &std::path::Path) -> bool {
    let bytes = std::fs::metadata(path).map_or(0, |meta| meta.len());
    let heavy = bytes >= 800_000;
    let tag = if heavy {
        "wysiwyg_1m"
    } else if bytes >= 150_000 {
        "wysiwyg_200k"
    } else {
        "wysiwyg"
    };
    run_wysiwyg_named(path, tag, heavy)
}

/// 大代码块编辑页基准（单块 ~85KB 高亮代码）：覆盖 span 二分扫描与输入重排热路径。
fn run_wysiwyg_code() -> bool {
    let mut markdown = String::from("```rust\n");
    for line in 0..1200 {
        markdown.push_str(&format!(
            "    let value_{line} = compute({line}, \"identifier_{line}\", Some({line} * 2));\n"
        ));
    }
    markdown.push_str("```\n\nTail paragraph.\n");
    let path = std::env::temp_dir().join(format!("aimio-perf-code-{}.md", std::process::id()));
    if std::fs::write(&path, &markdown).is_err() {
        eprintln!("wysiwyg_code 无法写入临时样本   FAIL");
        return false;
    }
    let pass = run_wysiwyg_named(&path, "wysiwyg_code", false);
    let _ = std::fs::remove_file(path);
    pass
}

fn run_wysiwyg_named(path: &std::path::Path, tag: &str, heavy: bool) -> bool {
    let label = aimio_i18n::tr("richtext-editor-label");
    let setup = cpui_test::Setup::new()
        .size(1300., 820.)
        .theme(aimio_app::theme(false))
        .fonts(aimio_app::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        aimio_app::offscreen("wysiwyg", Some(path.to_path_buf()), None, false),
    );
    // 首帧建立窗口壳 → 文档后台解析落地 → 自动解锁进入编辑页（WYSIWYG 首帧含导入与首屏排版）。
    let mut open = 0.0f64;
    let deadline = Instant::now() + std::time::Duration::from_millis(4000);
    while Instant::now() < deadline {
        let start = Instant::now();
        harness.frame();
        open = open.max(start.elapsed().as_secs_f64() * 1000.);
        if harness
            .find(cpui_test::Role::MultilineTextInput, label)
            .is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let Some(editor) = harness.find(cpui_test::Role::MultilineTextInput, label) else {
        eprintln!("{tag:13} 无法进入编辑页（文档解析超时）   FAIL");
        return false;
    };
    let rect = editor.rect();
    harness.settle();
    for _ in 0..5 {
        harness.frame();
    }
    let steady: Vec<f64> = (0..40)
        .map(|_| {
            let start = Instant::now();
            harness.frame();
            start.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    harness.click_at((rect.x + 260.0, rect.y + 200.0));
    harness.settle();
    // 滚动坐标用窗口中部（canvas 节点的 rect 是整篇内容高，不能取中心滚动）。
    let scroll: Vec<f64> = (0..40)
        .map(|index| {
            let start = Instant::now();
            harness.scroll_at(
                (700.0, 420.0),
                0.0,
                if index % 2 == 0 { 42.0 } else { -18.0 },
            );
            start.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    let typed: Vec<f64> = (0..40)
        .map(|_| {
            let start = Instant::now();
            harness.type_text("a");
            start.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    let (p50, p95, worst) = stats(&steady);
    let (_, scroll_p95, scroll_max) = stats(&scroll);
    let (_, type_p95, type_max) = stats(&typed);
    let pass = if heavy {
        open <= HEAVY_OPEN_MS && scroll_p95 <= HEAVY_SCROLL_P95_MS
    } else {
        p95 <= BUDGET_P95_MS && scroll_p95 <= BUDGET_P95_MS && type_p95 <= BUDGET_P95_MS
    };
    let verdict = if pass { "PASS" } else { "FAIL" };
    let mode = if heavy { "heavy" } else { "standard" };
    println!(
        "{tag:13} open {open:6.1} ms   steady p50 {p50:5.2} p95 {p95:5.2} max {worst:5.2}   scroll p95 {scroll_p95:5.2} max {scroll_max:5.2}   type p95 {type_p95:5.2} max {type_max:5.2} ms   mode {mode}   {verdict}",
    );
    pass
}
