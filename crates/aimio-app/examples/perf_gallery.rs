//! 宫格卡片渲染帧耗基准（Phase-7 W0/W3）：同 `perf.rs` 口径，量宫格页稳态帧耗。
//!
//! ```text
//! cargo run -q --release -p aimio-app --example perf_gallery -- tmp/w0-bench
//! ```

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const ENTER_ARG: &str = "--enter";
/// 稳态 p95 帧耗预算（ms）。
const BUDGET_P95_MS: f64 = 16.7;

fn main() -> ExitCode {
    let dir = std::env::args()
        .nth(1)
        .map_or_else(|| PathBuf::from("tmp/w0-sample"), PathBuf::from);
    if !dir.is_dir() {
        eprintln!("缺少宫格目录 {}", dir.display());
        return ExitCode::from(2);
    }
    let mut dark = false;
    let width = 1400.0f32;
    let enter_name = std::env::args()
        .skip_while(|arg| arg != ENTER_ARG)
        .nth(1)
        .filter(|arg| !arg.starts_with("--"));
    for arg in std::env::args().skip(2) {
        if enter_name.as_deref() == Some(arg.as_str()) {
            continue;
        }
        match arg.as_str() {
            "--dark" => dark = true,
            "--cold" => {}
            ENTER_ARG => {}
            other => {
                eprintln!("未知参数 {other}");
                std::process::exit(2);
            }
        }
    }
    let setup = cpui_test::Setup::new()
        .size(width, 900.)
        .theme(aimio_app::theme(dark))
        .fonts(aimio_app::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        aimio_app::offscreen("gallery", Some(dir.clone()), Some(dir), dark),
    );
    // 首帧建立窗口壳与同步扫描；预热若干帧让缩略窗口化高度表回填稳定。
    let mut cold = Vec::new();
    for _ in 0..10 {
        let start = Instant::now();
        harness.frame();
        cold.push(format!("{:.1}", start.elapsed().as_secs_f64() * 1000.));
    }
    if std::env::args().any(|arg| arg == "--cold") {
        println!("cold frames ms: {}", cold.join(" "));
    }
    if let Some(name) = enter_name {
        // 模拟真实点击（按下帧 → 松开帧）并纪录随后 24 帧（转场动画）耗时。
        let rect = harness.get(cpui_test::Role::Button, &name).rect();
        harness.move_to((rect.x + rect.w / 2., rect.y + rect.h / 2.));
        let mut frames = Vec::new();
        for index in 0..24 {
            let start = Instant::now();
            if index == 2 {
                harness.click_at((rect.x + rect.w / 2., rect.y + rect.h / 2.));
            } else {
                harness.advance(std::time::Duration::from_millis(16));
            }
            frames.push(format!("{:.1}", start.elapsed().as_secs_f64() * 1000.));
        }
        println!("enter {name} frames ms: {}", frames.join(" "));
        return ExitCode::SUCCESS;
    }
    // Q-158：缩略图后台按目录加载并淡入；先真实等待加载/淡入完成，再测稳态帧。
    let deadline = Instant::now() + std::time::Duration::from_millis(600);
    while Instant::now() < deadline {
        harness.advance(std::time::Duration::from_millis(5));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.settle();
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
    println!(
        "gallery {}x900 {}  steady p50 {p50:5.1} p95 {p95:5.1} max {worst:5.1} ms  budget {BUDGET_P95_MS:.1}  {}",
        width,
        if dark { "dark" } else { "light" },
        if pass { "PASS" } else { "FAIL" }
    );
    if pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
