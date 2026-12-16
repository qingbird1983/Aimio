//! 宫格卡片渲染帧耗基准（Phase-7 W0/W3）：同 `perf.rs` 口径，量宫格页稳态帧耗。
//!
//! ```text
//! cargo run -q --release -p aimio-app --example perf_gallery -- tmp/w0-bench
//! ```

use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let dir = std::env::args()
        .nth(1)
        .map_or_else(|| PathBuf::from("tmp/w0-sample"), PathBuf::from);
    if !dir.is_dir() {
        eprintln!("缺少宫格目录 {}", dir.display());
        std::process::exit(2);
    }
    let mut dark = false;
    let width = 1400.0f32;
    for arg in std::env::args().skip(2) {
        match arg.as_str() {
            "--dark" => dark = true,
            "--cold" => {}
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
    println!(
        "gallery {}x900 {}  steady p50 {p50:5.1} p95 {p95:5.1} max {worst:5.1} ms",
        width,
        if dark { "dark" } else { "light" }
    );
}
