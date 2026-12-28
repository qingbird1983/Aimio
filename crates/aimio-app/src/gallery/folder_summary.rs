//! 宫格可见文件夹卡摘要懒加载（Q-211）：进入目录/展开侧栏只读当前层直接项，不批量扫描
//! 子目录；仅对可见卡 + 向下预加载一行的文件夹卡按需读子目录摘要（项数/首文档名），
//! 后台回填后失效卡片缓存，缩略图任务随首文档出现而启动。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use cpui::Ui;

use crate::app::{ActiveSurface, App, MainView};

#[derive(Default)]
pub(crate) struct FolderSummaries {
    dir: Option<PathBuf>,
    tx: Option<Sender<(PathBuf, aimio_workspace::FolderSummary)>>,
    rx: Option<Receiver<(PathBuf, aimio_workspace::FolderSummary)>>,
    /// 在途摘要任务句柄：正常完成由结果移除；任务 panic/异常结束由帧首清掉允许重试。
    inflight: std::collections::HashMap<PathBuf, crate::bg_pool::JobHandle>,
}

impl FolderSummaries {
    /// 是否仍有后台摘要在途（测试等待判据）。
    pub(crate) fn is_pending(&self) -> bool {
        self.inflight.values().any(|handle| !handle.is_finished())
    }
}

fn prune_finished(inflight: &mut std::collections::HashMap<PathBuf, crate::bg_pool::JobHandle>) {
    inflight.retain(|_, handle| !handle.is_finished());
}

/// 帧首调用（转场暂停由调用方保证）：绑定当前目录、收割摘要、给可见文件夹卡补任务。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    let active = if app.active_surface() == ActiveSurface::LibraryContent
        && app.main_view == MainView::Gallery
        && app.config.gallery.view == aimio_config::GalleryView::Grid
    {
        crate::gallery::data::current_dir(app)
    } else {
        None
    };
    if app.gallery_folder_summaries.dir != active {
        // 换目录/离开宫格：旧目录在途任务结果随旧通道丢弃（线程自行结束）。
        app.gallery_folder_summaries.dir = active.clone();
        app.gallery_folder_summaries.inflight.clear();
        app.gallery_folder_summaries.tx = None;
        app.gallery_folder_summaries.rx = None;
    }
    let Some(dir) = active else {
        return;
    };
    if app.gallery_folder_summaries.rx.is_none() || app.gallery_folder_summaries.tx.is_none() {
        let (tx, rx) = mpsc::channel();
        app.gallery_folder_summaries.tx = Some(tx);
        app.gallery_folder_summaries.rx = Some(rx);
    }
    let Some(rx) = &app.gallery_folder_summaries.rx else {
        return;
    };
    let mut updated = false;
    while let Ok((folder_path, summary)) = rx.try_recv() {
        app.gallery_folder_summaries.inflight.remove(&folder_path);
        let Some(listing) = app.dir_cache.get_mut(&dir) else {
            continue;
        };
        let Some(entry) = listing
            .folders
            .iter_mut()
            .find(|folder| dir.join(&folder.name) == folder_path)
        else {
            continue;
        };
        if !entry.summary_loaded {
            entry.folder_count = summary.folder_count;
            entry.file_count = summary.file_count;
            entry.by_format = summary.by_format;
            entry.first_doc = summary.first_doc;
            entry.summary_loaded = true;
            updated = true;
        }
    }
    if updated {
        app.gallery_cards = None;
        app.gallery_rows = None;
        ui.request_repaint();
    }
    let resizing = app.gallery_thumbs.borrow().is_resizing();
    if app.transition.running.is_some() || resizing {
        return;
    }
    if app.gallery_layout.dir() != Some(dir.as_path()) {
        return;
    }
    // 线程已结束却没有结果（panic 等异常）：清掉 inflight，允许下一次重新发起。
    prune_finished(&mut app.gallery_folder_summaries.inflight);
    let candidates: Vec<PathBuf> = app.gallery_layout.folder_tasks().to_vec();
    let pending: Vec<PathBuf> = candidates
        .into_iter()
        .filter(|path| {
            !app.gallery_folder_summaries.inflight.contains_key(path)
                && app.dir_cache.get(&dir).is_some_and(|listing| {
                    listing
                        .folders
                        .iter()
                        .any(|folder| !folder.summary_loaded && dir.join(&folder.name) == *path)
                })
        })
        .collect();
    if pending.is_empty() {
        return;
    }
    let Some(tx) = app.gallery_folder_summaries.tx.clone() else {
        return;
    };
    for path in pending {
        let tx = tx.clone();
        let waker = ui.waker();
        let t_path = path.clone();
        let handle = crate::bg_pool::submit(move || {
            let summary = aimio_workspace::load_folder_summary(&t_path);
            let _ = tx.send((t_path, summary));
            waker.wake();
        });
        app.gallery_folder_summaries.inflight.insert(path, handle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 审计 36 Nice：摘要线程异常结束（无结果）时清 inflight，允许后续重试。
    #[test]
    fn finished_summary_thread_is_pruned_for_retry() {
        let (tx, rx) = mpsc::channel();
        let handle = crate::bg_pool::submit(move || {
            let _ = tx.send(());
        });
        rx.recv().unwrap();
        while !handle.is_finished() {
            std::thread::yield_now();
        }
        let mut inflight = std::collections::HashMap::new();
        inflight.insert(PathBuf::from("folder"), handle);
        prune_finished(&mut inflight);
        assert!(
            inflight.is_empty(),
            "finished thread without result must be cleared so the summary retries"
        );
    }
}
