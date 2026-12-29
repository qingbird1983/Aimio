//! GitHub Releases 更新清单查询（Q-062，ADR-0012）。
//!
//! 只读公开发布列表（含 prerelease，跳过 draft），匿名 GET、带 UA，
//! 不携带任何用户数据。安装资产按命名约定 `aimio-{version}-setup.exe` 定位。

use std::io::Read as _;
use std::time::Duration;

use serde_json::Value;

use crate::UpdateError;
use crate::version;

/// 更新清单地址（`{owner}/{repo}` 固定为本仓库）。
///
/// 用发布列表接口而非 `/releases/latest`：后者排除 prerelease，测试版渠道
/// 会 404 或永远发现不了新的测试版；列表按发布时间倒序并返回全部发布。
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/qingbird1983/Aimio/releases?per_page=10";

/// 安装包资产命名约定（installer/aimio.iss 的 OutputBaseFilename）。
pub const INSTALLER_ASSET_SUFFIX: &str = "-setup.exe";

/// 安装包下载体积上限：给到 200MB 防异常响应拖死磁盘。
pub const MAX_INSTALLER_BYTES: u64 = 200 * 1024 * 1024;

/// 当前安装包资产（GitHub Releases assets 条目的子集）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallerAsset {
    pub name: String,
    /// `browser_download_url`。
    pub url: String,
    /// 字节数（来自 assets.size，用于进度条与上限校验）。
    pub size: u64,
    /// assets.digest（`sha256:hex`）的 hex 部分；API 未提供时为 None——下载阶段
    /// 见到 None 直接拒绝（`MissingDigest`，见 download），校验是强制的，不存在
    /// 「缺失即跳过」路径（审计 43·9：注释须与行为一致，否则会误导维护者拆掉检查）。
    pub sha256: Option<String>,
}

/// 一次“有新版本”判定所需的发布信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// 发布 tag（如 `v0.2.0`）。
    pub tag: String,
    /// 剥掉 `v` 前缀的版本号（如 `0.2.0`）。
    pub version: String,
    /// 发布标题。
    pub title: Option<String>,
    /// 发布说明（Markdown 原文，由 UI 层决定怎么展示）。
    pub notes: Option<String>,
    pub asset: InstallerAsset,
}

impl ReleaseInfo {
    /// `tag` 是否比 `current` 更新；tag 怪异时保守返回 false。
    pub fn is_newer_than(&self, current: &str) -> bool {
        version::is_newer(&self.tag, current)
    }
}

/// 拉取最新发布信息：GET + JSON 解析 + 定位安装资产。
///
/// `proxy` 为规范代理 URL（如 `http://127.0.0.1:7890` / `socks5h://127.0.0.1:10808`）；
/// `None` 表示明确直连。
pub fn fetch_latest(proxy: Option<&str>) -> Result<ReleaseInfo, UpdateError> {
    fetch_with_agent(&http_agent(proxy))
}

/// 检测更新（配置代理时的稳健版）：先短超时直连探测；直连失败且配置了代理时再经代理尝试。
///
/// 背景：`api.github.com` 匿名请求按出口 IP 限流（60 次/时），共享代理出口常被限流返回
/// 403 而直连出口可用；反之若直连不通（被墙/DNS），仍回退到代理。下载不走本函数，安装
/// 资产（`github.com`）不受 API 限流、仍按调用方配置的代理走。
pub fn fetch_latest_resilient(proxy: Option<&str>) -> Result<ReleaseInfo, UpdateError> {
    let (direct_connect, direct_recv) = direct_timeouts(proxy);
    try_fetch(proxy, |candidate| {
        let (connect, recv) = if candidate.is_some() {
            (DEFAULT_CONNECT_TIMEOUT, DEFAULT_RECV_TIMEOUT)
        } else {
            (direct_connect, direct_recv)
        };
        fetch_with_agent(&http_agent_with_timeouts(candidate, connect, recv))
    })
}

