//! 内存压力测试（Q-158，dev 工具，不进发布产物）。
//!
//! ```text
//! cargo run -q --release -p aimio-app --example mem_probe -- --all [gallery-dir]
//! cargo run -q --release -p aimio-app --example mem_probe -- gallery <dir>
//! cargo run -q --release -p aimio-app --example mem_probe -- cycle
//! cargo run -q --release -p aimio-app --example mem_probe -- empty
//! ```
//!
//! 每个场景在独立子进程运行（避免分配器跨场景干扰），用当前进程私有提交
//! （Windows `PagefileUsage`）与工作集做前后对照；`--all` 自动跑全部场景并判定：
//! - 空页基线；
//! - 真实目录宫格（按目录懒加载，仅当前目录视图）；
//! - 合成目录压力：10 次进出子目录反复加载/清空缓存，稳态内存不得持续累积；
//! - 进入文档离开宫格后缓存清空，内存不回升。

use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use cpui_test::{Harness, Role, Setup};

const PUMP_MS: u64 = 420;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("--all");
    let result = match mode {
        "empty" => run_empty(),
        "gallery" => match args.get(1) {
            Some(dir) => run_gallery(PathBuf::from(dir)),
            None => Err("gallery needs a directory".to_owned()),
        },
        "cycle" => run_cycle(),
        "--all" => run_all(args.get(1).map(PathBuf::from)),
        other => Err(format!("unknown mode {other}")),
    };
    match result {
        Ok(failed) => {
            if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("mem_probe: {error}");
            ExitCode::from(2)
        }
    }
}

type Mem = (f64, f64); // (private MB, working set MB)

#[cfg(windows)]
mod mem {
    use std::ffi::c_void;

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    pub fn snapshot() -> (f64, f64) {
        let mut counters = ProcessMemoryCounters {
            cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
            page_fault_count: 0,
            peak_working_set_size: 0,
            working_set_size: 0,
            quota_peak_paged_pool_usage: 0,
            quota_paged_pool_usage: 0,
            quota_peak_non_paged_pool_usage: 0,
            quota_non_paged_pool_usage: 0,
            pagefile_usage: 0,
            peak_pagefile_usage: 0,
        };
        // SAFETY: 当前进程句柄与结构体布局/大小按 Win32 API 约定，调用只读统计。
        let ok =
            unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
        if ok == 0 {
            (0.0, 0.0)
        } else {
            (
                counters.pagefile_usage as f64 / 1_048_576.0,
                counters.working_set_size as f64 / 1_048_576.0,
            )
        }
    }
}

#[cfg(not(windows))]
mod mem {
    pub fn snapshot() -> (f64, f64) {
        (0.0, 0.0)
    }
}

fn sample() -> Mem {
    mem::snapshot()
}

fn print_result(key: &str, mem: Mem, extra: &str) {
    println!(
        "RESULT {key} private_mb={:.2} ws_mb={:.2}{extra}",
        mem.0, mem.1
    );
}

