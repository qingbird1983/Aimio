//! 设置 › 关于：版本 / 许可证 + 应用内更新（自动检查开关 / 手动检查 /
//! 下载进度 / 一键安装并重启）。
//!
//! 协议 / 版本比较 / 下载校验 / 安装器启动在 `aimio-update`；本模块只管
//! immediate-mode 状态机、后台线程 + mpsc + Waker 与关于页渲染。

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use aimio_i18n::t;
use aimio_update::{ReleaseInfo, UpdateError};
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{card, group_label, row_divider, setting_row};
use crate::ui::tokens::{SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_4};

/// 启动检查延迟（秒）：避开启动加载文档 / 扫描工作区的峰值。
const STARTUP_CHECK_DELAY: f64 = 2.5;
/// 下载进度轮询节拍（后台线程只写原子量，UI 每帧读）。
const DOWNLOAD_POLL: Duration = Duration::from_millis(150);

/// 关于页 / 应用更新状态机。
#[derive(Debug, Clone)]
pub(crate) enum UpdateState {
    /// 尚未检查（本次会话未查过，或启动检查被关闭 / debug 跳过）。
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading {
        received: u64,
        total: u64,
    },
    Downloaded {
        path: PathBuf,
        size: u64,
    },
    /// 安装器已启动；应用即将退出（失败回落到 `Failed`）。
    Installing,
    Failed(String),
}

/// 应用内更新的瞬态状态（放 App 上跨帧存活）。
pub(crate) struct UpdateUi {
    state: UpdateState,
    /// 最近一次发现的可用版本：取消下载 / 下载失败后回落。
    last_release: Option<ReleaseInfo>,
    /// 当前下载的取消令牌（审计 39 Nice 12：UI「取消下载」按钮置位）。
    cancel: Option<aimio_update::CancelToken>,
    progress: Arc<AtomicU64>,
    check_manual: bool,
    check_rx: Option<Receiver<Result<ReleaseInfo, UpdateError>>>,
    download_rx: Option<Receiver<Result<(PathBuf, u64), UpdateError>>>,
    install_rx: Option<Receiver<Result<(), UpdateError>>>,
    startup_checked: bool,
    startup_at: Option<f64>,
}

impl Default for UpdateUi {
    fn default() -> Self {
        Self {
            state: UpdateState::Idle,
            last_release: None,
            cancel: None,
            progress: Arc::new(AtomicU64::new(0)),
            check_manual: false,
            check_rx: None,
            download_rx: None,
            install_rx: None,
            startup_checked: false,
            startup_at: None,
        }
    }
}

/// 关于页：版本 / 许可证信息卡 + 更新分组。
pub(crate) fn render_about(app: &mut App, ui: &mut Ui<'_>) {
    let version = env!("CARGO_PKG_VERSION").to_owned();
    card(ui, |ui| {
        let muted = ui.theme().muted_foreground;
        setting_row(ui, t!("settings-about-version"), "", |ui| {
            ui.text(version.clone()).text_color(muted);
        });
        row_divider(ui);
        let license = t!("settings-about-license-value").to_string();
        setting_row(ui, t!("settings-about-license"), "", |ui| {
            ui.text(license).text_color(muted);
        });
    });
    render_updates(app, ui);
}

enum UpdateAction {
    Check,
    Download(ReleaseInfo),
    Install(PathBuf),
}

