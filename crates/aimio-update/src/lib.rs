//! 应用内更新通道（Q-062，ADR-0012）：GitHub Releases 查询、语义版本比较、
//! 安装包下载与校验、静默启动升级。
//!
//! 通道协议（ADR-0012 定稿）：
//! - 更新源唯一为 `GET /releases/latest`（匿名、带 UA、自动排除 draft/prerelease）；
//! - 安装资产按命名约定 `aimio-{version}-setup.exe` 定位，下载后按 assets 的
//!   `digest`（sha256）校验，不一致即删；
//! - 升级 = 用户确认后 spawn Inno 静默安装并退出应用（`/RESTARTAPPLICATIONS`
//!   完成后自动重启）。
//!
//! 依赖边界：零 UI、零 tokio（阻塞 ureq 由调用方放到后台执行器跑）；
//! 更新网络只出现在本 crate（standards/01 §2）。

pub mod download;
pub mod github;
pub mod install;
pub mod proxy;
pub mod remote_image;
pub mod version;

pub use download::{CancelToken, Progress, download, verify_file_sha256};
pub use github::{
    InstallerAsset, RELEASES_API_URL, ReleaseInfo, fetch_latest, image_agent, parse_release,
};
pub use install::run_installer;
pub use proxy::{
    DetectedProxy, ProxySource, apply_proxy, detect_local_proxy, parse_windows_proxy_server,
    test_proxy,
};
pub use remote_image::{
    REMOTE_IMAGE_MAX_BYTES, RemoteImageError, cache_path as remote_image_cache_path,
    fetch_remote_image, prune_remote_image_cache, read_cached_remote_image,
};
pub use version::{Version, compare, is_newer, parse};

/// 当前应用版本（workspace 单源：根 Cargo.toml 的 `version`）。
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// 请求标识：GitHub API 要求 UA；本应用不发送任何其他用户数据。
pub(crate) fn user_agent() -> String {
    format!("Aimio/{}", current_version())
}

/// 默认下载目录：`%TEMP%\Aimio-update`（下载失败 / 中断时半成品可整体清理）。
pub fn default_download_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("Aimio-update")
}

/// 更新通道失败集合。
#[derive(Debug)]
pub enum UpdateError {
    Io(std::io::Error),
    Http(String),
    /// HTTP 层通了但状态码非 2xx（如 GitHub 限流 403 / 速率提示）。
    HttpStatus(u16),
    Json(serde_json::Error),
    /// 响应缺必要字段（tag_name / browser_download_url）。
    MissingField(&'static str),
    /// `/latest` 的 assets 里没有符合命名约定的安装包。
    NoInstallerAsset,
    /// 体积超出 [`github::MAX_INSTALLER_BYTES`] 上限。
    TooLarge,
    DigestMismatch {
        expected: String,
        actual: String,
    },
    MissingDigest,
    Cancelled,
    UnsupportedPlatform,
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "update io error: {error}"),
            Self::Http(detail) => write!(f, "update request failed: {detail}"),
            Self::HttpStatus(status) => write!(f, "update request returned HTTP {status}"),
            Self::Json(error) => write!(f, "update json error: {error}"),
            Self::MissingField(field) => write!(f, "release response missing field: {field}"),
            Self::NoInstallerAsset => {
                write!(f, "latest release has no aimio-*-setup.exe asset")
            }
            Self::TooLarge => write!(f, "installer exceeds size limit"),
            Self::DigestMismatch { expected, actual } => {
                write!(f, "sha256 mismatch: expected {expected}, got {actual}")
            }
            Self::MissingDigest => write!(f, "release asset is missing a valid sha256 digest"),
            Self::Cancelled => write!(f, "update cancelled"),
            Self::UnsupportedPlatform => write!(f, "in-app update is Windows-only"),
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<std::io::Error> for UpdateError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