/// 真实时间推进 + Harness 虚拟帧时钟推进，让后台解析落地、淡入走完。
fn pump<A: cpui::App>(harness: &mut Harness<A>, millis: u64) {
    let deadline = Instant::now() + Duration::from_millis(millis);
    while Instant::now() < deadline {
        harness.advance(Duration::from_millis(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.settle();
}

fn setup(size: (u32, u32)) -> Setup {
    Setup::new()
        .size(size.0, size.1)
        .fonts(aimio_app::document_fonts())
}

fn run_empty() -> Result<bool, String> {
    let mut harness = Harness::with(
        setup((1400, 900)),
        aimio_app::offscreen("empty", None, None, false),
    );
    harness.settle();
    pump(&mut harness, PUMP_MS);
    print_result("empty", sample(), "");
    Ok(false)
}

fn run_gallery(dir: PathBuf) -> Result<bool, String> {
    if !dir.is_dir() {
        return Err(format!("not a directory: {}", dir.display()));
    }
    let mut harness = Harness::with(
        setup((1400, 900)),
        aimio_app::offscreen("gallery", Some(dir.clone()), Some(dir), false),
    );
    harness.settle();
    pump(&mut harness, PUMP_MS);
    print_result("gallery", sample(), "");
    Ok(false)
}

fn write_doc(path: &PathBuf, index: usize) {
    let body = format!(
        "# Document {index:02}\n\n这是一段用于缩略图内存压力测试的正文，混合 **粗体** 与 `inline_code()`，\n\
         包含中文、English words 与列表：\n\n- 条目一：缩略只解析前缀，不整篇加载\n\
         - 条目二：进入目录后按顺序后台加载\n- 条目三：切目录即清空\n\n\
         ```rust\nfn thumbnail_{index}() {{\n    let value = {index};\n    println!(\"{{value}}\");\n}}\n```\n\n\
         > 引用块：{index}\n\n| 列一 | 列二 |\n| --- | --- |\n| a | b |\n\n\
         {}\n",
        "正文段落填充用于撑出多行缩略内容，验证解析缓存与渲染缓存的释放。".repeat(4)
    );
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, body).expect("write synthetic doc");
}

fn run_cycle() -> Result<bool, String> {
    let root = std::env::temp_dir().join(format!("aimio-mem-cycle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("sub")).map_err(|e| e.to_string())?;
    for index in 0..40 {
        write_doc(&root.join(format!("d{index:02}.md")), index);
        write_doc(&root.join(format!("sub/s{index:02}.md")), index + 100);
    }
    let root_name = root
        .file_name()
        .and_then(|name| name.to_str())
        .expect("root name")
        .to_owned();

    let mut harness = Harness::with(
        setup((1400, 900)),
        aimio_app::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    pump(&mut harness, 600);
    let base_ws = sample();
    let mut inside: Vec<Mem> = Vec::new();
    let mut outside: Vec<Mem> = Vec::new();
    for _ in 0..10 {
        harness.click(Role::Button, "sub");
        harness.settle();
        pump(&mut harness, PUMP_MS);
        inside.push(sample());
        harness.click(Role::Button, &root_name);
        harness.settle();
        pump(&mut harness, PUMP_MS);
        outside.push(sample());
    }
    // 离开宫格（打开文档）：清空缩略缓存。
    harness.click(Role::Button, "d00");
    harness.settle();
    pump(&mut harness, 120);
    let left = sample();

    println!(
        "CYCLE inside_mb={:?}",
        inside
            .iter()
            .map(|m| (m.0 * 100.0).round() / 100.0)
            .collect::<Vec<_>>()
    );
    println!(
        "CYCLE outside_mb={:?}",
        outside
            .iter()
            .map(|m| (m.0 * 100.0).round() / 100.0)
            .collect::<Vec<_>>()
    );
    let median = |series: &[Mem]| -> f64 {
        let mut values: Vec<f64> = series.iter().map(|sample| sample.0).collect();
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    };
    let first_inside = inside[0].0;
    let last_inside = inside[inside.len() - 1].0;
    let first_out = outside[0].0;
    let last_out = outside[outside.len() - 1].0;
    // 用前半与后半的中位数比较（避免单次后台/分配器波动误判累积泄漏）。
    let half = inside.len() / 2;
    let growth = (median(&inside[half..]) - median(&inside[..half]))
        .max(median(&outside[half..]) - median(&outside[..half]));
    print_result(
        "cycle",
        outside[outside.len() - 1],
        &format!(
            " root_mb={:.2} first_in={:.2} last_in={:.2} first_out={:.2} \
             last_out={:.2} after_leave={:.2} growth={:.2}",
            base_ws.0, first_inside, last_inside, first_out, last_out, left.0, growth
        ),
    );
    // 稳态不得随进出次数持续累积（给分配器留 2.5 MB 波动余量）。
    let failed = growth > 2.5;
    println!(
        "cycle growth check: {:.2} MB (limit 2.5 MB) {}",
        growth,
        if failed { "FAIL" } else { "PASS" }
    );
    let _ = std::fs::remove_dir_all(&root);
    Ok(failed)
}

fn run_all(gallery_dir: Option<PathBuf>) -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let run = |args: &[&str]| -> Result<Vec<(String, f64, f64, String)>, String> {
        let output = Command::new(&exe)
            .args(args)
            .output()
            .map_err(|e| format!("spawn {}: {e}", exe.display()))?;
        let text = String::from_utf8_lossy(&output.stdout);
        let mut rows = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("RESULT ") {
                let mut parts = rest.split_whitespace();
                let key = parts.next().unwrap_or("?").to_owned();
                let mut private = 0.0;
                let mut ws = 0.0;
                let mut extra = Vec::new();
                for part in parts {
                    if let Some(value) = part.strip_prefix("private_mb=") {
                        private = value.parse().unwrap_or(0.0);
                    } else if let Some(value) = part.strip_prefix("ws_mb=") {
                        ws = value.parse().unwrap_or(0.0);
                    } else {
                        extra.push(part);
                    }
                }
                rows.push((key, private, ws, extra.join(" ")));
            }
        }
        if !output.status.success() {
            print!("{}", String::from_utf8_lossy(&output.stderr));
            // cycle 场景失败时仍可能打印了结果；一并向调用方报告失败。
            return Err(format!("scenario {:?} exited with {}", args, output.status));
        }
        Ok(rows)
    };

    let mut failed = false;
    let mut table: Vec<(String, f64, f64, String)> = Vec::new();
    let empty = run(&["empty"])?.into_iter().next();
    if let Some(row) = empty.clone() {
        table.push(row);
    } else {
        return Err("empty scenario printed no result".to_owned());
    }
    if let Some(dir) = gallery_dir {
        let dir_text = dir.display().to_string();
        if let Some(row) = run(&["gallery", &dir_text])?.into_iter().next() {
            table.push(row);
        }
    }
    // cycle 会自检（失败退出）；这里捕获失败但不提前中断，仍打印表格。
    match run(&["cycle"]) {
        Ok(rows) => table.extend(rows),
        Err(error) => {
            println!("cycle scenario failed: {error}");
            failed = true;
        }
    }
    println!("\n=== mem_probe summary (Windows private commit / working set, MB) ===");
    for (key, private, ws, extra) in &table {
        println!(
            "  {:<10} private={:6.2}  ws={:6.2}  {}",
            key, private, ws, extra
        );
    }
    if let Some(empty) = empty
        && let Some((_, private, _, _)) = table.iter().find(|(key, _, _, _)| key == "gallery")
    {
        println!(
            "  gallery overhead vs empty: {:+.2} MB private",
            private - empty.1
        );
    }
    if failed {
        println!("mem_probe: FAIL");
        return Ok(true);
    }
    println!("mem_probe: PASS");
    Ok(false)
}