fn render_updates(app: &mut App, ui: &mut Ui<'_>) {
    group_label(ui, t!("settings-group-updates"));
    let mut action: Option<UpdateAction> = None;
    card(ui, |ui| {
        setting_row(
            ui,
            t!("settings-update-auto-check"),
            t!("settings-update-auto-check-desc"),
            |ui| {
                let mut auto = app.config.updates.auto_check;
                ui.switch(&mut auto, "")
                    .aria_label(t!("settings-update-auto-check"));
                if auto != app.config.updates.auto_check {
                    app.config.updates.auto_check = auto;
                    save_config(app);
                }
            },
        );
        row_divider(ui);
        let muted = ui.theme().muted_foreground;
        let small = ui.theme().font_size_sm;
        ui.row()
            .w_fill()
            .min_h(SETTINGS_ROW_MIN_H)
            .items_center()
            .gap(SPACE_4)
            .px(SETTINGS_ROW_PAD_X)
            .py(SETTINGS_ROW_PAD_Y)
            .children(|ui| match &app.update_ui.state {
                UpdateState::Idle => {
                    let text = t!("settings-update-never-checked").to_string();
                    ui.text(text).text_size(small).text_color(muted);
                    ui.spacer();
                    if ui.button(t!("settings-update-check")).outline().clicked() {
                        action = Some(UpdateAction::Check);
                    }
                }
                UpdateState::Checking => {
                    let text = t!("settings-update-checking").to_string();
                    ui.text(text).text_size(small).text_color(muted);
                }
                UpdateState::UpToDate => {
                    let text = t!("settings-update-up-to-date").to_string();
                    ui.text(text).text_size(small).text_color(muted);
                    ui.spacer();
                    if ui.button(t!("settings-update-check")).outline().clicked() {
                        action = Some(UpdateAction::Check);
                    }
                }
                UpdateState::Available(release) => {
                    let text = t!(
                        "settings-update-available",
                        version = release.version.as_str()
                    )
                    .to_string();
                    ui.text(text).text_size(small).text_color(muted).truncate();
                    ui.spacer();
                    let label = t!(
                        "settings-update-download-btn",
                        version = release.version.as_str()
                    )
                    .to_string();
                    if ui.button(label).primary().clicked() {
                        action = Some(UpdateAction::Download(release.clone()));
                    }
                }
                UpdateState::Downloading { received, total } => {
                    let text = t!(
                        "settings-update-downloading",
                        received = format_bytes(*received),
                        total = format_bytes(*total)
                    )
                    .to_string();
                    ui.text(text).text_size(small).text_color(muted).truncate();
                    ui.spacer();
                    let fraction = (*total > 0).then_some(*received as f64 / *total as f64);
                    ui.progress(fraction).w(160.);
                    if ui
                        .button(t!("settings-update-cancel-download"))
                        .outline()
                        .clicked()
                        && let Some(cancel) = app.update_ui.cancel.as_ref()
                    {
                        cancel.cancel();
                    }
                }
                UpdateState::Downloaded { path, size } => {
                    let text =
                        t!("settings-update-install-ready", size = format_bytes(*size)).to_string();
                    ui.text(text).text_size(small).text_color(muted).truncate();
                    ui.spacer();
                    if ui
                        .button(t!("settings-update-install-btn"))
                        .primary()
                        .clicked()
                    {
                        action = Some(UpdateAction::Install(path.clone()));
                    }
                }
                UpdateState::Installing => {
                    let text = t!("settings-update-installing").to_string();
                    ui.text(text).text_size(small).text_color(muted);
                }
                UpdateState::Failed(reason) => {
                    let text = t!("settings-update-failed", reason = reason.as_str()).to_string();
                    ui.text(text).text_size(small).text_color(muted).truncate();
                    ui.spacer();
                    if ui.button(t!("settings-update-retry")).outline().clicked() {
                        action = Some(UpdateAction::Check);
                    }
                }
            });
    });
    match action {
        Some(UpdateAction::Check) => start_check(app, ui, true),
        Some(UpdateAction::Download(release)) => start_download(app, ui, release),
        Some(UpdateAction::Install(path)) => start_install(app, ui, path),
        None => {}
    }
}

