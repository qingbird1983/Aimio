//! 应用内更新的 UI 编排（Q-063，ADR-0012）。
//!
//! 协议 / 比较 / 下载在 `aimio-update`；本模块管状态机与 UI：启动自动检查
//! （静默失败、发现未被跳过的新版时弹对话框）、关于页的手动检查行内反馈、
//! 下载进度与「立即安装并重启」。下载进度走原子量 + 150ms 轮询回 UI
//! （与译文流式回填同款模式——进度回调在后台线程，碰不到 UI）。

use std::path::PathBuf;
use std::sync::atomic::Ordering as AtomicOrdering;
use std::time::Duration;

use aimio_i18n::{Locale, Text, fill, tr};
use aimio_update::{CancelToken, ReleaseInfo, UpdateError};
use gpui_kit::AppContext as _;
use gpui_kit::base::text::TextView;
use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::DialogFooter,
    progress::Progress,
    scroll::ScrollableElement as _,
    text::TextViewState,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Styled as _, WeakEntity, Window, div, px,
};

use crate::app::App;
use crate::settings_widgets::subtle;

/// 进度轮询间隔（与译文流式回填一致，Q-037 口径）。
const PROGRESS_POLL_DELAY: Duration = Duration::from_millis(150);
/// 启动检查的延迟：避开加载文档 / 扫描工作区的启动峰值。
const STARTUP_CHECK_DELAY: Duration = Duration::from_millis(2_500);

/// 更新状态机；对话框与关于页都按它渲染，任务完成时回写。
#[derive(Debug, Clone)]
pub(crate) enum UpdateState {
    /// 尚未检查（本次会话没查过，或启动检查被关闭 / debug 跳过）。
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
    /// 安装器已启动；应用即将退出（失败会回落到 `Failed`）。
    Installing,
    /// 检查或下载失败；「重试」回到 `Checking`（重新走一次检查，统一入口）。
    Failed(String),
}

