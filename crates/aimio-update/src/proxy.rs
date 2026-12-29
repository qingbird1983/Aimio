//! 本地代理自动识别与 `ureq` 代理配置（Q-064）。
//!
//! 识别优先级：
//! 1. Windows 系统代理（注册表 `Internet Settings` 的 `ProxyEnable` + `ProxyServer`）；
//! 2. 标准环境变量（`HTTPS_PROXY` / `HTTP_PROXY` / `ALL_PROXY`，大小写兼容）；
//! 3. 常见本地代理软件端口并行探测（Clash / Mihomo / v2rayN / v2rayA / Shadowsocks 等），
//!    通过极轻的 SOCKS5 / HTTP `CONNECT` 握手确认协议，避免误认普通本地服务。

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// 自动识别到的代理来源（用于界面展示给用户核对）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxySource {
    /// Windows 系统代理设置。
    System,
    /// 进程环境变量（`HTTPS_PROXY` / `HTTP_PROXY` / `ALL_PROXY`）。
    Env,
    /// 本机回环常见代理端口探测。
    LocalPort,
}

/// 一次本地代理自动识别的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedProxy {
    pub url: String,
    pub source: ProxySource,
}

/// 常见本地代理端口（按国内主流客户端默认端口排序）。
/// 元组第二项为 `true` 表示该端口常见为纯 SOCKS5（优先输出 `socks5h://`）。
const CANDIDATE_PORTS: &[(u16, bool)] = &[
    (7897, false),  // Clash Verge Rev / Mihomo Party (mixed)
    (7890, false),  // Clash / Clash for Windows / Mihomo (mixed)
    (10809, false), // v2rayN (HTTP)
    (10808, true),  // v2rayN (mixed / SOCKS5)
    (20171, false), // v2rayA (HTTP)
    (20170, true),  // v2rayA (SOCKS5)
    (1087, false),  // ShadowsocksX / Surge (HTTP)
    (1080, true),   // 通用 SOCKS5
    (1081, true),   // 备用 SOCKS5
];

const CONNECT_TIMEOUT: Duration = Duration::from_millis(80);
const IO_TIMEOUT: Duration = Duration::from_millis(120);

/// 自动识别本机可用的本地代理；未检测到返回 `None`。
///
/// 会做短暂的本地回环端口探测（并行，总耗时通常 ≤ 150ms），请在后台线程调用。
pub fn detect_local_proxy() -> Option<DetectedProxy> {
    if let Some(url) = read_system_proxy() {
        return Some(DetectedProxy {
            url,
            source: ProxySource::System,
        });
    }
    if let Some(url) = read_env_proxy() {
        return Some(DetectedProxy {
            url,
            source: ProxySource::Env,
        });
    }
    probe_common_ports().and_then(|url| {
        // 握手通过后再做一次真实外网连通验证（审计 43·41）：坏上游被选中后
        // 全功能失败且无诊断；验证失败不选，回退无代理直连路径。
        test_proxy(&url).ok().map(|_| DetectedProxy {
            url,
            source: ProxySource::LocalPort,
        })
    })
}

/// 为 `ureq` 构建器应用代理；`proxy = None` 时显式清空，防止关闭代理开关后仍受环境变量影响。
pub fn apply_proxy(
    builder: ureq::config::ConfigBuilder<ureq::typestate::AgentScope>,
    proxy: Option<&str>,
) -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    let Some(url) = proxy.map(str::trim).filter(|value| !value.is_empty()) else {
        return builder.proxy(None);
    };
    // 配置了代理但 URL 解析失败时不能静默直连：用必然失败的本地代理兜底。
    let parsed = ureq::Proxy::new(url)
        .or_else(|_| ureq::Proxy::new("http://127.0.0.1:1"))
        .ok();
    builder.proxy(parsed)
}

