//! 开发自动化（standards/01 §2）：样本生成 / 性能预算判定；不进入发布产物。
//! 经 `.cargo/config.toml` 的 alias 以 `cargo xtask <cmd>` 调用。

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("samples") => {
            println!("TODO(Q-005, 2026-12-04): sample generation not implemented yet")
        }
        Some("bench") => println!("TODO(Q-008, 2026-12-04): perf budget check not implemented yet"),
        _ => {
            eprintln!("usage: cargo xtask <samples|bench>");
            std::process::exit(2);
        }
    }
}
