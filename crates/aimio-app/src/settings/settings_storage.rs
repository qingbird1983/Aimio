//! 设置 › 通用 › 存储与清理（Phase-21）：按分类显示缓存占用与分类清除。
//!
//! `config.json`、用户原文与本地图片永不清理；`models-dev.json` 保留；远程图片与
//! 目录树快照清空后按需重建。占用只在需要时统计一次（进入/清完后失效），不逐帧扫盘。

use aimio_i18n::t;
use cpui::Ui;

use crate::app::App;
use crate::ui::components::{card, group_label, row_divider, setting_row};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StorageClear {
    TranslationFree,
    TranslationModel,
    RemoteImages,
    TreeSnapshots,
    All,
}

impl StorageClear {
    fn label(self) -> &'static str {
        match self {
            StorageClear::TranslationFree => t!("settings-storage-free"),
            StorageClear::TranslationModel => t!("settings-storage-model"),
            StorageClear::RemoteImages => t!("settings-storage-remote-images"),
            StorageClear::TreeSnapshots => t!("settings-storage-tree-snapshots"),
            StorageClear::All => t!("settings-storage-all"),
        }
    }
}

#[derive(Default)]
pub(crate) struct StorageUi {
    pub(crate) usage: Option<aimio_workspace::StorageUsage>,
    pub(crate) pending: Option<StorageClear>,
    /// 占用统计的在途通道（审计 35·14：递归扫整个缓存目录不能卡设置页首帧）。
    pub(crate) inflight: Option<std::sync::mpsc::Receiver<aimio_workspace::StorageUsage>>,
    /// 磁盘清理的在途通道（审计 43·5：递归删除可达数 GB，不能在渲染帧内同步做）。
    pub(crate) clear_inflight: Option<ClearInflight>,
}

/// 后台磁盘清理的归属与结果通道（收割帧按 action 与结果提示）。
pub(crate) struct ClearInflight {
    pub(crate) action: StorageClear,
    pub(crate) rx: std::sync::mpsc::Receiver<std::io::Result<()>>,
}

/// 发起后首帧的短暂等待上限：本地盘统计通常 <16ms，等效同步；慢盘/断连盘
/// 超时后显示 0 并后台回填（线程完成后 wake 重绘，下一帧收割）。一帧的预算
/// 是 16.7ms，等待上限不能超过它（审计 43·26）。
const STORAGE_SYNC_WAIT: std::time::Duration = std::time::Duration::from_millis(16);

/// 存储与清理分组（设置 › 通用页底部）。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    harvest_clear(app);
    if app.storage.usage.is_none() {
        match app.storage.inflight.as_ref() {
            None => {
                if let (Some(cache), Some(data)) =
                    (aimio_config::cache_dir(), aimio_config::data_dir())
                {
                    let (tx, rx) = std::sync::mpsc::channel();
                    app.storage.inflight = Some(rx);
                    let waker = ui.waker();
                    std::thread::spawn(move || {
                        let usage = aimio_workspace::storage_usage(&cache, &data);
                        let _ = tx.send(usage);
                        waker.wake();
                    });
                    // 发起后的首帧短暂等待：本地盘等效同步；慢盘超时骨架先行。
                    let waited = app
                        .storage
                        .inflight
                        .as_ref()
                        .and_then(|rx| rx.recv_timeout(STORAGE_SYNC_WAIT).ok());
                    if let Some(usage) = waited {
                        app.storage.usage = Some(usage);
                        app.storage.inflight = None;
                    }
                }
            }
            Some(rx) => {
                // 在途：不阻塞，只收割（下一帧重绘由线程 wake 保证）。
                match rx.try_recv() {
                    Ok(usage) => {
                        app.storage.usage = Some(usage);
                        app.storage.inflight = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        app.storage.inflight = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                }
            }
        }
    }
    let usage = app.storage.usage.unwrap_or_default();
    group_label(ui, t!("settings-group-storage"));
    card(ui, |ui| {
        clear_row(
            ui,
            t!("settings-storage-free"),
            &t!(
                "settings-storage-size",
                size = aimio_workspace::format_bytes(usage.translation_free)
            ),
            usage.translation_free,
            StorageClear::TranslationFree,
            &mut app.storage.pending,
        );
        row_divider(ui);
        clear_row(
            ui,
            t!("settings-storage-model"),
            &t!(
                "settings-storage-size",
                size = aimio_workspace::format_bytes(usage.translation_model)
            ),
            usage.translation_model,
            StorageClear::TranslationModel,
            &mut app.storage.pending,
        );
        row_divider(ui);
        clear_row(
            ui,
            t!("settings-storage-remote-images"),
            &t!(
                "settings-storage-size",
                size = aimio_workspace::format_bytes(usage.remote_images)
            ),
            usage.remote_images,
            StorageClear::RemoteImages,
            &mut app.storage.pending,
        );
        row_divider(ui);
        clear_row(
            ui,
            t!("settings-storage-tree-snapshots"),
            &t!(
                "settings-storage-size",
                size = aimio_workspace::format_bytes(usage.tree_snapshots)
            ),
            usage.tree_snapshots,
            StorageClear::TreeSnapshots,
            &mut app.storage.pending,
        );
        row_divider(ui);
        clear_row(
            ui,
            t!("settings-storage-all"),
            &t!(
                "settings-storage-total",
                size = aimio_workspace::format_bytes(usage.total())
            ),
            usage.total(),
            StorageClear::All,
            &mut app.storage.pending,
        );
    });
}

