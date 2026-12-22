//! 无头翻译会话：N 个 worker 动态领取翻译单元、流式回传事件、取消与 panic 兜底；
//! 事件经 `std::sync::mpsc` 回传，结束时调用注入的 waker（App 适配 `ui.waker()`）。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::provider::{CancelToken, ProviderError, TranslationProvider, TranslationRequest};
use crate::unit::TranslationUnit;

/// 一次翻译的结果,等待按序提交:内容键 + provider 结果(取消后提交时丢弃)。
pub type UnitResult = (String, Result<String, ProviderError>);

/// worker 线程 → UI 线程的翻译事件。
pub enum TranslateEvent {
    /// worker 领到一段:注册在飞段(流式块开始累积)。
    BeginUnit {
        index: usize,
        key: String,
        partial: Arc<Mutex<String>>,
    },
    /// 一段完成:结果按序提交。
    UnitDone {
        index: usize,
        key: String,
        result: Result<String, ProviderError>,
    },
    /// 全部 worker 退出:收尾流程不依赖此事件。
    Finished,
}

/// 流式刷新节拍(150ms;原版 STREAM_REFRESH 口径)。
pub const STREAM_REFRESH: Duration = Duration::from_millis(150);

/// 缓存落盘节流间隔(秒):续译期间约每 2s 写一次,避免每段都写。
pub const CACHE_SAVE_INTERVAL: f64 = 2.0;

/// 是否允许此时落盘译文缓存:停止 / 没有后续批次时立即写,否则按间隔节流。
pub fn should_flush_cache(
    cancelled: bool,
    has_more: bool,
    last_saved: Option<f64>,
    now: f64,
) -> bool {
    cancelled || !has_more || last_saved.is_none_or(|last| now - last >= CACHE_SAVE_INTERVAL)
}

/// 启动一轮翻译会话（阻塞调用方线程，worker 在后台线程内运行）。
///
/// `streamed` 累计已收到的流式字符数；`waker` 在会话结束时唤醒 UI 线程。
#[allow(clippy::too_many_arguments)]
pub fn spawn_session(
    provider: Arc<dyn TranslationProvider>,
    targets: Vec<TranslationUnit>,
    workers: usize,
    cancel: CancelToken,
    streamed: Arc<AtomicUsize>,
    tx: Sender<TranslateEvent>,
    waker: impl FnOnce() + Send + 'static,
) {
    let workers = workers.max(1);
    let units = Arc::new(targets);
    let cursor = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        std::thread::scope(|scope| {
            for _ in 0..workers {
                let provider = provider.clone();
                let cancel = cancel.clone();
                let streamed = streamed.clone();
                let units = units.clone();
                let cursor = cursor.clone();
                let tx = tx.clone();
                scope.spawn(move || {
                    loop {
                        if cancel.is_cancelled() {
                            break;
                        }
                        let index = cursor.fetch_add(1, Ordering::Relaxed);
                        if index >= units.len() {
                            break;
                        }
                        let unit = &units[index];
                        let key = unit.key().to_owned();
                        let source = unit.source().to_owned();
                        // 本段的增量缓冲:后台只追加;UI 线程 150ms 节拍拉取拼流式块。
                        let partial = Arc::new(Mutex::new(String::new()));
                        let _ = tx.send(TranslateEvent::BeginUnit {
                            index,
                            key: key.clone(),
                            partial: partial.clone(),
                        });
                        // provider 若 panic:本轮视为失败,保证每段都有 UnitDone,否则
                        // 提交队列会永远等这个编号(审计 16·6)。
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            provider.translate(
                                &TranslationRequest::to_chinese(source),
                                &cancel,
                                &mut |chunk| {
                                    // 流式计数取全部增量:进度只增不减。
                                    streamed.fetch_add(chunk.chars().count(), Ordering::Relaxed);
                                    if let Ok(mut buffer) = partial.lock() {
                                        buffer.push_str(chunk);
                                    }
                                },
                            )
                        }))
                        .unwrap_or_else(|_| {
                            Err(ProviderError::Http("translation worker panicked".into()))
                        });
                        let _ = tx.send(TranslateEvent::UnitDone { index, key, result });
                    }
                });
            }
        });
        let _ = tx.send(TranslateEvent::Finished);
        waker();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_flushes_on_stop_and_on_the_last_batch() {
        assert!(should_flush_cache(true, true, Some(1.0), 1.1));
        assert!(should_flush_cache(false, false, Some(1.0), 1.1));
        assert!(should_flush_cache(false, true, None, 1.0));
    }

    #[test]
    fn cache_is_throttled_while_more_batches_follow() {
        assert!(!should_flush_cache(false, true, Some(1.0), 1.5));
        assert!(should_flush_cache(false, true, Some(1.0), 3.0));
    }
}
