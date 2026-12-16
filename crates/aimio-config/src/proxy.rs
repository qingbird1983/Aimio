//! 全局网络代理配置与地址规范化（Q-064）。
//!
//! 保持零网络依赖：这里只负责配置持久化结构与用户输入解析；
//! 实际的本地代理自动识别在 `aimio-update::proxy`。

use serde::{Deserialize, Serialize};

/// 代理配置模式：自动识别本地代理，或手动填端口/地址。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyMode {
    #[default]
    Auto,
    Manual,
}

/// 全局网络代理设置（更新下载、翻译与模型目录共用；本地模型端点如 Ollama 自动直连）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxySettings {
    /// 是否启用代理（默认关闭：零侵入，不改变未配置用户的直连行为）。
    pub enabled: bool,
    /// 自动识别本地代理，或使用下方手动填写的地址。
    pub mode: ProxyMode,
    /// 手动模式输入：支持纯端口号（如 `7890`）、`host:port` 或完整 URL（`http://` / `socks5://`）。
    pub address: String,
}

/// 手动代理地址校验失败原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyAddressError {
    Empty,
    Invalid,
}

const ALLOWED_SCHEMES: [&str; 6] = ["http", "https", "socks4", "socks4a", "socks5", "socks5h"];

/// 把用户输入的端口或代理 URL 规范化为标准代理 URL。
///
/// - 纯端口号（`1..=65535`）→ `http://127.0.0.1:{port}`；
/// - `host:port` → `http://{host}:{port}`；
/// - 带协议头 → 校验协议在 `http/https/socks4/socks4a/socks5/socks5h` 内且主机有效。
pub fn normalize_proxy_address(raw: &str) -> Result<String, ProxyAddressError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ProxyAddressError::Empty);
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(ProxyAddressError::Invalid);
    }
    if trimmed.chars().all(|ch| ch.is_ascii_digit()) {
        let port: u16 = trimmed.parse().map_err(|_| ProxyAddressError::Invalid)?;
        if port == 0 {
            return Err(ProxyAddressError::Invalid);
        }
        return Ok(format!("http://127.0.0.1:{port}"));
    }

    let (scheme, rest) = if let Some((scheme, rest)) = trimmed.split_once("://") {
        let lower = scheme.to_ascii_lowercase();
        if !ALLOWED_SCHEMES.contains(&lower.as_str()) {
            return Err(ProxyAddressError::Invalid);
        }
        (lower, rest)
    } else if trimmed.contains(':') {
        ("http".to_owned(), trimmed)
    } else {
        return Err(ProxyAddressError::Invalid);
    };

    let authority = rest.trim_end_matches('/');
    if authority.is_empty() || authority.contains('/') {
        return Err(ProxyAddressError::Invalid);
    }
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, right)| right);
    if !valid_host_port(host_port) {
        return Err(ProxyAddressError::Invalid);
    }
    Ok(format!("{scheme}://{authority}"))
}

fn valid_host_port(host_port: &str) -> bool {
    if host_port.is_empty() {
        return false;
    }
    let (host, port) = if let Some(rest) = host_port.strip_prefix('[') {
        let Some((ipv6, tail)) = rest.split_once(']') else {
            return false;
        };
        let port = if tail.is_empty() {
            None
        } else if let Some(port) = tail.strip_prefix(':') {
            Some(port)
        } else {
            return false;
        };
        (ipv6, port)
    } else if let Some((h, p)) = host_port.rsplit_once(':') {
        (h, Some(p))
    } else {
        (host_port, None)
    };
    if host.is_empty() {
        return false;
    }
    match port {
        None => true,
        Some(p) => p.parse::<u16>().is_ok_and(|n| n > 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_port_host_port_and_full_urls() {
        assert_eq!(
            normalize_proxy_address("7890"),
            Ok("http://127.0.0.1:7890".to_owned())
        );
        assert_eq!(
            normalize_proxy_address("  7897 "),
            Ok("http://127.0.0.1:7897".to_owned())
        );
        assert_eq!(
            normalize_proxy_address("127.0.0.1:10809"),
            Ok("http://127.0.0.1:10809".to_owned())
        );
        assert_eq!(
            normalize_proxy_address("HTTP://127.0.0.1:7890/"),
            Ok("http://127.0.0.1:7890".to_owned())
        );
        assert_eq!(
            normalize_proxy_address("socks5://127.0.0.1:10808"),
            Ok("socks5://127.0.0.1:10808".to_owned())
        );
        assert_eq!(
            normalize_proxy_address("socks5h://user:pass@127.0.0.1:10808"),
            Ok("socks5h://user:pass@127.0.0.1:10808".to_owned())
        );
        assert_eq!(
            normalize_proxy_address("http://[::1]:7890"),
            Ok("http://[::1]:7890".to_owned())
        );
    }

    #[test]
    fn rejects_empty_and_malformed_proxy_addresses() {
        assert_eq!(normalize_proxy_address(""), Err(ProxyAddressError::Empty));
        assert_eq!(
            normalize_proxy_address("   "),
            Err(ProxyAddressError::Empty)
        );
        assert_eq!(
            normalize_proxy_address("0"),
            Err(ProxyAddressError::Invalid)
        );
        assert_eq!(
            normalize_proxy_address("70000"),
            Err(ProxyAddressError::Invalid)
        );
        assert_eq!(
            normalize_proxy_address("ftp://127.0.0.1:21"),
            Err(ProxyAddressError::Invalid)
        );
        assert_eq!(
            normalize_proxy_address("http://"),
            Err(ProxyAddressError::Invalid)
        );
        assert_eq!(
            normalize_proxy_address("http://127.0.0.1:0"),
            Err(ProxyAddressError::Invalid)
        );
        assert_eq!(
            normalize_proxy_address("not a proxy"),
            Err(ProxyAddressError::Invalid)
        );
        assert_eq!(
            normalize_proxy_address("127.0.0.1:7890/extra"),
            Err(ProxyAddressError::Invalid)
        );
        assert_eq!(
            normalize_proxy_address("http://[::1]junk"),
            Err(ProxyAddressError::Invalid)
        );
        assert_eq!(
            normalize_proxy_address("http://[::1]:notaport"),
            Err(ProxyAddressError::Invalid)
        );
    }
}
