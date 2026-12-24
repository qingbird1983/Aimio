//! 本地/data 图片后台解码（Q-211）：排版帧只画占位并登记需求，读盘/解码在后台线程完成，
//! 结果回传后注入排版缓存并重绘（首屏图片不阻塞打开与输入帧）。

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use aimio_markdown::media::image::{LocalDecodeOutcome, decode_local_outcome};
use cpui::Ui;

use crate::app::App;

use super::adapters::CpuiCodec;

/// 同时进行的本地图片后台解码线程上限（其余等下一帧补发）。
const MAX_JOBS: usize = 4;

/// 正在后台解码的本地/data 图片任务（键 = (url, max_px)）。
#[derive(Default)]
pub(crate) struct LocalImages {
    jobs: HashMap<(String, u32), Receiver<LocalDecodeOutcome>>,
}

impl LocalImages {
    /// 切文档/清文档：在途结果作废（通道丢弃，线程结束时自行退出）。
    pub(crate) fn clear(&mut self) {
        self.jobs.clear();
    }

    pub(crate) fn has_jobs(&self) -> bool {
        !self.jobs.is_empty()
    }
}

/// 每帧帧首由 App 调用：收割后台解码结果注入缓存，并为本帧排版需求补发任务。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    let keys: Vec<(String, u32)> = app.local_images.jobs.keys().cloned().collect();
    for key in keys {
        let result = match app.local_images.jobs.get(&key).map(|rx| rx.try_recv()) {
            Some(Ok(outcome)) => Some(outcome),
            Some(Err(TryRecvError::Empty)) => None,
            Some(Err(TryRecvError::Disconnected)) => {
                app.local_images.jobs.remove(&key);
                continue;
            }
            None => continue,
        };
        let Some(outcome) = result else {
            continue;
        };
        app.local_images.jobs.remove(&key);
        let wants_reading = app.base_reading.local_wants(&key.0, key.1);
        let wants_rich = app.rich_editor.cache.wants_local(&key.0, key.1);
        if wants_reading {
            if app.base_reading.apply_local_outcome(&key.0, key.1, outcome) {
                ui.request_repaint();
            }
        } else if wants_rich
            && app
                .rich_editor
                .cache
                .apply_local_outcome(&key.0, key.1, outcome)
        {
            ui.request_repaint();
        }
    }

    if app.local_images.jobs.len() >= MAX_JOBS {
        return;
    }
    let mut wants = app.base_reading.local_wanted();
    wants.extend(app.rich_editor.cache.local_wanted());
    for want in wants {
        if app.local_images.jobs.len() >= MAX_JOBS {
            break;
        }
        let key = (want.url.clone(), want.max_px);
        if app.local_images.jobs.contains_key(&key) {
            continue;
        }
        let waker = ui.waker();
        let url = want.url;
        let max_px = want.max_px;
        let base = want.base_path;
        let (tx, rx) = mpsc::channel();
        app.local_images.jobs.insert(key, rx);
        std::thread::spawn(move || {
            let outcome = decode_local_outcome(&url, max_px, base.as_deref(), &CpuiCodec);
            let _ = tx.send(outcome);
            waker.wake();
        });
    }
}