fn clear_row(
    ui: &mut Ui<'_>,
    title: &'static str,
    desc: &str,
    bytes: u64,
    action: StorageClear,
    pending: &mut Option<StorageClear>,
) {
    setting_row(ui, title, desc, |ui| {
        if ui
            .button(t!("settings-storage-clear-button"))
            .outline()
            .disabled(bytes == 0)
            .clicked()
        {
            *pending = Some(action);
        }
    });
}

/// 分类清除确认对话框（根层渲染，与其它未保存/清除确认同款）。
pub(crate) fn render_dialog(app: &mut App, ui: &mut Ui<'_>) {
    let Some(action) = app.storage.pending else {
        return;
    };
    let id = "storage-clear";
    if !ui.is_dialog_open(id) {
        ui.open_dialog(id);
    }
    let confirmed = ui
        .alert_dialog(id, t!("settings-storage-confirm-title"))
        .description(t!(
            "settings-storage-confirm-desc",
            category = action.label()
        ))
        .cancel(t!("common-unsaved-cancel"))
        .confirm(t!("commands-clear-cache-confirm"))
        .danger()
        .confirmed();
    if ui.dialog_dismissed(id) {
        app.storage.pending = None;
        return;
    }
    if confirmed {
        app.storage.pending = None;
        execute_clear(app, action, ui);
    }
}

/// 按分类执行磁盘清理（路径由调用方注入，便于测试隔离）。
fn clear_paths(
    action: StorageClear,
    cache: &std::path::Path,
    data: &std::path::Path,
) -> std::io::Result<()> {
    match action {
        StorageClear::TranslationFree => {
            aimio_workspace::clear_translation_domain(cache, aimio_translate::DOMAIN_FREE)
        }
        StorageClear::TranslationModel => {
            aimio_workspace::clear_translation_domain(cache, aimio_translate::DOMAIN_MODEL)
        }
        StorageClear::RemoteImages => aimio_workspace::clear_remote_images(cache),
        StorageClear::TreeSnapshots => aimio_workspace::clear_tree_snapshots(data),
        StorageClear::All => aimio_workspace::clear_all_caches(cache, data),
    }
}

/// 收割后台磁盘清理结果（审计 43·5）：删除在后台线程完成，这里只收结果并提示。
fn harvest_clear(app: &mut App) {
    let Some(inflight) = app.storage.clear_inflight.as_ref() else {
        return;
    };
    let result = inflight.rx.try_recv().map(|disk| (inflight.action, disk));
    match result {
        Ok((_, Ok(()))) => {
            app.storage.clear_inflight = None;
            app.storage.usage = None;
            // 在途统计通道一并作废：清完后强制按新磁盘状态重新统计（审计 35·14）。
            app.storage.inflight = None;
            app.message = Some(t!("settings-storage-cleared").to_string());
        }
        Ok((_, Err(error))) => {
            app.storage.clear_inflight = None;
            app.message =
                Some(t!("commands-clear-cache-failed", error = error.to_string()).to_string());
        }
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            app.storage.clear_inflight = None;
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
    }
}