/// 直连尝试的超时（审计 40·3）：短超时只服务于「直连失败后还有代理可回退」的探测
/// （P-074）；无代理用户直连是唯一路径，仍用默认超时，慢速直连不被 4s/8s 掐断。
fn direct_timeouts(proxy: Option<&str>) -> (Duration, Duration) {
    if proxy.is_some() {
        (DIRECT_CONNECT_TIMEOUT, DIRECT_RECV_TIMEOUT)
    } else {
        (DEFAULT_CONNECT_TIMEOUT, DEFAULT_RECV_TIMEOUT)
    }
}

/// 直连优先、失败且配置代理时回退代理的顺序（拆成纯函数便于单测）。
fn try_fetch<'p>(
    proxy: Option<&'p str>,
    mut attempt: impl FnMut(Option<&'p str>) -> Result<ReleaseInfo, UpdateError>,
) -> Result<ReleaseInfo, UpdateError> {
    match attempt(None) {
        Ok(info) => Ok(info),
        Err(direct_error) => match proxy {
            Some(proxy) => attempt(Some(proxy)),
            None => Err(direct_error),
        },
    }
}

fn fetch_with_agent(agent: &ureq::Agent) -> Result<ReleaseInfo, UpdateError> {
    let response = agent
        .get(RELEASES_API_URL)
        .header("accept", "application/vnd.github+json")
        .header("user-agent", crate::user_agent())
        .call()
        .map_err(|error| UpdateError::Http(error.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(UpdateError::HttpStatus(status.as_u16()));
    }
    const MAX_RELEASE_BODY_BYTES: usize = 2 * 1024 * 1024;
    let mut body = String::new();
    response
        .into_body()
        .into_reader()
        .take((MAX_RELEASE_BODY_BYTES as u64) + 1)
        .read_to_string(&mut body)
        .map_err(|error| UpdateError::Http(error.to_string()))?;
    if body.len() > MAX_RELEASE_BODY_BYTES {
        return Err(UpdateError::Http("release metadata too large".into()));
    }
    let raw: Value = serde_json::from_str(&body).map_err(UpdateError::Json)?;
    parse_release_list(&raw)
}

/// 从发布列表响应（`GET /releases`）解析最新可用发布：跳过 draft 与无法
/// 定位安装包的条目，取版本号最高的一个（含 prerelease）。
pub fn parse_release_list(raw: &Value) -> Result<ReleaseInfo, UpdateError> {
    let entries = raw
        .as_array()
        .ok_or(UpdateError::MissingField("release list"))?;
    let mut best: Option<ReleaseInfo> = None;
    let mut first_error: Option<UpdateError> = None;
    for entry in entries {
        if entry.get("draft").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        match parse_release(entry) {
            Ok(info) => {
                if version::parse(&info.version).is_none() {
                    // tag 无法解析出版本号（如 `release-1.0`）：tag_name 明明存在，
                    // 报「缺字段」会误导排障——按「没有可定位的安装资产」上报
                    // （审计 39 Should 10）。
                    if first_error.is_none() {
                        first_error = Some(UpdateError::NoInstallerAsset);
                    }
                    continue;
                }
                let newer = best
                    .as_ref()
                    .is_none_or(|current| version::is_newer(&info.tag, &current.version));
                if newer {
                    best = Some(info);
                }
            }
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    match best {
        Some(info) => Ok(info),
        None => Err(first_error.unwrap_or(UpdateError::NoInstallerAsset)),
    }
}

/// 从单个发布对象解析发布信息（单测用 fixture 不联网）。
pub fn parse_release(raw: &Value) -> Result<ReleaseInfo, UpdateError> {
    let tag = raw
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or(UpdateError::MissingField("tag_name"))?
        .trim()
        .to_owned();
    if tag.is_empty() {
        return Err(UpdateError::MissingField("tag_name"));
    }
    let version = tag.strip_prefix('v').unwrap_or(&tag).to_owned();
    let asset = raw
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|assets| {
            assets.iter().find(|asset| {
                is_installer_for(
                    asset.get("name").and_then(Value::as_str).unwrap_or(""),
                    &version,
                )
            })
        })
        .ok_or(UpdateError::NoInstallerAsset)?;
    let name = asset
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let url = asset
        .get("browser_download_url")
        .and_then(Value::as_str)
        .ok_or(UpdateError::MissingField("browser_download_url"))?;
    // 更新资产一律走 https 下载地址（审计 18·备忘）：digest 与资产同源、防不了
    // 发布仓库被篡改，强制 https 至少保住传输层 TLS 这一道纵深。
    if !url.starts_with("https://") {
        return Err(UpdateError::MissingField("https download url"));
    }
    let size = asset.get("size").and_then(Value::as_u64).unwrap_or(0);
    let sha256 = asset
        .get("digest")
        .and_then(Value::as_str)
        .and_then(digest_sha256);

    Ok(ReleaseInfo {
        tag,
        version: version.clone(),
        title: raw.get("name").and_then(Value::as_str).map(str::to_owned),
        notes: raw.get("body").and_then(Value::as_str).map(str::to_owned),
        asset: InstallerAsset {
            name: name.to_owned(),
            url: url.to_owned(),
            size,
            sha256,
        },
    })
}

/// 是否安装包资产：按命名约定 `aimio-{version}-setup.exe` 匹配，版本段须可解析。
/// 生产装配走 `is_installer_for`（tag 版本比对，审计 43·42：本函数仅测试
/// 验证命名约定的宽容形态）。
#[cfg(test)]
pub(crate) fn is_installer(asset_name: &str) -> bool {
    let lower = asset_name.to_ascii_lowercase();
    let Some(stem) = lower.strip_suffix(INSTALLER_ASSET_SUFFIX) else {
        return false;
    };
    let Some(version) = stem.strip_prefix("aimio-") else {
        return false;
    };
    version::parse(version).is_some()
}

/// 资产名必须匹配发布 tag 的版本号，避免把旧版本安装包当成本次发布。
///
/// 命名约定以 [`INSTALLER_ASSET_SUFFIX`] 为唯一真源（审计 18·20：改约定只改一处）。
fn is_installer_for(asset_name: &str, tag_version: &str) -> bool {
    let lower = asset_name.to_ascii_lowercase();
    let expected = format!(
        "aimio-{}{}",
        tag_version.to_ascii_lowercase(),
        INSTALLER_ASSET_SUFFIX
    );
    lower == expected
}

/// 把 GitHub `digest`（`sha256:hex`）剥成 hex；其他算法返回 None。
pub fn digest_sha256(digest: &str) -> Option<String> {
    let hex = digest.strip_prefix("sha256:")?;
    let hex = hex.trim();
    if hex.len() == 64 && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

/// 更新请求默认超时（连接 / 等待响应 / 单次读取）。
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_RECV_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(60);
/// 直连探测短超时：直连不通时尽快回退代理（失败也在后台线程，不卡 UI）。
const DIRECT_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const DIRECT_RECV_TIMEOUT: Duration = Duration::from_secs(8);

/// 共享的 HTTP 客户端配置：三层超时（连接 / 响应 / 单读），并显式应用代理设置。
/// 非 2xx 不在 ureq 层变成错误：`fetch_latest`/`download` 先拿 Response 限量读
/// body 提取可读原因（403 限流等专门文案因此真正可达，审计 16 备忘）。
pub fn http_agent(proxy: Option<&str>) -> ureq::Agent {
    http_agent_with_timeouts(proxy, DEFAULT_CONNECT_TIMEOUT, DEFAULT_RECV_TIMEOUT)
}

fn http_agent_with_timeouts(proxy: Option<&str>, connect: Duration, recv: Duration) -> ureq::Agent {
    let builder = ureq::Agent::config_builder()
        .timeout_connect(Some(connect))
        .timeout_recv_response(Some(recv))
        .timeout_per_read(Some(DEFAULT_READ_TIMEOUT))
        .http_status_as_error(false);
    ureq::Agent::new_with_config(crate::proxy::apply_proxy(builder, proxy).build())
}

/// 远程图片下载用的客户端（Q-073）：全局 20s 超时兜底 + 5 次重定向上限 + 可选代理。
///
/// 图片 URL 来自任意文档，比更新/翻译请求更不可信：全局超时防止慢站拖住线程，
/// 重定向上限防止跳转链失控。
pub fn image_agent(proxy: Option<&str>) -> ureq::Agent {
    // 重定向在 remote_image 里手动跟随（每跳重新校验目标地址，防止跳去本机/内网）。
    let builder = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .max_redirects(0)
        .http_status_as_error(false);
    crate::proxy::apply_proxy(builder, proxy)
        .build()
        .new_agent()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UpdateError;

    fn release_fixture() -> Value {
        serde_json::json!({
            "tag_name": "v0.2.0",
            "name": "Aimio v0.2.0",
            "body": "## 更新内容\n- 应用内更新",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "aimio-0.2.0-setup.exe",
                    "browser_download_url": "https://github.com/qingbird1983/Aimio/releases/download/v0.2.0/aimio-0.2.0-setup.exe",
                    "size": 20971520,
                    "digest": "sha256:ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789",
                    "content_type": "application/octet-stream"
                },
                {
                    "name": "RELEASES.md",
                    "browser_download_url": "https://example.com/RELEASES.md",
                    "size": 1024
                }
            ]
        })
    }

    #[test]
    fn parses_release_and_locates_installer() {
        let info = parse_release(&release_fixture()).unwrap();
        assert_eq!(info.tag, "v0.2.0");
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.title.as_deref(), Some("Aimio v0.2.0"));
        assert!(info.notes.unwrap().contains("应用内更新"));
        assert_eq!(info.asset.name, "aimio-0.2.0-setup.exe");
        assert_eq!(info.asset.size, 20_971_520);
        assert_eq!(
            info.asset.sha256.as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
        );
        assert_eq!(
            info.asset.url.rsplit('/').next(),
            Some("aimio-0.2.0-setup.exe")
        );
    }

    #[test]
    fn newer_tag_compares_against_current() {
        let info = parse_release(&release_fixture()).unwrap();
        assert!(info.is_newer_than("0.1.0"));
        assert!(!info.is_newer_than("0.2.0"));
        assert!(!info.is_newer_than("1.0.0"));
    }

    #[test]
    fn resilient_fetch_prefers_direct_then_falls_back_to_proxy() {
        let ok = || parse_release(&release_fixture());
        let mut calls: Vec<Option<&str>> = Vec::new();
        let direct_ok = try_fetch(Some("http://127.0.0.1:7897"), |candidate| {
            calls.push(candidate);
            ok()
        });
        assert!(direct_ok.is_ok());
        assert_eq!(calls, vec![None], "direct success must not touch the proxy");

        calls.clear();
        let fallback = try_fetch(Some("http://127.0.0.1:7897"), |candidate| {
            calls.push(candidate);
            match candidate {
                None => Err(UpdateError::HttpStatus(403)),
                Some(_) => ok(),
            }
        });
        assert!(
            fallback.is_ok(),
            "proxy retry after a direct failure must win"
        );
        assert_eq!(calls, vec![None, Some("http://127.0.0.1:7897")]);

        calls.clear();
        let proxy_error = try_fetch(Some("http://127.0.0.1:7897"), |candidate| {
            calls.push(candidate);
            Err(match candidate {
                None => UpdateError::Http("direct down".into()),
                Some(_) => UpdateError::HttpStatus(403),
            })
        });
        assert!(matches!(proxy_error, Err(UpdateError::HttpStatus(403))));
        assert_eq!(calls.len(), 2);

        calls.clear();
        let no_proxy = try_fetch(None, |candidate| {
            calls.push(candidate);
            Err(UpdateError::HttpStatus(403))
        });
        assert!(matches!(no_proxy, Err(UpdateError::HttpStatus(403))));
        assert_eq!(calls, vec![None], "without a proxy there is no retry");
    }

    /// 非 https 的下载地址直接拒绝（审计 18·备忘）：发布侧被篡改时至少保住 TLS。
    #[test]
    fn rejects_non_https_download_urls() {
        let mut raw = release_fixture();
        raw["assets"][0]["browser_download_url"] = serde_json::json!(
            "http://github.com/qingbird1983/Aimio/releases/download/v0.2.0/aimio-0.2.0-setup.exe"
        );
        assert!(matches!(
            parse_release(&raw),
            Err(UpdateError::MissingField("https download url"))
        ));
    }

    #[test]
    fn rejects_installer_asset_from_a_different_version() {
        let mut raw = release_fixture();
        raw["assets"] = serde_json::json!([
            {
                "name": "aimio-0.1.0-setup.exe",
                "browser_download_url": "https://example.com/old.exe",
                "size": 1024,
                "digest": "sha256:ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789"
            }
        ]);
        assert!(matches!(
            parse_release(&raw),
            Err(UpdateError::NoInstallerAsset)
        ));
    }

    #[test]
    fn rejects_release_without_installer_asset() {
        let mut raw = release_fixture();
        raw["assets"] = serde_json::json!([
            { "name": "RELEASES.md", "browser_download_url": "https://example.com/x.md", "size": 1 }
        ]);
        assert!(matches!(
            parse_release(&raw),
            Err(UpdateError::NoInstallerAsset)
        ));

        assert!(matches!(
            parse_release(&serde_json::json!({})),
            Err(UpdateError::MissingField("tag_name"))
        ));
    }

    fn release_with(tag: &str, prerelease: bool, draft: bool) -> Value {
        let version = tag.strip_prefix('v').unwrap_or(tag);
        let mut raw = release_fixture();
        raw["tag_name"] = serde_json::json!(tag);
        raw["name"] = serde_json::json!(format!("Aimio {tag}"));
        raw["prerelease"] = serde_json::json!(prerelease);
        raw["draft"] = serde_json::json!(draft);
        raw["assets"][0]["name"] = serde_json::json!(format!("aimio-{version}-setup.exe"));
        raw["assets"][0]["browser_download_url"] = serde_json::json!(format!(
            "https://github.com/qingbird1983/Aimio/releases/download/{tag}/aimio-{version}-setup.exe"
        ));
        raw
    }

    /// 测试版渠道（唯一发布是 prerelease）也能被发现；`/releases/latest` 会 404。
    #[test]
    fn release_list_accepts_prerelease_only_channel() {
        let list = serde_json::json!([
            release_with("v0.2.0-rc.1", true, false),
            release_with("v0.1.0", true, false),
        ]);
        let info = parse_release_list(&list).unwrap();
        assert_eq!(info.tag, "v0.2.0-rc.1");
        assert!(info.is_newer_than("0.1.0"));
    }

    #[test]
    fn release_list_skips_drafts_and_broken_entries_and_picks_highest_version() {
        let mut no_asset = release_with("v0.8.0", false, false);
        no_asset["assets"] = serde_json::json!([
            { "name": "notes.md", "browser_download_url": "https://example.com/notes.md", "size": 1 }
        ]);
        let list = serde_json::json!([
            release_with("v9.0.0", false, true),
            no_asset,
            release_with("v0.2.0", false, false),
            release_with("v0.1.0", true, false),
        ]);
        assert_eq!(parse_release_list(&list).unwrap().tag, "v0.2.0");

        let reordered = serde_json::json!([
            release_with("v0.1.0", true, false),
            release_with("v0.3.0-beta.1", true, false),
            release_with("v0.2.0", false, false),
        ]);
        assert_eq!(parse_release_list(&reordered).unwrap().tag, "v0.3.0-beta.1");
    }

    #[test]
    fn release_list_without_usable_release_reports_error() {
        assert!(matches!(
            parse_release_list(&serde_json::json!([])),
            Err(UpdateError::NoInstallerAsset)
        ));
        assert!(matches!(
            parse_release_list(&serde_json::json!([release_with("v0.1.0", true, true)])),
            Err(UpdateError::NoInstallerAsset)
        ));
        assert!(matches!(
            parse_release_list(&serde_json::json!({ "message": "not a list" })),
            Err(UpdateError::MissingField("release list"))
        ));
    }

    /// 审计 39 Should 10：tag 无法解析出版本号的发布（如 `release-1.0`，此前该
    /// 分支零测试且误报 `missing field: tag_name`）被跳过；纯怪异列表报
    /// 「无安装资产」而不是误导性的缺字段。
    #[test]
    fn release_list_skips_unparseable_tags_and_reports_no_installer_asset() {
        let mut weird = release_fixture();
        weird["tag_name"] = serde_json::json!("release-1.0");
        weird["name"] = serde_json::json!("Aimio release-1.0");
        weird["assets"][0] = serde_json::json!({
            "name": "aimio-release-1.0-setup.exe",
            "browser_download_url": "https://github.com/qingbird1983/Aimio/releases/download/release-1.0/aimio-release-1.0-setup.exe",
            "size": 1024
        });
        // 混有正常发布：怪异条目被跳过，取正常发布。
        let list = serde_json::json!([weird, release_with("v0.1.0", true, false)]);
        assert_eq!(parse_release_list(&list).unwrap().tag, "v0.1.0");

        // 只有怪异 tag：按「无安装资产」上报，不再说 tag_name 缺失。
        let only_weird = serde_json::json!([weird]);
        assert!(matches!(
            parse_release_list(&only_weird),
            Err(UpdateError::NoInstallerAsset)
        ));
    }

    #[test]
    fn installer_asset_matching_follows_convention() {
        assert!(is_installer("aimio-0.2.0-setup.exe"));
        assert!(is_installer("Aimio-0.2.0-Setup.exe"));
        assert!(!is_installer("aimio-setup.exe"), "缺版本号段");
        assert!(!is_installer("aimio-latest-setup.exe"), "版本段须可解析");
        assert!(!is_installer("aimio-0.2.0.zip"));
        assert!(!is_installer("RELEASES.md"));
        assert!(!is_installer(""));
    }

    #[test]
    fn digest_requires_sha256_hex() {
        assert!(
            digest_sha256(
                "sha256:ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789"
            )
            .is_some()
        );
        assert!(digest_sha256("sha256:short").is_none());
        assert!(
            digest_sha256("md5:ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789")
                .is_none()
        );
        assert!(digest_sha256("sha256:zzzz").is_none());
    }
}

#[cfg(test)]
mod timeout_tests {
    use super::*;

    /// 审计 40·3：无代理用户的直连尝试是唯一路径，必须用默认超时；
    /// 有代理可回退时才用短超时快探。
    #[test]
    fn direct_timeout_is_full_budget_without_a_proxy_fallback() {
        let (connect, recv) = direct_timeouts(None);
        assert_eq!(connect, DEFAULT_CONNECT_TIMEOUT);
        assert_eq!(recv, DEFAULT_RECV_TIMEOUT);
        let (connect, recv) = direct_timeouts(Some("http://127.0.0.1:7890"));
        assert_eq!(connect, DIRECT_CONNECT_TIMEOUT);
        assert_eq!(recv, DIRECT_RECV_TIMEOUT);
    }
}
