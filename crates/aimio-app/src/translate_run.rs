//! 翻译会话执行（Q-068 并发化）：N 路工作队列领取待译段，译文按块序回填。
//!
//! 调度模型：`targets` 是本批待译单元（按文档序），N 路 worker（`config.translation_concurrency`
//! 个，默认 3）经共享游标动态领取——各段耗时相差大，静态均分会互相拖住。任何时刻最多
//! N 个网络请求在飞；完成顺序与文档序无关，回填顺序由 [`OrderedCommitter`] 强制为块序：
//! worker 把 (序号, 结果) 交给它，只对「新解锁的连续前缀」执行提交（写缓存 / 失败记录 /
//! 进度计数 / 刷新视图）。下游（译文视图、进度、缓存）因此仍然看到「文档前缀逐段完成」，
//! 与串行时代的假设一致。
//!
//! 流式视图只挂「序最小的在飞段」：[`StreamingBlock`] 的消费方（`refresh_stream_view`）
//! 假设当前流式块是唯一未完成段；并发后该角色由 `stream_units`（按序的注册表）的首个
//! 在飞段扮演，领段与提交时交接（`begin_stream_unit` / `commit_unit`）。
//!
//! 取消与失效沿用串行时代的语义：共享 `CancelToken`（停止即全停，取消段不计进度与失败，
//! 已完成的段仍按序落账——「保留已译 N 段」）；`session_generation` 不匹配的结果整体作废。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aimio_i18n::{Text, fill, tr};
use aimio_translate::{
    CancelToken, MAX_CACHE_ENTRIES_PER_SCOPE, OrderedCommitter, ProviderError, TranslationRequest,
    TranslationUnit,
};
use gpui_kit::gpui::Context;

use crate::app::App;
use crate::translate_view::StreamingBlock;

/// 一段已完成的翻译，等待按序提交：内容键 + provider 结论（取消段在提交时跳过）。
pub(crate) type UnitResult = (String, Result<String, ProviderError>);