/// 每帧：启动自动检查计时 + 收割检查 / 下载 / 安装线程结果。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    if !app.update_ui.startup_checked {
        let wanted = !cfg!(debug_assertions)
            && !app.mock
            && app.config_file.is_some()
            && app.config.updates.auto_check;
        if !wanted {
            app.update_ui.startup_checked = true;
        } else {
            let now = ui.elapsed().as_secs_f64();
            let due = *app
                .update_ui
                .startup_at
                .get_or_insert(now + STARTUP_CHECK_DELAY);
            if now >= due {
                app.update_ui.startup_checked = true;
                app.update_ui.startup_at = None;
                start_check(app, ui, false);
            }
        }
    }
    if let Some(rx) = app.update_ui.check_rx.take() {
        match rx.try_recv() {
            Ok(result) => {
                let manual = app.update_ui.check_manual;
                apply_check_result(app, result, manual);
            }
            Err(TryRecvError::Empty) => app.update_ui.check_rx = Some(rx),
            Err(TryRecvError::Disconnected) => {
                app.update_ui.state = UpdateState::Failed("update worker stopped".into());
            }
        }
    }
    if let Some(rx) = app.update_ui.download_rx.take() {
        match rx.try_recv() {
            Ok(Ok((path, size))) => {
                // size 由后台线程取好随结果带回（审计 39 Nice 13）：收割帧只消费，不做 IO。
                app.update_ui.state = UpdateState::Downloaded { path, size };
            }
            Ok(Err(UpdateError::Cancelled)) => {
                // 只在仍处于下载态时回落：用户取消后立刻重新下载时，
                // 迟到的旧 Cancelled 不能打断新一轮下载。
                if matches!(app.update_ui.state, UpdateState::Downloading { .. }) {
                    app.update_ui.state = match app.update_ui.last_release.clone() {
                        Some(release) => UpdateState::Available(release),
                        None => UpdateState::Idle,
                    };
                }
            }
            Ok(Err(error)) => {
                let reason = error.to_string();
                app.message =
                    Some(t!("settings-update-failed", reason = reason.as_str()).to_string());
                app.update_ui.state = UpdateState::Failed(reason);
            }
            Err(TryRecvError::Empty) => app.update_ui.download_rx = Some(rx),
            Err(TryRecvError::Disconnected) => {
                app.update_ui.state = UpdateState::Failed("download worker stopped".into());
            }
        }
    }
    if let Some(rx) = app.update_ui.install_rx.take() {
        match rx.try_recv() {
            Ok(Ok(())) => {
                let _ = app.save_cache();
                save_config(app);
                ui.quit();
            }
            Ok(Err(error)) => {
                let reason = error.to_string();
                app.message =
                    Some(t!("settings-update-failed", reason = reason.as_str()).to_string());
                app.update_ui.state = UpdateState::Failed(reason);
            }
            Err(TryRecvError::Empty) => app.update_ui.install_rx = Some(rx),
            Err(TryRecvError::Disconnected) => {
                app.update_ui.state = UpdateState::Failed("installer worker stopped".into());
            }
        }
    }
    if let UpdateState::Downloading { received, .. } = &mut app.update_ui.state {
        *received = app.update_ui.progress.load(Ordering::Relaxed);
        ui.request_repaint_after(DOWNLOAD_POLL);
    }
}

/// 手动检查（关于页按钮）/ 启动自动检查（`manual = false`，失败静默）。
fn start_check(app: &mut App, ui: &mut Ui<'_>, manual: bool) {
    if matches!(
        app.update_ui.state,
        UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing
    ) {
        return;
    }
    app.update_ui.state = UpdateState::Checking;
    app.update_ui.check_manual = manual;
    let (tx, rx) = std::sync::mpsc::channel();
    app.update_ui.check_rx = Some(rx);
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    let waker = ui.waker();
    thread::spawn(move || {
        let result = aimio_update::fetch_latest_resilient(proxy.as_deref());
        let _ = tx.send(result);
        waker.wake();
    });
}

/// 检查结果 → 状态机；`manual` 时才用 toast 反馈（启动检查静默）。
fn apply_check_result(app: &mut App, result: Result<ReleaseInfo, UpdateError>, manual: bool) {
    let (state, toast) = check_outcome(result, aimio_update::current_version(), manual);
    if let Some(toast) = toast {
        app.message = Some(toast);
    }
    app.update_ui.last_release = match &state {
        UpdateState::Available(release) => Some(release.clone()),
        _ => None,
    };
    app.update_ui.state = state;
}

/// 纯状态判定（可单测）：是否新版本 → `Available`，否则 `UpToDate`/`Failed`。
fn check_outcome(
    result: Result<ReleaseInfo, UpdateError>,
    current: &str,
    manual: bool,
) -> (UpdateState, Option<String>) {
    match result {
        Ok(release) if release.is_newer_than(current) => {
            // 发现新版本总是提示（启动自动检查也应可见）；只有失败/无更新保持启动静默。
            let toast = Some(
                t!(
                    "settings-update-available",
                    version = release.version.as_str()
                )
                .to_string(),
            );
            (UpdateState::Available(release), toast)
        }
        Ok(_) => {
            let toast = manual.then(|| t!("settings-update-up-to-date").to_string());
            (UpdateState::UpToDate, toast)
        }
        Err(error) => {
            let reason = error.to_string();
            let toast =
                manual.then(|| t!("settings-update-failed", reason = reason.as_str()).to_string());
            (UpdateState::Failed(reason), toast)
        }
    }
}

/// 后台下载安装包（流式写盘 + SHA-256 校验在 `aimio-update`）。
fn start_download(app: &mut App, ui: &mut Ui<'_>, release: ReleaseInfo) {
    let asset = release.asset.clone();
    let total = asset.size;
    app.update_ui.last_release = Some(release);
    app.update_ui.progress.store(0, Ordering::Relaxed);
    app.update_ui.state = UpdateState::Downloading { received: 0, total };
    let (tx, rx) = std::sync::mpsc::channel();
    app.update_ui.download_rx = Some(rx);
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    let progress = app.update_ui.progress.clone();
    let cancel = aimio_update::CancelToken::new();
    app.update_ui.cancel = Some(cancel.clone());
    let waker = ui.waker();
    thread::spawn(move || {
        let dest = aimio_update::default_download_dir();
        let result =
            aimio_update::download(&asset, &dest, proxy.as_deref(), &cancel, |(received, _)| {
                progress.store(received, Ordering::Relaxed);
            });
        // 文件大小在后台线程取好随结果带回（审计 39 Nice 13）：收割帧只消费，不做 IO。
        let result = result.map(|path| {
            let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
            (path, size)
        });
        let _ = tx.send(result);
        waker.wake();
    });
}