/// 通过给定代理发一次轻量 HTTPS 请求(204 探针),验证代理是否真的能连通外网。
///
/// 在后台线程调用;连接 8s、等响应 10s 超时。成功返回 `Ok`,失败返回原因文本。
pub fn test_proxy(proxy: &str) -> Result<(), String> {
    const PROBE_URL: &str = "https://www.gstatic.com/generate_204";
    let builder = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_recv_response(Some(Duration::from_secs(10)));
    let agent = ureq::Agent::new_with_config(apply_proxy(builder, Some(proxy)).build());
    agent
        .get(PROBE_URL)
        .call()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn read_env_proxy() -> Option<String> {
    const VARS: [&str; 6] = [
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "ALL_PROXY",
        "all_proxy",
    ];
    for name in VARS {
        if let Ok(value) = std::env::var(name)
            && let Some(url) = normalize_detected_url(&value, "http")
        {
            return Some(url);
        }
    }
    None
}

/// 解析 Windows 注册表 `Internet Settings\ProxyServer` 的值。
///
/// 支持两种常见形态：
/// - 单一地址：`127.0.0.1:7897`、`http://127.0.0.1:7897`、`socks5://127.0.0.1:10808`
/// - 分号分隔多协议：`http=127.0.0.1:7890;https=127.0.0.1:7890;socks=127.0.0.1:10808`
///   （优先取 `https`，其次 `http`，最后 `socks` 映射为 `socks5h://`）。
pub fn parse_windows_proxy_server(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed.contains('=') {
        return normalize_detected_url(trimmed, "http");
    }
    let mut https = None;
    let mut http = None;
    let mut socks = None;
    for entry in trimmed.split(';') {
        let Some((key, value)) = entry.trim().split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match key.as_str() {
            "https" => https = normalize_detected_url(value, "http"),
            "http" => http = normalize_detected_url(value, "http"),
            "socks" | "socks5" => socks = normalize_detected_url(value, "socks5h"),
            _ => {}
        }
    }
    https.or(http).or(socks)
}

fn normalize_detected_url(raw: &str, default_scheme: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let url = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("{default_scheme}://{trimmed}")
    };
    ureq::Proxy::new(&url).ok()?;
    Some(url)
}

/// 并行探测常见本地代理端口，按候选表优先级返回第一个确认的代理地址。
fn probe_common_ports() -> Option<String> {
    let results: Vec<Option<String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = CANDIDATE_PORTS
            .iter()
            .map(|&(port, prefer_socks)| scope.spawn(move || probe_port(port, prefer_socks)))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().ok().flatten())
            .collect()
    });
    results.into_iter().flatten().next()
}

/// 探测单个本机回环端口是否运行着 SOCKS5 或 HTTP 代理。
pub(crate) fn probe_port(port: u16, prefer_socks: bool) -> Option<String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let socks_ok = probe_socks5(addr);
    if socks_ok && prefer_socks {
        return Some(format!("socks5h://127.0.0.1:{port}"));
    }
    if probe_http_connect(addr) {
        return Some(format!("http://127.0.0.1:{port}"));
    }
    if socks_ok {
        return Some(format!("socks5h://127.0.0.1:{port}"));
    }
    None
}

fn probe_socks5(addr: SocketAddr) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    // SOCKS5 握手：版本 5、1 种认证方式、0x00 无认证。
    if stream.write_all(&[0x05, 0x01, 0x00]).is_err() {
        return false;
    }
    let mut reply = [0u8; 2];
    // 回 `[05, 0x00]` 才是「选中无认证」；要求用户名/密码的服务器回 `[05, 0xFF]`
    // （无可接受方法，RFC 1928），把它当可用代理会让自动检测产出必然握手失败的
    // 地址（审计 18·10。HTTP 侧同理由 CONNECT 407 不在白名单排除）。
    stream.read_exact(&mut reply).is_ok() && reply[0] == 0x05 && reply[1] == 0x00
}

fn probe_http_connect(addr: SocketAddr) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    // 目标为 0.0.0.0:0：代理本地即刻返回 HTTP/1.x 错误响应，不发任何外网流量。
    let req = b"CONNECT 0.0.0.0:0 HTTP/1.1\r\nHost: 0.0.0.0:0\r\n\r\n";
    if stream.write_all(req).is_err() {
        return false;
    }
    let mut buf = [0u8; 16];
    let Ok(read) = stream.read(&mut buf) else {
        return false;
    };
    is_proxy_connect_reply(&buf[..read])
}

