//! 翻译会话执行(Q-068 并发化):N 路工作队列领取待译段,译文按块序回填。
//!
//! 调度模型沿用原版:`targets` 是本批待译单元(按文档序),N 路 worker
//! (`config.translation_concurrency` 个,默认 3)经共享游标动态领取;完成顺序与
//! 文档序无关,回填顺序由 [`OrderedCommitter`] 强制为块序:worker 把 (序号, 结果)
//! 交给它,只对「新解锁的连续前缀」执行提交(写缓存 / 失败记录 / 进度计数)。
//!
//! 与原版的编排差异:gpui 的 `cx.spawn` 回调改为 **mpsc 事件通道**——worker 线程
//! 把 [`TranslateEvent`] 发给 UI 线程,每帧 [`App::poll_translation`] 收割
//! (`begin_stream_unit` / `on_unit_done` 在 UI 线程执行,语义不变);
//! 最后一个 worker 退出时发 [`TranslateEvent::Finished`],收尾落盘并续窗。
//! 流式进度:后台只追加本段缓冲,UI 线程 `request_repaint_after(150ms)` 节拍刷新。
//!
//! 取消与失效沿用原版语义:共享 `CancelToken`(停止即全停,取消段不计进度与失败);
//! `session_generation` 不匹配的结果整体作废。

use aimio_i18n::t;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aimio_translate::{
    CancelToken, MAX_CACHE_ENTRIES_PER_SCOPE, OrderedCommitter, ProviderError, TranslationRequest,
    TranslationUnit,
};

use crate::app::App;
use crate::translate::translate_view::StreamingBlock;

/// 一段已完成的翻译,等待按序提交:内容键 + provider 结论(取消段在提交时跳过)。
pub(crate) type UnitResult = (String, Result<String, ProviderError>);

/// worker 线程 → UI 线程的翻译事件。
pub(crate) enum TranslateEvent {
    /// worker 领到一段:注册在飞段(流式缓冲开始累积)。
    BeginUnit {
        index: usize,
        key: String,
        partial: Arc<Mutex<String>>,
    },
    /// 一段完成:交按序提交缓冲。
    UnitDone {
        index: usize,
        key: String,
        result: Result<String, ProviderError>,
    },
    /// 全部 worker 退出:收尾落盘并续窗。
    Finished,
}

/// 流式刷新节拍(150ms;原版 STREAM_REFRESH 口径)。
const STREAM_REFRESH: Duration = Duration::from_millis(150);

/// 译文缓存落盘节流(秒):窗口化翻译每批约 8 段,整份缓存不能跟着每批重写。
const CACHE_SAVE_INTERVAL: f64 = 2.0;

/// 本批结束后是否立即落盘:停止 / 没有后续窗口时立即写,否则按间隔节流。
fn should_flush_cache(cancelled: bool, has_more: bool, last_saved: Option<f64>, now: f64) -> bool {
    cancelled || !has_more || last_saved.is_none_or(|last| now - last >= CACHE_SAVE_INTERVAL)
}

