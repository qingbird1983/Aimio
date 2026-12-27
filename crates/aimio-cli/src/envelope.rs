//! 统一响应 envelope、输出格式与原子写盘。

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::error::{CliError, ErrorCode, io_error};

pub const ENVELOPE_SCHEMA: &str = "aimio.core/v1";
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Json,
    Jsonl,
    Text,
}

impl OutputFormat {
    pub fn parse(raw: &str) -> Result<Self, CliError> {
        match raw {
            "json" => Ok(Self::Json),
            "jsonl" => Ok(Self::Jsonl),
            "text" => Ok(Self::Text),
            other => Err(CliError::invalid_argument(format!(
                "invalid --format `{other}` (expected json|jsonl|text)"
            ))),
        }
    }
}

fn quote(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

/// 成功 envelope：固定字段序 `schema, ok, command, data, warnings`。
pub fn success_envelope(command: &str, data: &Value, warnings: &[String]) -> String {
    let data = serde_json::to_string(data).unwrap_or_else(|_| "null".to_owned());
    let warnings = serde_json::to_string(warnings).unwrap_or_else(|_| "[]".to_owned());
    format!(
        "{{\"schema\":\"{ENVELOPE_SCHEMA}\",\"ok\":true,\"command\":{},\"data\":{data},\"warnings\":{warnings}}}",
        quote(command)
    )
}

/// 失败 envelope：固定字段序 `schema, ok, command, error{code,message,details}, warnings`。
pub fn error_envelope(command: &str, error: &CliError, warnings: &[String]) -> String {
    let details = serde_json::to_string(&error.details).unwrap_or_else(|_| "{}".to_owned());
    let warnings = serde_json::to_string(warnings).unwrap_or_else(|_| "[]".to_owned());
    format!(
        "{{\"schema\":\"{ENVELOPE_SCHEMA}\",\"ok\":false,\"command\":{},\"error\":{{\"code\":{},\"message\":{},\"details\":{details}}},\"warnings\":{warnings}}}",
        quote(command),
        quote(error.code.as_str()),
        quote(&error.message)
    )
}

/// 写结果：默认 stdout；`--output` 走同目录临时文件 + rename 原子替换。
pub fn write_result(output: Option<&str>, text: &str) -> Result<(), CliError> {
    match output {
        None | Some("-") => write_stdout(text),
        Some(path) => atomic_write(Path::new(path), text.as_bytes()),
    }
}

pub fn write_stdout(text: &str) -> Result<(), CliError> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    lock.write_all(text.as_bytes())
        .and_then(|()| lock.flush())
        .map_err(|error| io_error("write stdout", &error))
}

/// 显式写盘的原子替换（同目录临时文件 + rename）；`edit --in-place` 等命令共用。
pub fn write_atomic_text(path: &Path, text: &str) -> Result<(), CliError> {
    atomic_write(path, text.as_bytes())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    let parent = path
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_owned());
    let pid = std::process::id();
    let mut temp: Option<(PathBuf, std::fs::File)> = None;
    for attempt in 0..1000u32 {
        let candidate = parent.join(format!(".{name}.tmp-{pid}-{attempt}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp = Some((candidate, file));
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(io_error("create temporary output file", &error)),
        }
    }
    let Some((temp_path, mut file)) = temp else {
        return Err(CliError::new(
            ErrorCode::IoError,
            "could not create a unique temporary output file",
        ));
    };
    let write_result = file
        .write_all(bytes)
        .and_then(|()| file.flush())
        .map_err(|error| io_error("write temporary output file", &error));
    drop(file);
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&temp_path, path) {
        let _ = std::fs::remove_file(&temp_path);
        return Err(io_error("replace output file", &error));
    }
    Ok(())
}