/// 判定 `CONNECT 0.0.0.0:0` 的响应是否来自 HTTP 代理（纯函数，便于单测）。
///
/// 代理对坏目标的典型响应是 200（建立）/ 403（禁止）/ 405（方法不允许）/ 502（上游不可达）；
/// 普通 HTTP 服务器不认识 CONNECT，回 400 / 501——据此排除误判。
/// 状态行须形如 `HTTP/1.<minor> <3 位数字>`（其后为空白或到此截断）；
/// 响应不足、非数字、畸形状态码一律判否。
fn is_proxy_connect_reply(reply: &[u8]) -> bool {
    let Some(rest) = reply.strip_prefix(b"HTTP/1.") else {
        return false;
    };
    let [minor, b' ', h, m, l, tail @ ..] = rest else {
        return false;
    };
    let digits_ok = [h, m, l].iter().all(|byte| byte.is_ascii_digit());
    // 状态码后必须是空白（或响应在此截断），排除 `2000` 这类四位畸形。
    let boundary_ok = tail.first().map(u8::is_ascii_whitespace).unwrap_or(true);
    if !minor.is_ascii_digit() || !digits_ok || !boundary_ok {
        return false;
    }
    let code = u16::from(h - b'0') * 100 + u16::from(m - b'0') * 10 + u16::from(l - b'0');
    matches!(code, 200 | 403 | 405 | 502)
}

#[cfg(windows)]
fn read_system_proxy() -> Option<String> {
    win_registry::read_internet_proxy().and_then(|raw| parse_windows_proxy_server(&raw))
}

#[cfg(not(windows))]
fn read_system_proxy() -> Option<String> {
    None
}

/// 纯 Win32 `advapi32::RegGetValueW` 读取当前用户系统代理（零新依赖、无子进程开销）。
#[cfg(windows)]
mod win_registry {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    // WinSDK: ((HKEY)(ULONG_PTR)((LONG)0x80000001))，64 位需符号扩展。
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    const ERROR_SUCCESS: i32 = 0;

