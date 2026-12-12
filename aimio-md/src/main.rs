#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Aimio-MD 入口（薄壳，只调 `aimio-app`——standards/01 §2）。
//!
//! 正式版不弹控制台窗口（`windows_subsystem = "windows"`）；debug 构建保留控制台，
//! 方便看日志。

fn main() {
    if let Err(error) = aimio_app::run() {
        // 薄壳只报退出码：错误细节由 UI 层自行呈现（对话框/日志）。
        eprintln!("aimio-md: {error}");
        std::process::exit(1);
    }
}
