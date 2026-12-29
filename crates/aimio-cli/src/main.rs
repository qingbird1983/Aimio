//! `aimio-core` 入口：参数解析、命令分发、envelope 输出与退出码映射。

use std::io::Write;

use aimio_cli::envelope::{error_envelope, success_envelope, write_result, write_stdout};
use aimio_cli::error::CliError;
use aimio_cli::{OutputFormat, dispatch, known_command};

fn emit_error(command: &str, error: CliError) -> i32 {
    let line = format!("{}\n", error_envelope(command, &error, &[]));
    let exit = error.code.exit_code();
    if write_stdout(&line).is_err() {
        let stderr = std::io::stderr();
        let mut lock = stderr.lock();
        let _ = writeln!(lock, "aimio-core: failed to write error envelope to stdout");
    }
    exit
}

fn run_command(command: &str, rest: &[String]) -> i32 {
    match dispatch(command, rest) {
        Ok((args, response)) => {
            let text_output = if response.text.ends_with('\n') {
                response.text
            } else {
                format!("{}\n", response.text)
            };
            let body = if args.command == "batch" {
                // batch 已经是逐行 envelope 流（每行自带 id），不再套一层 envelope。
                text_output
            } else {
                match args.format {
                    OutputFormat::Json | OutputFormat::Jsonl => format!(
                        "{}\n",
                        success_envelope(&args.command, &response.data, &response.warnings)
                    ),
                    OutputFormat::Text => text_output,
                }
            };
            match write_result(args.output.as_deref(), &body) {
                Ok(()) => 0,
                Err(error) => emit_error(&args.command, error),
            }
        }
        Err(error) => emit_error(command, error),
    }
}

fn run() -> i32 {
    let mut raw: Vec<String> = Vec::new();
    for argument in std::env::args_os().skip(1) {
        match argument.into_string() {
            Ok(text) => raw.push(text),
            Err(invalid) => {
                return emit_error(
                    "unknown",
                    CliError::invalid_argument(format!(
                        "argument is not valid UTF-8: {}",
                        invalid.to_string_lossy()
                    )),
                );
            }
        }
    }
    if raw.is_empty() {
        return run_command("help", &[]);
    }
    let first = raw[0].as_str();
    if first == "-h" || first == "--help" {
        return run_command("help", &[]);
    }
    if first == "-V" || first == "--version" {
        return run_command("version", &[]);
    }
    if first.starts_with('-') {
        return emit_error(
            "unknown",
            CliError::invalid_argument(format!("unexpected option `{first}` before command")),
        );
    }
    if !known_command(first) {
        return emit_error(
            first,
            CliError::invalid_argument(format!(
                "unknown command `{first}` (run `aimio-core capabilities` for the command list)"
            )),
        );
    }
    let rest = &raw[1..];
    if rest
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        return run_command("help", &[first.to_owned()]);
    }
    run_command(first, rest)
}

fn main() {
    // 中文错误/帮助消息在 GBK conhost 乱码：启动设 UTF-8 输出码页（审计 43·21；
    // 管道消费不受影响，这里只救直接终端显示）。
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetConsoleOutputCP(code_page: u32);
        }
        SetConsoleOutputCP(65001);
    }
    let code = std::panic::catch_unwind(run).unwrap_or_else(|_| {
        let error = CliError::internal("panic caught at command boundary");
        emit_error("unknown", error)
    });
    std::process::exit(code);
}