impl App {
    /// 启动自动检查（`App::new` 里调用一次）：release 构建且配置开启时，
    /// 延后 2.5s 拉一次 `/latest`；发现未被跳过的新版弹对话框，其余完全静默。
    /// debug 构建与 `--mock-translator` 不自动查——开发 / 测试时不被打扰。
    pub(crate) fn schedule_startup_update_check(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cfg!(debug_assertions) || self.mock || !self.config.updates.auto_check {
            return;
        }
        // `gpui_kit::open_window` 的窗口根视图是 `Root` 而非 `App`（Q-064 根因）：
        // 必须保留 `AnyWindowHandle`，不能 `.downcast::<App>()`，否则恒为 None。
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STARTUP_CHECK_DELAY).await;
            let Some((proxy, need_detect)) = this
                .update(cx, |this, _| {
                    let proxy = this.effective_proxy();
                    let need_detect = this.config.proxy.enabled
                        && this.config.proxy.mode == aimio_config::ProxyMode::Auto
                        && proxy.is_none();
                    (proxy, need_detect)
                })
                .ok()
            else {
                return;
            };
            let proxy = if need_detect {
                let detected = cx
                    .background_executor()
                    .spawn(async move { aimio_update::detect_local_proxy() })
                    .await;
                let url = detected.as_ref().map(|item| item.url.clone());
                this.update(cx, |this, cx| {
                    this.proxy_ui.detected = detected;
                    this.refresh_provider_proxy(cx);
                    cx.notify();
                })
                .ok();
                url
            } else {
                proxy
            };
            let result = cx
                .background_executor()
                .spawn(async move { aimio_update::fetch_latest(proxy.as_deref()) })
                .await;
            let release = this
                .update(cx, |this, cx| {
                    let release = this.apply_check_result(result, false, cx);
                    cx.notify();
                    release
                })
                .ok()
                .flatten();
            // 弹对话框需要 window：通过 `AnyWindowHandle` 回窗内再借 `App`（窗口已关则放弃）。
            if let Some(release) = release {
                window_handle
                    .update(cx, |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.prompt_update_dialog(&release, window, cx);
                            cx.notify();
                        })
                        .ok();
                    })
                    .ok();
            }
        })
        .detach();
    }

    /// 手动检查（关于页按钮 / 失败重试）：结果与失败都行内展示，短消息走通知。
    pub(crate) fn check_for_update(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.update,
            UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing
        ) {
            return;
        }
        self.update = UpdateState::Checking;
        let proxy = self.effective_proxy();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { aimio_update::fetch_latest(proxy.as_deref()) })
                .await;
            this.update(cx, |this, cx| {
                this.apply_check_result(result, true, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 检查结果 → 状态机；`Some(release)` 表示有未被跳过的新版。
    /// `manual = false`（启动路径）不推通知——失败与"已是最新"都不打扰。
    fn apply_check_result(
        &mut self,
        result: Result<ReleaseInfo, UpdateError>,
        manual: bool,
        cx: &mut Context<Self>,
    ) -> Option<ReleaseInfo> {
        let locale = self.locale;
        match result {
            Ok(release)
                if release.is_newer_than(aimio_update::current_version())
                    && self.config.updates.skip_version.as_deref()
                        != Some(release.version.as_str()) =>
            {
                self.update = UpdateState::Available(release.clone());
                if manual {
                    self.notify_success(
                        fill(
                            tr(locale, Text::SettingsUpdateAvailable),
                            &[("version", &release.version)],
                        ),
                        cx,
                    );
                }
                Some(release)
            }
            Ok(_) => {
                self.update = UpdateState::UpToDate;
                if manual {
                    self.notify_success(tr(locale, Text::SettingsUpdateUpToDate), cx);
                }
                None
            }
            Err(error) => {
                self.update = UpdateState::Failed(error.to_string());
                if manual {
                    self.notify_error(
                        fill(
                            tr(locale, Text::SettingsUpdateFailed),
                            &[("reason", &error.to_string())],
                        ),
                        cx,
                    );
                }
                None
            }
        }
    }

    /// 开始下载安装包（对话框「立即更新」/ 关于页「下载」按钮）。
    pub(crate) fn start_update_download(&mut self, cx: &mut Context<Self>) {
        let release = match &self.update {
            UpdateState::Available(release) => release.clone(),
            _ => return,
        };
        let asset = release.asset.clone();
        let dest_dir = aimio_update::default_download_dir();
        let proxy = self.effective_proxy();
        let cancel = self.update_cancel.clone();
        let progress = self.update_progress.clone();
        progress.store(0, AtomicOrdering::Relaxed);
        self.update = UpdateState::Downloading {
            received: 0,
            total: asset.size,
        };
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    aimio_update::download(
                        &asset,
                        &dest_dir,
                        proxy.as_deref(),
                        &cancel,
                        |(received, _)| {
                            progress.store(received, AtomicOrdering::Relaxed);
                        },
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                let locale = this.locale;
                match result {
                    Ok(path) => {
                        let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                        this.update = UpdateState::Downloaded { path, size };
                    }
                    Err(UpdateError::Cancelled) => {
                        // 取消回到可重试；release 保留原资产引用。
                        this.update = UpdateState::Available(release);
                    }
                    Err(error) => {
                        this.update = UpdateState::Failed(error.to_string());
                        this.notify_error(
                            fill(
                                tr(locale, Text::SettingsUpdateFailed),
                                &[("reason", &error.to_string())],
                            ),
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();

        // 进度轮询：状态离开 Downloading（完成 / 取消 / 失败 / 窗口关闭）即停。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PROGRESS_POLL_DELAY).await;
                let stop = this
                    .update(cx, |this, cx| {
                        if let UpdateState::Downloading { received, .. } = &mut this.update {
                            let latest = this.update_progress.load(AtomicOrdering::Relaxed);
                            if *received != latest {
                                *received = latest;
                                cx.notify();
                            }
                            false
                        } else {
                            true
                        }
                    })
                    .ok()
                    .unwrap_or(true);
                if stop {
                    break;
                }
            }
        })
        .detach();
    }

    /// 取消下载（对话框「取消下载」按钮）：令牌置位，任务收尾时回落到 `Available`。
    pub(crate) fn cancel_update_download(&mut self, cx: &mut Context<Self>) {
        self.update_cancel.cancel();
        // 立刻换一把新令牌，下次下载从零开始；旧任务收尾仍写回 Available。
        self.update_cancel = CancelToken::new();
        cx.notify();
    }

    /// 「跳过此版本」：持久化到配置，该版本不再提示；行内回到未检查。
    pub(crate) fn skip_update_version(&mut self, version: &str, cx: &mut Context<Self>) {
        self.config.updates.skip_version = Some(version.to_owned());
        self.save_config(cx);
        self.notify_success(
            fill(
                tr(self.locale, Text::SettingsUpdateSkipped),
                &[("version", version)],
            ),
            cx,
        );
        self.update = UpdateState::Idle;
        cx.notify();
    }

    /// 「立即安装并重启」：有未保存编辑先拒绝（安装会退出应用）；安装器启动
    /// 成功即退出应用，交给 Inno 覆盖升级并按 `/RESTARTAPPLICATIONS` 重启。
    pub(crate) fn install_update(&mut self, cx: &mut Context<Self>) {
        let path = match &self.update {
            UpdateState::Downloaded { path, .. } => path.clone(),
            _ => return,
        };
        if self.dirty {
            self.notify_error(tr(self.locale, Text::SettingsUpdateDirtyDoc), cx);
            return;
        }
        self.update = UpdateState::Installing;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { aimio_update::run_installer(&path) })
                .await;
            match result {
                Ok(()) => {
                    this.update(cx, |this, cx| this.flush_before_close(cx)).ok();
                    cx.update(|cx| cx.quit());
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.update = UpdateState::Failed(error.to_string());
                        this.notify_error(
                            fill(
                                tr(this.locale, Text::SettingsUpdateFailed),
                                &[("reason", &error.to_string())],
                            ),
                            cx,
                        );
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 「发现新版本」对话框（启动自动检查路径）：内容随状态机切换
    /// （三按钮 → 下载进度 → 一键安装），每次渲染读 `App` 最新状态。
    pub(crate) fn prompt_update_dialog(
        &mut self,
        release: &ReleaseInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let app: Entity<Self> = cx.entity();
        let weak: WeakEntity<Self> = cx.weak_entity();
        let version = release.version.clone();
        // 对话框闭包每帧重渲，Markdown 解析状态必须在弹窗打开前一次性建好。
        let notes_md = release.notes.as_deref().unwrap_or("").trim();
        let notes_state: Option<Entity<TextViewState>> =
            (!notes_md.is_empty()).then(|| cx.new(|cx| TextViewState::markdown(notes_md, cx)));
        let current = aimio_update::current_version().to_owned();
        window.open_dialog(cx, move |dialog, _, cx| {
            let state = app.read(cx).update.clone();
            let mut footer = DialogFooter::new();
            let body = match &state {
                UpdateState::Available(_) => {
                    let app_for_skip = app.clone();
                    let version_for_skip = version.clone();
                    let app_for_update = app.clone();
                    footer = footer
                        .child(
                            Button::new("update-skip")
                                .ghost()
                                .label(tr(locale, Text::SettingsUpdateSkipVersion))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    app_for_skip.update(cx, |this, cx| {
                                        this.skip_update_version(&version_for_skip, cx)
                                    });
                                }),
                        )
                        .child(
                            Button::new("update-later")
                                .ghost()
                                .label(tr(locale, Text::SettingsUpdateRemindLater))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("update-now")
                                .primary()
                                .label(tr(locale, Text::SettingsUpdateInstallNow))
                                .on_click(move |_, _, cx| {
                                    app_for_update
                                        .update(cx, |this, cx| this.start_update_download(cx));
                                }),
                        );
                    update_dialog_notes(locale, notes_state.as_ref(), &current, cx)
                }
                UpdateState::Downloading { received, total } => {
                    let app_for_cancel = app.clone();
                    let percent = if *total > 0 {
                        (*received as f32 / *total as f32 * 100.).clamp(0., 100.)
                    } else {
                        0.
                    };
                    footer = footer.child(
                        Button::new("update-cancel-download")
                            .ghost()
                            .label(tr(locale, Text::SettingsUpdateCancelDownload))
                            .on_click(move |_, _, cx| {
                                app_for_cancel
                                    .update(cx, |this, cx| this.cancel_update_download(cx));
                            }),
                    );
                    v_flex()
                        .gap_2()
                        .child(Progress::new("update-progress").value(percent))
                        .child(div().text_size(px(12.)).text_color(subtle(cx)).child(fill(
                            tr(locale, Text::SettingsUpdateDownloading),
                            &[
                                ("received", &format_bytes(*received)),
                                ("total", &format_bytes(*total)),
                            ],
                        )))
                }
                UpdateState::Downloaded { size, .. } => {
                    let app_for_install = app.clone();
                    footer = footer
                        .child(
                            Button::new("update-close")
                                .ghost()
                                .label(tr(locale, Text::SettingsUpdateRemindLater))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("update-install")
                                .primary()
                                .label(tr(locale, Text::SettingsUpdateInstallBtn))
                                .on_click(move |_, _, cx| {
                                    app_for_install.update(cx, |this, cx| this.install_update(cx));
                                }),
                        );
                    div().text_size(px(13.)).child(fill(
                        tr(locale, Text::SettingsUpdateDownloadedReady),
                        &[("size", &format_bytes(*size))],
                    ))
                }
                UpdateState::Failed(reason) => {
                    let weak_for_close = weak.clone();
                    footer = footer.child(
                        Button::new("update-failed-close")
                            .primary()
                            .label(tr(locale, Text::SettingsUpdateRemindLater))
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                // 关闭失败对话框即回到行内状态；用户可在关于页重试。
                                weak_for_close
                                    .update(cx, |this, cx| {
                                        this.update = UpdateState::Idle;
                                        cx.notify();
                                    })
                                    .ok();
                            }),
                    );
                    div().text_size(px(13.)).child(fill(
                        tr(locale, Text::SettingsUpdateFailed),
                        &[("reason", reason)],
                    ))
                }
                _ => div()
                    .text_size(px(13.))
                    .child(tr(locale, Text::SettingsUpdateChecking)),
            };
            dialog
                .title(fill(
                    tr(locale, Text::SettingsUpdateDialogTitle),
                    &[("version", &version)],
                ))
                .w(px(520.))
                .child(body)
                .footer(footer)
        });
    }

    /// 「自动检查更新」开关的写回（同 `settings_view` 的 setter 惯例：改配置 + 落盘）。
    pub(crate) fn set_update_auto_check(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.updates.auto_check = on;
        self.save_config(cx);
        cx.notify();
    }
}

/// 对话框正文：版本对齐 + 发布说明（Markdown 预览渲染，过长滚动）。
fn update_dialog_notes(
    locale: Locale,
    notes: Option<&Entity<TextViewState>>,
    current: &str,
    cx: &gpui_kit::gpui::App,
) -> gpui_kit::gpui::Div {
    let dark = cx.theme().is_dark();
    let content: AnyElement = match notes {
        Some(state) => TextView::new(state)
            .style(crate::document_theme::dialog_notes_style(dark))
            .text_size(px(crate::document_theme::DIALOG_NOTES_BODY))
            .line_height(px(crate::document_theme::DIALOG_NOTES_LINE_HEIGHT))
            .selectable(true)
            .into_any_element(),
        None => div()
            .text_size(px(crate::document_theme::DIALOG_NOTES_BODY))
            .text_color(subtle(cx))
            .child(tr(locale, Text::SettingsUpdateNoNotes))
            .into_any_element(),
    };
    v_flex()
        .gap_2()
        .child(div().text_size(px(13.)).text_color(subtle(cx)).child(fill(
            tr(locale, Text::SettingsUpdateDialogCurrent),
            &[("current", current)],
        )))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(crate::typography::ROW_WEIGHT)
                .child(tr(locale, Text::SettingsUpdateDialogNotes)),
        )
        .child(
            v_flex()
                .id("update-notes")
                .max_h(px(260.))
                .pr(px(8.))
                .overflow_y_scrollbar()
                .child(content),
        )
}

/// 字节数 → "12.3 MB"（进度文案用；对话框与关于页共用）。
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

    #[test]
    fn formats_byte_counts() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(20 * 1024 * 1024), "20.0 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.00 GB");
    }
}
