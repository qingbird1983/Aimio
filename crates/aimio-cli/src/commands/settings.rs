//! `settings`：配置读取 / 校验 / 路径（Q-206；只读脱敏、不改配置、不打印密钥）。
//!
//! 校验与版本迁移口径全部走 `aimio-config::Config::load`；`show` 只改序列化结果里
//! 的 `providers[].api_key`，不调用 `effective_api_key`、不读环境变量。

use std::path::{Path, PathBuf};

use aimio_config::{Config, ConfigError, default_path};
use serde_json::{Value, json};

use super::{Response, ensure_output_not_source, parse_action};
use crate::args::ParsedArgs;
use crate::error::{CliError, ErrorCode, io_error};

fn map_config_error(error: ConfigError) -> CliError {
    match error {
        ConfigError::Io(error) => io_error("read config file", &error),
        ConfigError::Json(error) => CliError::new(
            ErrorCode::InvalidInput,
            format!("config is not valid JSON: {error}"),
        )
        .with_details(json!({
            "line": error.line(),
            "column": error.column()
        })),
        ConfigError::Version { found, expected } => CliError::new(
            ErrorCode::InvalidInput,
            format!("unsupported config version {found} (expected {expected})"),
        )
        .with_details(json!({ "found": found, "expected": expected })),
        ConfigError::VersionNotANumber => {
            CliError::new(ErrorCode::InvalidInput, "config version is not a number")
        }
        ConfigError::MissingVersion => CliError::new(
            ErrorCode::InvalidInput,
            "config is missing its version field but contains newer fields",
        ),
    }
}

fn resolve_config_input(args: &ParsedArgs) -> Result<(PathBuf, bool), CliError> {
    match args.input.as_deref() {
        Some("-") => Err(CliError::invalid_argument(
            "settings accepts a config file path; stdin is not supported",
        )),
        Some(path) => Ok((PathBuf::from(path), true)),
        None => default_path()
            .map(|path| (path, false))
            .ok_or_else(|| CliError::new(ErrorCode::Internal, "config directory is unavailable")),
    }
}

fn redact(config: &Config) -> Result<Value, CliError> {
    let mut value = serde_json::to_value(config)
        .map_err(|error| CliError::internal(format!("serialize config failed: {error}")))?;
    if let Some(providers) = value.get_mut("providers").and_then(Value::as_array_mut) {
        for provider in providers {
            let Some(map) = provider.as_object_mut() else {
                continue;
            };
            let key = map
                .get("api_key")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned();
            let has_key = !key.is_empty();
            map.insert("api_key_set".to_owned(), json!(has_key));
            map.insert(
                "api_key".to_owned(),
                json!(if has_key { "<redacted>" } else { "" }),
            );
        }
    }
    // 代理地址支持认证 userinfo（`socks5://user:pass@host:port`，后端原样保留）——
    // show 是「脱敏」命令，凭据段必须打码（审计 39 Should 3）。
    if let Some(address) = value
        .get("proxy")
        .and_then(|proxy| proxy.get("address"))
        .and_then(Value::as_str)
    {
        let redacted = redact_proxy_address(address);
        value["proxy"]["address"] = json!(redacted);
    }
    Ok(value)
}

/// `scheme://user:pass@host:port` → `scheme://<redacted>@host:port`；无 scheme 的
/// `user:pass@host:port` 同样按 `@` 分离打码（审计 45 附录：不再明文输出凭据）。
fn redact_proxy_address(address: &str) -> String {
    if let Some((scheme, rest)) = address.split_once("://") {
        return match rest.split_once('@') {
            Some((_, host)) => format!("{scheme}://<redacted>@{host}"),
            None => address.to_owned(),
        };
    }
    match address.rsplit_once('@') {
        Some((_, host)) => format!("<redacted>@{host}"),
        None => address.to_owned(),
    }
}

pub fn settings_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let action = parse_action(args, "show", &["show", "validate", "path"])?;
    let (path, explicit) = resolve_config_input(args)?;
    let source = path.to_string_lossy().into_owned();
    ensure_output_not_source(&source, args.output.as_deref(), "config file")?;
    if action == "path" {
        let exists = Path::new(&path).exists();
        return Ok(
            Response::json(json!({ "action": "path", "path": source, "exists": exists }))
                .plain(source),
        );
    }
    let exists = path.exists();
    let config = if exists {
        Config::load_read_only(&path).map_err(map_config_error)?
    } else if explicit {
        return Err(io_error(
            "open config file",
            &std::io::Error::new(std::io::ErrorKind::NotFound, format!("{source} not found")),
        ));
    } else {
        Config::default()
    };
    match action {
        "validate" => Ok(Response::json(json!({
            "action": "validate",
            "source": source,
            "exists": exists,
            "valid": true,
            "format_version": aimio_config::FORMAT_VERSION,
            "version": config.version,
            "providers": config.providers.len(),
            "workspaces": config.workspaces.len(),
            "shortcuts": config.shortcuts.len()
        }))
        .plain("valid".to_owned())),
        "show" => {
            let redacted = redact(&config)?;
            let text = serde_json::to_string_pretty(&redacted)
                .map_err(|error| CliError::internal(format!("serialize config failed: {error}")))?;
            Ok(Response::json(json!({
                "action": "show",
                "source": source,
                "exists": exists,
                "valid": true,
                "redacted": true,
                "config": redacted
            }))
            .plain(text))
        }
        "path" => unreachable!("handled before loading config"),
        _ => unreachable!("validated --action"),
    }
}

#[cfg(test)]
mod tests {
    use super::redact_proxy_address;

    #[test]
    fn proxy_userinfo_is_redacted_with_or_without_scheme() {
        // 审计 45 附录：无 scheme 的 `user:pass@host:port` 也不得明文输出。
        assert_eq!(
            redact_proxy_address("socks5://user:pass@127.0.0.1:1080"),
            "socks5://<redacted>@127.0.0.1:1080"
        );
        assert_eq!(
            redact_proxy_address("user:pass@127.0.0.1:7890"),
            "<redacted>@127.0.0.1:7890"
        );
        assert_eq!(redact_proxy_address("127.0.0.1:7890"), "127.0.0.1:7890");
    }
}