    const SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut u8,
            pcb_data: *mut u32,
        ) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        OsStr::new(text).encode_wide().chain(Some(0)).collect()
    }

    pub(super) fn read_internet_proxy() -> Option<String> {
        let subkey = wide(SUBKEY);
        let enable_name = wide("ProxyEnable");
        let mut enabled: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: 传入有效以 NUL 结尾的 UTF-16 键名和 4 字节缓冲区，`RegGetValueW` 只写 `size` 字节内。
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                enable_name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut enabled as *mut u32).cast::<u8>(),
                &mut size,
            )
        };
        if status != ERROR_SUCCESS || enabled == 0 {
            return None;
        }

        let server_name = wide("ProxyServer");
        let mut bytes: u32 = 0;
        // SAFETY: 传空指针查询所需字节长度。
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                server_name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut bytes,
            )
        };
        if status != ERROR_SUCCESS || !(2..=16 * 1024).contains(&bytes) {
            return None;
        }
        let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
        let mut cap = (buf.len() * 2) as u32;
        // SAFETY: `buf` 字节容量至少为 `cap`，`RegGetValueW` 保证写入 NUL 结尾的 UTF-16 串。
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                server_name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast::<u8>(),
                &mut cap,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16(&buf[..len]).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn parses_single_and_multi_protocol_windows_proxy_strings() {
        assert_eq!(
            parse_windows_proxy_server("127.0.0.1:7897").as_deref(),
            Some("http://127.0.0.1:7897")
        );
        assert_eq!(
            parse_windows_proxy_server("http://127.0.0.1:7890/").as_deref(),
            Some("http://127.0.0.1:7890")
        );
        assert_eq!(
            parse_windows_proxy_server("http=127.0.0.1:7890;https=127.0.0.1:7891;ftp=127.0.0.1:21")
                .as_deref(),
            Some("http://127.0.0.1:7891")
        );
        assert_eq!(
            parse_windows_proxy_server("socks=127.0.0.1:10808").as_deref(),
            Some("socks5h://127.0.0.1:10808")
        );
        assert_eq!(parse_windows_proxy_server(""), None);
        assert_eq!(parse_windows_proxy_server("   "), None);
    }

    #[test]
    fn probes_mock_socks5_and_http_proxy_ports() {
        // 模拟 SOCKS5 代理端口
        let socks = TcpListener::bind("127.0.0.1:0").unwrap();
        let socks_port = socks.local_addr().unwrap().port();
        let socks_thread = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = socks.accept() {
                let mut buf = [0u8; 3];
                let _ = stream.read_exact(&mut buf);
                if buf[0] == 0x05 {
                    let _ = stream.write_all(&[0x05, 0x00]);
                }
            }
        });
        assert_eq!(
            probe_port(socks_port, true).as_deref(),
            Some(format!("socks5h://127.0.0.1:{socks_port}").as_str())
        );
        socks_thread.join().unwrap();

        // 要求认证的 SOCKS5 回 `[05, 0xFF]`（无可接受方法）：不得判为可用代理
        // （审计 18·10——选它必然握手失败）。
        let auth_socks = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_port = auth_socks.local_addr().unwrap().port();
        let auth_thread = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = auth_socks.accept() {
                let mut buf = [0u8; 3];
                let _ = stream.read_exact(&mut buf);
                let _ = stream.write_all(&[0x05, 0xFF]);
            }
        });
        assert_eq!(
            probe_port(auth_port, true),
            None,
            "auth-required socks5 must be rejected"
        );
        auth_thread.join().unwrap();

        // 模拟 HTTP 代理端口（不识别 SOCKS5，对 CONNECT 回 405——代理的典型拒绝响应）。
        let http = TcpListener::bind("127.0.0.1:0").unwrap();
        let http_port = http.local_addr().unwrap().port();
        let http_thread = std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = http.accept() {
                    let mut buf = [0u8; 64];
                    if let Ok(n) = stream.read(&mut buf)
                        && buf[..n].starts_with(b"CONNECT ")
                    {
                        let _ = stream.write_all(b"HTTP/1.1 405 Method Not Allowed\r\n\r\n");
                        break;
                    }
                }
            }
        });
        assert_eq!(
            probe_port(http_port, false).as_deref(),
            Some(format!("http://127.0.0.1:{http_port}").as_str())
        );
        http_thread.join().unwrap();
    }

    #[test]
    fn rejects_plain_http_server_answering_bad_request() {
        // 发现 6：普通 HTTP 服务器不认识 CONNECT，回 400/501——不得误判为代理。
        let plain = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = plain.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = plain.accept() {
                    let mut buf = [0u8; 64];
                    if let Ok(n) = stream.read(&mut buf)
                        && buf[..n].starts_with(b"CONNECT ")
                    {
                        let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
                    }
                }
            }
        });
        assert_eq!(probe_port(port, false), None);
        handle.join().unwrap();
    }

    #[test]
    fn proxy_connect_reply_requires_proxy_status_code() {
        // 代理对 CONNECT 0.0.0.0:0 的典型响应：200（建立）/ 403 / 405 / 502。
        for ok in [
            "HTTP/1.1 200 Connection established\r\n\r\n",
            "HTTP/1.1 403 Forbidden\r\n\r\n",
            "HTTP/1.1 405 Method Not Allowed\r\n\r\n",
            "HTTP/1.1 502 Bad Gateway\r\n\r\n",
            "HTTP/1.0 200 OK\r\n\r\n",
            "HTTP/1.1 200", // 响应在此截断也应判是（已含完整状态行）
        ] {
            assert!(is_proxy_connect_reply(ok.as_bytes()), "{ok}");
        }
        // 普通服务器对未知方法的响应（400/501）、畸形 / 截断响应：一律判否。
        for bad in [
            "HTTP/1.1 400 Bad Request\r\n\r\n",
            "HTTP/1.1 501 Not Implemented\r\n\r\n",
            "HTTP/1.1 404 Not Found\r\n\r\n",
            "HTTP/1.1 500 Internal Server Error\r\n\r\n",
            "HTTP/1.1 2000 Weird\r\n\r\n",
            "HTTP/1.1  200\r\n",
            "HTTP/1.1 20a\r\n",
            "HTTP/2 200\r\n",
            "HTTP/1.1",
            "HTTP/1.",
            "",
            "SSH-2.0-Mock\r\n",
        ] {
            assert!(!is_proxy_connect_reply(bad.as_bytes()), "{bad}");
        }
    }

    #[test]
    fn rejects_non_proxy_tcp_listener() {
        // 模拟一个既不是 SOCKS5 也不返回 HTTP/1.x 的普通服务
        let plain = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = plain.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = plain.accept() {
                    let _ = stream.write_all(b"SSH-2.0-Mock\r\n");
                }
            }
        });
        assert_eq!(probe_port(port, false), None);
        handle.join().unwrap();
    }

    #[test]
    fn windows_system_proxy_ffi_reads_safely() {
        // 真实调用一次 Win32 `RegGetValueW`（只读当前用户设置，无论开关与否都不应 panic），
        // 若本机开启了系统代理，返回值必须可被 `ureq::Proxy::new` 正常解析。
        if let Some(url) = read_system_proxy() {
            assert!(
                ureq::Proxy::new(&url).is_ok(),
                "detected system proxy must be valid: {url}"
            );
        }
    }
}