fn execute_clear(app: &mut App, action: StorageClear, ui: &mut Ui<'_>) {
    let (Some(cache), Some(data)) = (aimio_config::cache_dir(), aimio_config::data_dir()) else {
        app.message =
            Some(t!("commands-clear-cache-failed", error = "dir unavailable").to_string());
        return;
    };
    // 内存态立即清（确认帧）：清除意图已确认，内存与磁盘的短暂不一致无害。
    if matches!(action, StorageClear::RemoteImages | StorageClear::All) {
        app.remote_images.clear();
        app.base_reading.clear_remote_images();
    }
    if action == StorageClear::All {
        reset_in_memory_translation(app);
    } else if matches!(
        action,
        StorageClear::TranslationFree | StorageClear::TranslationModel
    ) {
        let domain = if action == StorageClear::TranslationFree {
            aimio_translate::DOMAIN_FREE
        } else {
            aimio_translate::DOMAIN_MODEL
        };
        if app.translation_domain().as_str() == domain {
            reset_in_memory_translation(app);
        }
    }
    if matches!(action, StorageClear::TreeSnapshots | StorageClear::All) {
        app.dir_cache.clear();
        app.dir_cache_used.clear();
        app.sidebar_loaded.clear();
        app.scan_epoch += 1;
    }
    // 磁盘删除后台化（审计 43·5）：递归删除可达数 GB，渲染帧内同步做会冻结
    // 全窗口数秒（子窗口共享进程，可能被系统判无响应）；与占用统计同款
    // 线程 + 通道 + waker，结果收割后提示。
    let (tx, rx) = std::sync::mpsc::channel();
    app.storage.clear_inflight = Some(ClearInflight { action, rx });
    let waker = ui.waker();
    std::thread::spawn(move || {
        let result = clear_paths(action, &cache, &data);
        let _ = tx.send(result);
        waker.wake();
    });
}

/// 清除当前引擎域后，内存中的译文也回到未译（与设置页「清除译文缓存」同口径）。
fn reset_in_memory_translation(app: &mut App) {
    app.cache = aimio_translate::TranslationCache::new();
    app.apply_cache_scope();
    app.failures.clear();
    app.rebuild_translation_projection();
    crate::workspace::outline::invalidate_titles(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "aimio-settings-storage-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        base
    }

    fn seed(path: &std::path::Path) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        std::fs::write(path, b"x").expect("seed");
    }

    #[test]
    fn clear_paths_isolates_domains_and_keeps_catalog() {
        let base = temp_base("clear");
        let cache = base.join("cache");
        let data = base.join("data");
        let free = cache.join("translation/ws-a/free/doc.json");
        let model = cache.join("translation/ws-a/model/doc.json");
        let remote = cache.join("remote-images/img.bin");
        let snap = data.join("workspaces/ws-a/doc.json");
        let catalog = cache.join("models-dev.json");
        for path in [&free, &model, &remote, &snap, &catalog] {
            seed(path);
        }

        clear_paths(StorageClear::TranslationFree, &cache, &data).expect("clear free");
        assert!(!free.exists());
        assert!(model.exists() && remote.exists() && snap.exists() && catalog.exists());

        clear_paths(StorageClear::RemoteImages, &cache, &data).expect("clear remote");
        assert!(!remote.exists());
        assert!(model.exists() && snap.exists() && catalog.exists());

        clear_paths(StorageClear::TreeSnapshots, &cache, &data).expect("clear trees");
        assert!(!snap.exists());
        assert!(model.exists() && catalog.exists());

        clear_paths(StorageClear::All, &cache, &data).expect("clear all");
        assert!(!model.exists());
        assert!(catalog.exists(), "models catalog survives clear all");
        let _ = std::fs::remove_dir_all(&base);
    }
}
