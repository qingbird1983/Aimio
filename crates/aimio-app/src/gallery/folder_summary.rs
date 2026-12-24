//! 宫格可见文件夹卡摘要懒加载（Q-211）：进入目录/展开侧栏只读当前层直接项，不批量扫描
//! 子目录；仅对可见卡 + 向下预加载一行的文件夹卡按需读子目录摘要（项数/首文档名），
//! 后台回填后失效卡片缓存，缩略图任务随首文档出现而启动。

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use cpui::Ui;

use crate::app::{ActiveSurface, App, MainView};

#[derive(Default)]
pub(crate) struct FolderSummaries {
    dir: Option<PathBuf>,
    tx: Option<Sender<(PathBuf, aimio_workspace::FolderSummary)>>,
    rx: Option<Receiver<(PathBuf, aimio_workspace::FolderSummary)>>,
    inflight: HashSet<PathBuf>,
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
    let candidates: Vec<PathBuf> = app.gallery_layout.folder_tasks().to_vec();
    let pending: Vec<PathBuf> = candidates
        .into_iter()
        .filter(|path| {
            !app.gallery_folder_summaries.inflight.contains(path)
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
        app.gallery_folder_summaries.inflight.insert(path.clone());
        let tx = tx.clone();
        let waker = ui.waker();
        std::thread::spawn(move || {
            let summary = aimio_workspace::load_folder_summary(&path);
            let _ = tx.send((path, summary));
            waker.wake();
        });
    }
}
