#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Aimio 入口（薄壳，只调 `aimio-app`——standards/01 §2）。
//!
//! 正式版不弹控制台窗口（`windows_subsystem = "windows"`）；debug 构建保留控制台，
//! 方便看日志。

fn main() {
    aimio_app::run();
}