/// 任一窗口（主窗或文档子窗）有未保存编辑：安装前必须拒绝——cpui 的 quit
/// 是硬退（`event_loop.exit()`），不走关窗确认，子窗口改动会直接丢失（审计 39 Must 1）。
fn any_unsaved(app: &App) -> bool {
    app.dirty
        || app
            .doc_windows
            .sessions
            .values()
            .any(|session| session.dirty)
}

/// 启动静默安装器；任一窗口有未保存改动先拒绝（安装会硬退整个进程）。
fn start_install(app: &mut App, ui: &mut Ui<'_>, path: PathBuf) {
    if any_unsaved(app) {
        app.message = Some(t!("settings-update-dirty-doc").to_string());
        return;
    }
    app.update_ui.state = UpdateState::Installing;
    let (tx, rx) = std::sync::mpsc::channel();
    app.update_ui.install_rx = Some(rx);
    let waker = ui.waker();
    thread::spawn(move || {
        let result = aimio_update::run_installer(&path);
        let _ = tx.send(result);
        waker.wake();
    });
}

/// 字节数 → "12.3 MB"（进度与就绪文案共用）。
pub(crate) fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = KB * 1024.;
    const GB: f64 = MB * 1024.;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_update::InstallerAsset;

    fn release(version: &str) -> ReleaseInfo {
        ReleaseInfo {
            tag: format!("v{version}"),
            version: version.to_owned(),
            title: None,
            notes: None,
            asset: InstallerAsset {
                name: format!("aimio-{version}-setup.exe"),
                url: format!(
                    "https://github.com/qingbird1983/Aimio/releases/download/v{version}/aimio-{version}-setup.exe"
                ),
                size: 1024,
                sha256: Some("0".repeat(64)),
            },
        }
    }

    #[test]
    fn newer_release_is_offered() {
        let (state, toast) = check_outcome(Ok(release("0.2.0")), "0.1.0", false);
        assert!(matches!(state, UpdateState::Available(ref r) if r.version == "0.2.0"));
        let startup_toast = toast.expect("startup check announces the new version");
        assert!(startup_toast.contains("0.2.0"));

        let (state, toast) = check_outcome(Ok(release("0.2.0")), "0.1.0", true);
        assert!(matches!(state, UpdateState::Available(_)));
        assert!(toast.is_some(), "manual check reports the new version");
    }

    #[test]
    fn same_release_is_up_to_date() {
        let (state, _) = check_outcome(Ok(release("0.1.0")), "0.1.0", false);
        assert!(matches!(state, UpdateState::UpToDate));
    }

    #[test]
    fn failure_is_reported_only_on_manual_check() {
        let (state, toast) = check_outcome(Err(UpdateError::HttpStatus(403)), "0.1.0", false);
        assert!(matches!(state, UpdateState::Failed(ref reason) if reason.contains("403")));
        assert!(toast.is_none());

        let (state, toast) = check_outcome(Err(UpdateError::HttpStatus(403)), "0.1.0", true);
        assert!(matches!(state, UpdateState::Failed(_)));
        assert!(toast.is_some());
    }

    /// 审计 39 Must 1：安装 quit 是硬退，主窗干净但任一文档子窗脏也必须拒绝。
    #[test]
    fn install_guard_blocks_when_any_window_is_dirty() {
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        assert!(!any_unsaved(&app), "a clean app may install");

        app.dirty = true;
        assert!(any_unsaved(&app), "a dirty main window must block install");
        app.dirty = false;

        let window = cpui::Window::named(("doc", 7));
        let child = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.doc_windows.sessions.insert(window, Box::new(child));
        assert!(!any_unsaved(&app), "a clean child window does not block");
        app.doc_windows
            .sessions
            .get_mut(&window)
            .expect("child inserted above")
            .dirty = true;
        assert!(
            any_unsaved(&app),
            "a dirty document child window must block install"
        );
    }

    #[test]
    fn formats_byte_counts() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(20 * 1024 * 1024), "20.0 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.00 GB");
    }
}