impl App {
    /// 真正启动一批翻译(窗口批次 / 重试 / 单段共用):N 路并发领取,按块序回填。
    pub(crate) fn spawn_translation(
        &mut self,
        targets: Vec<TranslationUnit>,
        ui: &mut cpui::Ui<'_>,
    ) {
        let Some(provider) = self.provider.clone() else {
            return;
        };
        if targets.is_empty() {
            // 重试时旧失败段的 key 可能已随原文改动失效,此时没有目标可译,旧失败记录也失去意义。
            self.failures.clear();
            self.message = Some(t!("commands-nothing-to-translate").to_string());
            // 没有待译段落(全部命中缓存):仍然进入译文视图,否则开关点了没反应。
            self.translation_on = true;
            self.rebuild_translation_rows();
            return;
        }

        self.cancel = CancelToken::new();
        let cancel = self.cancel.clone();
        self.running = true;
        self.progress = Some((0, targets.len()));
        self.failures.clear();
        self.streamed.store(0, Ordering::Relaxed);
        self.commit_queue = OrderedCommitter::new();
        self.stream_units.clear();
        self.stream_drawn = 0;
        self.message = None;
        // 翻译一开始就切到译文视图:否则进度在跑、右栏还停在原文预览。
        self.translation_on = true;
        // 先按当前缓存建行(未译回落原文 + 「翻译此段」),第一批提交前也不是白板。
        self.rebuild_translation_rows();

        // UI 侧事件通道;每帧收割。
        let (tx, rx) = std::sync::mpsc::channel();
        self.translate_rx = Some(rx);

        // 主控线程:N 个 worker 并行,全部退出后发 Finished。
        let workers = self.config.translation_concurrency() as usize;
        let units = Arc::new(targets);
        let cursor = Arc::new(AtomicUsize::new(0));
        let streamed = self.streamed.clone();
        let waker = ui.waker();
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
                            // 本段的部分译文:后台只追加;UI 线程 150ms 节流合入流式块。
                            let partial = Arc::new(Mutex::new(String::new()));
                            let _ = tx.send(TranslateEvent::BeginUnit {
                                index,
                                key: key.clone(),
                                partial: partial.clone(),
                            });
                            // provider 内 panic（第三方故障）不能让 UnitDone 缺号：按序
                            // 提交器会永远卡在该序号，其后已成功译文全部滞留、收尾丢弃
                            // （审计 16·6）。兜底转 Err 走失败路径，本 worker 继续领段。
                            let result =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    provider.translate(
                                        &TranslationRequest::to_chinese(source),
                                        &cancel,
                                        &mut |chunk| {
                                            // 顶栏计数取全批合计:增量只进本段缓冲区。
                                            streamed.fetch_add(
                                                chunk.chars().count(),
                                                Ordering::Relaxed,
                                            );
                                            if let Ok(mut buffer) = partial.lock() {
                                                buffer.push_str(chunk);
                                            }
                                        },
                                    )
                                }))
                                .unwrap_or_else(|_| {
                                    Err(aimio_translate::ProviderError::Http(
                                        "translation worker panicked".into(),
                                    ))
                                });
                            let _ = tx.send(TranslateEvent::UnitDone { index, key, result });
                        }
                    });
                }
            });
            let _ = tx.send(TranslateEvent::Finished);
            waker.wake();
        });
    }

    /// 每帧收割翻译事件;批次进行中同时挂 150ms 节拍(流式视图刷新)。
    ///
    /// 切换文档时事件通道被清空(`translate_rx = None`),旧批次的结论随通道一起
    /// 失效——等价于原版的 `session_generation` 校验,这里以通道生命周期承担。
    pub(crate) fn poll_translation(&mut self, ui: &mut cpui::Ui<'_>) {
        // 先把事件全部取走(rx 借用结束),再逐条处理(处理需要 &mut self)。
        let (events, disconnected) = self.drain_translation_events();
        let mut finished = false;
        for event in events {
            match event {
                TranslateEvent::BeginUnit {
                    index,
                    key,
                    partial,
                } => {
                    self.begin_stream_unit(index, key, partial);
                }
                TranslateEvent::UnitDone { index, key, result } => {
                    self.on_unit_done(index, key, result);
                }
                TranslateEvent::Finished => finished = true,
            }
        }
        if self.running {
            // 150ms 节拍:流式译文的增量上屏,顺带请求下一帧。
            self.refresh_stream_rows();
            ui.request_repaint_after(STREAM_REFRESH);
        }
        if finished || disconnected {
            self.finish_translation(ui.elapsed().as_secs_f64());
            // 本批译完后,若用户未点停止且窗口内还有未译段就继续;否则暂停等滚动。
            // 主控线程已断(worker panic 兜底)时不续窗:批次没真正跑完,让用户手动重启。
            if finished && !self.cancel.is_cancelled() {
                self.pump_window_translation(ui);
            }
        }
    }

    /// 把事件全部取走(rx 借用结束,返回后再逐条处理)。
    ///
    /// 返回 (事件, 主控通道是否已断开)。`Disconnected` = 全部 sender 已消失:
    /// 主控线程 panic 时 [`TranslateEvent::Finished`] 永不到达,按批次结束收尾
    /// (与 `poll_parse` / `poll_scan` / `poll_selection` 的自愈同款)。
    fn drain_translation_events(&mut self) -> (Vec<TranslateEvent>, bool) {
        let Some(rx) = self.translate_rx.as_ref() else {
            return (Vec::new(), false);
        };
        let mut events = Vec::new();
        let mut disconnected = false;
        loop {
            match rx.try_recv() {
                Ok(event) => events.push(event),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        (events, disconnected)
    }

    /// 注册一个在飞段(收割 BeginUnit 时调用)。
    ///
    /// 流式「当前块」恒指向序最小的在飞段:没有更小序号在飞时本段接管;
    /// 否则只注册,等前序段提交后在 `commit_unit` 交接。
    fn begin_stream_unit(&mut self, index: usize, key: String, partial: Arc<Mutex<String>>) {
        // 本段接管「当前流式块」(序号最小)时从头计量,避免沿用上一段的已上屏长度。
        let takes_over = self
            .stream_units
            .keys()
            .next()
            .is_none_or(|smallest| index < *smallest);
        let block = StreamingBlock { key, text: partial };
        self.stream_units.insert(index, block);
        if takes_over {
            self.stream_drawn = 0;
        }
    }

    /// 一段完成:交按序提交缓冲,只对「新解锁的连续前缀」落账(保持块序回填)。
    fn on_unit_done(&mut self, index: usize, key: String, result: Result<String, ProviderError>) {
        let unlocked: Vec<_> = self.commit_queue.push(index, (key, result));
        for (_, (key, result)) in unlocked {
            self.commit_unit(key.clone(), result);
            // 局部更新:提交已进缓存(取消段没进),只重渲染命中该 key 的顶层块——
            // 全量 rebuild 是 O(段数 × 全文档),免费源回段快时会卡 UI 帧(Q-080);
            // 批次收尾的 finish_translation 仍做一次全量 rebuild 兜底一致性。
            let updates = aimio_translate::render_blocks_for_key(
                &self.source,
                &self.units,
                &self.block_ranges,
                &self.cache,
                self.view_mode(),
                &key,
                None,
            );
            self.apply_row_updates(updates);
        }
    }

    /// 提交一段(已被解锁为文档前缀):流式交接 + 缓存 / 失败 / 进度。
    ///
    /// 能解锁的段序号恒为在飞段的最小序(更小的都已提交),所以交接直接弹首。
    fn commit_unit(&mut self, key: String, result: Result<String, ProviderError>) {
        self.stream_units.pop_first();
        // 流式主角交接给下一段:从头计量(与原版 `translation.drawn = 0` 同)。
        self.stream_drawn = 0;
        // 被取消的段不算完成:进度与"保留已译 N 段"都要对得上缓存里的条数。
        match result {
            Ok(translation) => {
                self.cache.insert(key, translation);
                // 新译文可能命中某个标题单元:目录标题缓存作废,面板渲染时重建。
                crate::workspace::outline::invalidate_titles(self);
                if let Some((done, _)) = &mut self.progress {
                    *done += 1;
                }
            }
            Err(ProviderError::Cancelled) => {}
            Err(error) => {
                let reason = crate::i18n::provider_error(&error);
                self.failures.push((key, reason));
                if let Some((done, _)) = &mut self.progress {
                    *done += 1;
                }
            }
        }
    }

    pub(crate) fn finish_translation(&mut self, now: f64) {
        self.running = false;
        self.streamed.store(0, Ordering::Relaxed);
        self.stream_units.clear();
        self.commit_queue = OrderedCommitter::new();
        self.translate_rx = None;
        self.stream_drawn = 0;
        let (done, total) = self.progress.take().unwrap_or((0, 0));
        let cancelled = self.cancel.is_cancelled();
        // 有失败段时 pump 不会自动续译，按「本批结束」立即落盘。
        let has_more = !cancelled && self.failures.is_empty() && !self.window_targets().is_empty();
        let cache_error = if should_flush_cache(cancelled, has_more, self.last_cache_save, now) {
            self.last_cache_save = Some(now);
            self.save_cache()
        } else {
            None
        };
        self.rebuild_translation_rows();
        // 批次收尾兜底:标题缓存与译文行一起刷新(正常路径 commit_unit 已逐段置脏)。
        crate::workspace::outline::invalidate_titles(self);
        self.message = Some(if cancelled {
            t!("commands-cancelled-kept", count = done).to_string()
        } else if self.failures.is_empty() {
            t!("commands-translate-done", done = done, total = total).to_string()
        } else {
            t!(
                "commands-translate-finished",
                done = done.saturating_sub(self.failures.len()),
                failed = self.failures.len()
            )
            .to_string()
        });
        if let Some(error) = cache_error {
            self.message =
                Some(t!("cmd-cache-write-failed", error = error.to_string()).to_string());
        }
    }

    /// 把缓存写到 `cache_file`;返回失败原因(没有缓存文件或写入成功时为 `None`)。
    pub(crate) fn save_cache(&mut self) -> Option<String> {
        let path = self.cache_file.clone()?;
        // 保存前按 scope 裁剪历史残留;当前文档正在用的键全保留(超上限也不删)。
        let keep: Vec<String> = self
            .units
            .iter()
            .map(|unit| unit.key().to_owned())
            .collect();
        self.cache.prune(&keep, MAX_CACHE_ENTRIES_PER_SCOPE);
        self.cache.save(&path).err().map(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{TranslateEvent, should_flush_cache};

    #[test]
    fn cache_flushes_on_stop_and_on_the_last_batch() {
        assert!(should_flush_cache(true, true, Some(9.9), 10.0));
        assert!(should_flush_cache(false, false, Some(9.9), 10.0));
    }

    #[test]
    fn cache_is_throttled_while_more_batches_follow() {
        assert!(!should_flush_cache(false, true, Some(10.0), 11.9));
        assert!(should_flush_cache(false, true, Some(10.0), 12.0));
        assert!(should_flush_cache(false, true, None, 10.0));
    }

    #[test]
    fn a_dropped_controller_channel_reports_disconnected_and_cleans_up() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.running = true;
        app.progress = Some((0, 3));
        let (tx, rx) = std::sync::mpsc::channel::<TranslateEvent>();
        app.translate_rx = Some(rx);
        // 主控线程 panic:sender 全部消失,Finished 永不到达。
        drop(tx);
        let (events, disconnected) = app.drain_translation_events();
        assert!(events.is_empty());
        assert!(
            disconnected,
            "a dropped sender must be reported as disconnected"
        );
        // poll_translation 的断开分支照 `Finished` 同款调用收尾:
        // running 清零(编辑器解冻)、事件通道释放、进度落定。
        app.finish_translation(0.0);
        assert!(!app.running);
        assert!(app.translate_rx.is_none());
        assert!(app.progress.is_none());
    }

    #[test]
    fn a_live_channel_with_no_events_is_not_disconnected() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        let (tx, rx) = std::sync::mpsc::channel::<TranslateEvent>();
        app.translate_rx = Some(rx);
        let (events, disconnected) = app.drain_translation_events();
        assert!(events.is_empty());
        assert!(!disconnected, "a live sender is not a disconnection");
        // sender 全部消失且队列已空:即断开(mpsc 的 Disconnected 语义)。
        drop(tx);
        let (_, disconnected) = app.drain_translation_events();
        assert!(disconnected);
    }

    /// 审计 16·6：provider 在段内 panic 时 UnitDone 不得缺号——按序提交器会永远
    /// 卡在该序号，其后已成功译文滞留 slots、收尾整体丢弃。兜底语义：panic 段转
    /// Err 进 failures，其余段照常提交，批次正常收尾。
    #[test]
    fn a_panicking_provider_still_reports_unit_done_for_every_unit() {
        struct PanicProvider;
        impl aimio_translate::TranslationProvider for PanicProvider {
            fn name(&self) -> &str {
                "panic"
            }
            fn translate(
                &self,
                _request: &aimio_translate::TranslationRequest,
                _cancel: &aimio_translate::CancelToken,
                _on_chunk: &mut dyn FnMut(&str),
            ) -> Result<String, aimio_translate::ProviderError> {
                panic!("provider bug");
            }
        }
        struct Probe {
            app: crate::app::App,
            started: bool,
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
                if !self.started {
                    self.started = true;
                    let doc = aimio_md::Document::parse("One.\n\nTwo.\n").expect("parse");
                    let units = crate::translate::split_units(&doc);
                    assert_eq!(units.len(), 2);
                    self.app.provider = Some(std::sync::Arc::new(PanicProvider));
                    self.app.spawn_translation(units, ui);
                }
                cpui::App::ui(&mut self.app, ui);
            }
        }
        let mut harness = cpui_test::Harness::with(
            cpui_test::Setup::new().size(400, 300),
            Probe {
                app: crate::app::App::new(
                    None,
                    true,
                    aimio_config::Config::default(),
                    None,
                    None,
                    None,
                ),
                started: false,
            },
        );
        // 等 worker panic → UnitDone(Err) ×2 → Finished → finish_translation 收尾。
        for _ in 0..200 {
            harness.frame();
            if !harness.app.app.running {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(
            !harness.app.app.running,
            "the batch must finish even though every provider call panicked"
        );
        assert_eq!(
            harness.app.app.failures.len(),
            2,
            "each panicking unit must land in failures instead of leaving a gap \
             (without the guard, UnitDone never arrives and failures stays empty)"
        );
    }
}