impl App {
    /// 真正启动一批翻译（窗口批次 / 重试 / 单段共用）：N 路并发领取，按块序回填。
    pub(crate) fn spawn_translation(
        &mut self,
        targets: Vec<TranslationUnit>,
        cx: &mut Context<Self>,
    ) {
        let Some(provider) = self.provider.clone() else {
            return;
        };
        if targets.is_empty() {
            // 重试时旧失败段的 key 可能已随原文改动失效，此时没有目标可译，旧失败记录也失去意义。
            self.failures.clear();
            self.message = Some(tr(self.locale, Text::NothingToTranslate).to_owned());
            // 没有待译段落（全部命中缓存）：仍然进入译文视图，否则开关点了没反应。
            self.translation_on = true;
            self.sync_visible_pane(cx);
            cx.notify();
            return;
        }

        self.cancel = CancelToken::new();
        let cancel = self.cancel.clone();
        let session = self.session_generation;
        self.running = true;
        self.progress = Some((0, targets.len()));
        self.failures.clear();
        self.streamed.store(0, Ordering::Relaxed);
        self.commit_queue = OrderedCommitter::new();
        self.stream_units.clear();
        self.message = None;
        // 翻译一开始就把右栏切到译文：否则进度在跑、右栏还停在原文预览。
        self.translation_on = true;
        self.sync_visible_pane(cx);
        cx.notify();

        // 段内进度与流式回填：每 150ms 读一次后台追加的字符，重绘顶栏并刷新当前块。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                let running = this
                    .update(cx, |this, cx| {
                        if this.running {
                            this.refresh_stream_view(cx);
                            cx.notify();
                        }
                        this.running
                    })
                    .unwrap_or(false);
                if !running {
                    break;
                }
            }
        })
        .detach();

        // N 路工作队列：worker 经共享游标动态领段；最后退出的那路负责收尾。
        let workers = self.config.translation_concurrency() as usize;
        let units = Arc::new(targets);
        let cursor = Arc::new(AtomicUsize::new(0));
        let remaining = Arc::new(AtomicUsize::new(workers));
        let streamed = self.streamed.clone();
        for _ in 0..workers {
            let provider = provider.clone();
            let cancel = cancel.clone();
            let streamed = streamed.clone();
            let units = units.clone();
            let cursor = cursor.clone();
            let remaining = remaining.clone();
            cx.spawn(async move |this, cx| {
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
                    // 本段的部分译文：后台只追加；是否上屏由「序最小在飞段」决定。
                    let partial = Arc::new(Mutex::new(String::new()));
                    if this
                        .update(cx, |this, _| {
                            this.begin_stream_unit(index, key.clone(), partial.clone())
                        })
                        .is_err()
                    {
                        break;
                    }
                    // 内层 spawn 是 async move：每轮把三个共享句柄重新 clone 进去。
                    let provider = provider.clone();
                    let cancel = cancel.clone();
                    let streamed = streamed.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            provider.translate(
                                &TranslationRequest::to_chinese(source),
                                &cancel,
                                &mut |chunk| {
                                    // 顶栏计数取全批合计：增量只进本段缓冲区，
                                    // 由 UI 线程按 150ms 节流合入当前的流式块。
                                    streamed.fetch_add(chunk.chars().count(), Ordering::Relaxed);
                                    if let Ok(mut buffer) = partial.lock() {
                                        buffer.push_str(chunk);
                                    }
                                },
                            )
                        })
                        .await;
                    if this
                        .update(cx, |this, cx| {
                            this.on_unit_done(session, index, key, result, cx)
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                if remaining.fetch_sub(1, Ordering::Relaxed) == 1 {
                    this.update(cx, |this, cx| {
                        this.finish_translation(session, cx);
                        // 本批译完后，若用户未点停止且窗口内还有未译段就继续；否则暂停等滚动。
                        if !this.cancel.is_cancelled() {
                            this.pump_window_translation(cx);
                        }
                    })
                    .ok();
                }
            })
            .detach();
        }
    }

    /// 注册一个在飞段（worker 领段后在 UI 线程调用）。
    ///
    /// `translation.streaming`（流式视图消费的「当前块」）恒指向序最小的在飞段：
    /// 没有更小序号在飞时本段接管；否则只注册，等前序段提交后在 `commit_unit` 交接。
    fn begin_stream_unit(&mut self, index: usize, key: String, partial: Arc<Mutex<String>>) {
        let block = StreamingBlock { key, text: partial };
        let takes_over = self
            .stream_units
            .keys()
            .next()
            .is_none_or(|smallest| index < *smallest);
        self.stream_units.insert(index, block.clone());
        if takes_over {
            self.translation.streaming = Some(block);
            self.translation.drawn = 0;
        }
    }

    /// 一段完成：交按序提交缓冲，只对「新解锁的连续前缀」落账（保持块序回填）。
    fn on_unit_done(
        &mut self,
        session: u64,
        index: usize,
        key: String,
        result: Result<String, ProviderError>,
        cx: &mut Context<Self>,
    ) {
        // 任务属于上一篇文档（期间切换过）：结论作废，不能写进新文档的缓存。
        if session != self.session_generation {
            return;
        }
        for (_, (key, result)) in self.commit_queue.push(index, (key, result)) {
            self.commit_unit(key, result, cx);
        }
    }

    /// 提交一段（已被解锁为文档前缀）：流式交接 + 缓存 / 失败 / 进度 + 刷新视图。
    ///
    /// 能解锁的段序号恒为在飞段的最小序（更小的都已提交），所以流式交接直接弹首。
    fn commit_unit(
        &mut self,
        key: String,
        result: Result<String, ProviderError>,
        cx: &mut Context<Self>,
    ) {
        self.stream_units.pop_first();
        self.translation.streaming = self.stream_units.values().next().cloned();
        self.translation.drawn = 0;
        // 被取消的段不算完成：进度与"保留已译 N 段"都要对得上缓存里的条数。
        match result {
            Ok(translation) => {
                self.cache.insert(key, translation);
                if let Some((done, _)) = &mut self.progress {
                    *done += 1;
                }
            }
            Err(ProviderError::Cancelled) => {}
            Err(error) => {
                let reason = error.message(self.locale);
                self.failures.push((key, reason));
                if let Some((done, _)) = &mut self.progress {
                    *done += 1;
                }
            }
        }
        self.outline_list.invalidate();
        self.refresh_view(cx);
    }

    fn finish_translation(&mut self, session: u64, cx: &mut Context<Self>) {
        if session != self.session_generation {
            return;
        }
        self.running = false;
        self.streamed.store(0, Ordering::Relaxed);
        self.translation.streaming = None;
        self.translation.drawn = 0;
        self.stream_units.clear();
        self.commit_queue = OrderedCommitter::new();
        let (done, total) = self.progress.take().unwrap_or((0, 0));
        let cache_error = self.save_cache();
        let locale = self.locale;
        self.message = Some(if self.cancel.is_cancelled() {
            fill(
                tr(locale, Text::CancelledKept),
                &[("count", &done.to_string())],
            )
        } else if self.failures.is_empty() {
            fill(
                tr(locale, Text::TranslateDone),
                &[("done", &done.to_string()), ("total", &total.to_string())],
            )
        } else {
            fill(
                tr(locale, Text::TranslateFinished),
                &[
                    (
                        "done",
                        &done.saturating_sub(self.failures.len()).to_string(),
                    ),
                    ("failed", &self.failures.len().to_string()),
                ],
            )
        });
        if let Some(error) = cache_error {
            self.message = Some(fill(
                tr(locale, Text::CacheWriteFailed),
                &[("error", &error)],
            ));
        }
        cx.notify();
    }

    /// 把缓存写到 `cache_file`；返回失败原因（没有缓存文件或写入成功时为 `None`）。
    pub(crate) fn save_cache(&mut self) -> Option<String> {
        let path = self.cache_file.clone()?;
        // 保存前按 scope 裁剪历史残留；当前文档正在用的键全保留（超上限也不删）。
        let keep: Vec<String> = self
            .units
            .iter()
            .map(|unit| unit.key().to_owned())
            .collect();
        self.cache.prune(&keep, MAX_CACHE_ENTRIES_PER_SCOPE);
        self.cache.save(&path).err().map(|error| error.to_string())
    }
}
