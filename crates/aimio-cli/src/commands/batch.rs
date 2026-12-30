//! `batch`：JSONL 请求批处理（每行 `{"id","command","args"}` → 每行一个响应 envelope）。

use serde_json::{Map, Value, json};

use super::{Response, dispatch, read_input};
use crate::args::ParsedArgs;
use crate::envelope::{OutputFormat, error_envelope, success_envelope};
use crate::error::{CliError, ErrorCode};

fn args_to_argv(args: &Map<String, Value>) -> Vec<String> {
    let mut argv = Vec::new();
    for (key, value) in args {
        let flag = format!("--{}", key.trim_start_matches('-'));
        match value {
            Value::Null => {}
            Value::Bool(true) => argv.push(flag),
            Value::Bool(false) => {}
            Value::String(text) => {
                argv.push(flag);
                argv.push(text.clone());
            }
            Value::Number(number) => {
                argv.push(flag);
                argv.push(number.to_string());
            }
            Value::Array(_) | Value::Object(_) => {
                argv.push(flag);
                argv.push(serde_json::to_string(value).unwrap_or_else(|_| "null".to_owned()));
            }
        }
    }
    argv
}

fn with_id(id: &Value, envelope: &str) -> String {
    let id = serde_json::to_string(id).unwrap_or_else(|_| "null".to_owned());
    format!("{{\"id\":{id},{}", &envelope[1..])
}

fn error_line(id: &Value, command: &str, error: CliError) -> String {
    with_id(id, &error_envelope(command, &error, &[]))
}

/// 处理一行请求：返回（响应行，是否成功）。成功与否由 dispatch 结果直接给出，
/// 不靠在序列化文本里找 `"ok":false`（审计 39 Nice 15——那是一个无人看守的
/// 「成功 data 不得含 ok:false 字样」隐藏约束）。
fn run_line(line: &str, line_number: usize) -> (String, bool) {
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => {
            return (
                error_line(
                    &Value::Null,
                    "batch",
                    CliError::new(
                        ErrorCode::InvalidInput,
                        format!("batch line {line_number} is not valid JSON: {error}"),
                    )
                    .with_details(json!({ "line": line_number, "reason": error.to_string() })),
                ),
                false,
            );
        }
    };
    let Some(obj) = request.as_object() else {
        return (
            error_line(
                &Value::Null,
                "batch",
                CliError::invalid_argument("batch request must be a JSON object")
                    .with_details(json!({ "line": line_number })),
            ),
            false,
        );
    };
    let id = obj.get("id").cloned().unwrap_or(Value::Null);
    for key in obj.keys() {
        if !["id", "command", "args"].contains(&key.as_str()) {
            return (
                error_line(
                    &id,
                    obj.get("command")
                        .and_then(Value::as_str)
                        .unwrap_or("batch"),
                    CliError::invalid_argument(format!("unknown batch request field `{key}`"))
                        .with_details(json!({ "line": line_number, "field": key })),
                ),
                false,
            );
        }
    }
    let Some(command) = obj.get("command").and_then(Value::as_str) else {
        return (
            error_line(
                &id,
                "batch",
                CliError::invalid_argument("batch request requires string `command`")
                    .with_details(json!({ "line": line_number })),
            ),
            false,
        );
    };
    if command == "batch" {
        return (
            error_line(
                &id,
                command,
                CliError::invalid_argument("nested batch is not allowed")
                    .with_details(json!({ "line": line_number })),
            ),
            false,
        );
    }
    let args_value = obj.get("args").cloned().unwrap_or_else(|| json!({}));
    let Some(args_obj) = args_value.as_object() else {
        return (
            error_line(
                &id,
                command,
                CliError::invalid_argument("batch request `args` must be an object")
                    .with_details(json!({ "line": line_number })),
            ),
            false,
        );
    };
    let argv = args_to_argv(args_obj);
    // 内层 `output` 无宿主可写（顶层才写盘）：显式拒绝，不再静默丢弃后报 ok:true（审计 45 附录）。
    if args_obj
        .keys()
        .any(|key| key.trim_start_matches('-') == "output")
    {
        return (
            error_line(
                &id,
                command,
                CliError::invalid_argument(
                    "batch requests do not support `output`; write results with the top-level --output",
                )
                .with_details(json!({ "line": line_number })),
            ),
            false,
        );
    }
    let (envelope, ok) = match dispatch(command, &argv) {
        Ok((_args, response)) => (
            success_envelope(command, &response.data, &response.warnings),
            true,
        ),
        Err(error) => (error_envelope(command, &error, &[]), false),
    };
    (with_id(&id, &envelope), ok)
}

pub fn batch_command(args: &ParsedArgs) -> Result<Response, CliError> {
    if args.format != OutputFormat::Jsonl {
        return Err(CliError::invalid_argument(
            "batch only supports --format jsonl (one response envelope per line)",
        ));
    }
    let source = read_input(args.require_input()?)?;
    let summary = args.has("--summary");
    let mut output = String::new();
    let (mut ok_count, mut failed_count) = (0usize, 0usize);
    for (index, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (response, ok) = run_line(trimmed, index + 1);
        if ok {
            ok_count += 1;
        } else {
            failed_count += 1;
        }
        output.push_str(&response);
        output.push('\n');
    }
    // `--summary` 时流末尾追加一行汇总 envelope（审计 40·8：run_line 的 bool 由此
    // 真正消费）；默认仍为纯逐行流，失败与否由每行 envelope 的 `ok` 表达
    // （审计 39 Nice 14/15 的契约不变）。
    if summary {
        output.push_str(&success_envelope(
            "batch",
            &json!({
                "requests": ok_count + failed_count,
                "ok": ok_count,
                "failed": failed_count,
            }),
            &[],
        ));
        output.push('\n');
    }
    Ok(Response {
        data: Value::Null,
        warnings: Vec::new(),
        text: output,
    })
}
