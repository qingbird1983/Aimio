//! 本地/data 图片后台解码（Q-211）：排版帧只画占位并登记需求，读盘/解码在后台线程完成，
//! 结果回传后注入排版缓存并重绘（首屏图片不阻塞打开与输入帧）。
//!
//! 只对当前视口排版登记的需求起任务（离屏块不登记），同一时刻所有可见需求并发解码，
//! 不设小并发上限把当前页图片串行排队；已结算/在途的请求不重复发起。

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use aimio_markdown::media::image::{LocalDecodeOutcome, decode_local_outcome};
use cpui::Ui;

use crate::app::App;

use super::adapters::CpuiCodec;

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
        // 两个宿主（阅读 / 富编辑）同时登记同一 (url, max_px) 时按各自需求分别注入
        // （审计 35·20）：此前 if/else 只注入其中一个，另一个宿主下帧重新起任务、
        // 同一请求多解码一轮（可自愈收敛，纯浪费）。
        let wants_reading = app.base_reading.local_wants(&key.0, key.1);
        let wants_rich = app.rich_editor.cache.wants_local(&key.0, key.1);
        if wants_reading
            && app
                .base_reading
                .apply_local_outcome(&key.0, key.1, outcome.clone())
        {
            ui.request_repaint();
        }
        if wants_rich
            && app
                .rich_editor
                .cache
                .apply_local_outcome(&key.0, key.1, outcome)
        {
            ui.request_repaint();
        }
    }

    let mut wants = app.base_reading.local_wanted();
    wants.extend(app.rich_editor.cache.local_wanted());
    for want in wants {
        let key = (want.url.clone(), want.max_px);
        if app.local_images.jobs.contains_key(&key)
            || app.base_reading.local_settled(&want.url, want.max_px)
            || app.rich_editor.cache.local_settled(&want.url, want.max_px)
        {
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
