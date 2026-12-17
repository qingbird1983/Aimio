//! UI 帧耗基准:离屏渲染一篇文档,量「构建 + 离屏绘制」的每帧耗时。
//!
//! 与 `xtask bench` 互补:那边量解析/切分(后台链路),这里量 UI 线程一帧的真实成本。
//! 用 release 构建跑,p95 判定线 = 60 FPS 一帧 16.7ms,超预算退出码非零(standards/07 §6):
//!
//! ```text
//! cargo run -q --release -p aimio-app --example perf -- tmp/samples/long.md
//! ```

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

/// 稳态 p95 帧耗预算（ms）。
const BUDGET_P95_MS: f64 = 16.7;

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
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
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
    let mut samples: Vec<f64> = (0..40)
        .map(|_| {
            let start = Instant::now();
            harness.frame();
            start.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    samples.sort_by(f64::total_cmp);
    let p50 = samples[samples.len() / 2];
    let p95 = samples[(samples.len() as f64 * 0.95) as usize - 1];
    let worst = samples[samples.len() - 1];
    let pass = p95 <= BUDGET_P95_MS;
    let verdict = if pass { "PASS" } else { "FAIL" };
    println!(
        "{page:8} open {open:6.1} ms   steady  p50 {p50:5.1}  p95 {p95:5.1}  max {worst:5.1} ms   budget {BUDGET_P95_MS:.1}   {verdict}",
    );
    pass
}
