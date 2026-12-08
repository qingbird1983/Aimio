//! 翻译控制：单元重建、对照视图刷新、后台翻译任务与导出。

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use aimio_i18n::{Text, fill, tr};
use aimio_md::Document;
use aimio_translate::{
    CancelToken, MAX_CACHE_ENTRIES_PER_SCOPE, ProviderError, TranslationCache, TranslationRequest,
    TranslationUnit, export_path, export_translation, plan, split_units,
};
use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::DialogFooter,
};
use gpui_kit::gpui::{Context, ParentElement as _, Window};

use crate::app::App;
use crate::translate_view::StreamingBlock;

/// 翻译目标：`Some(keys)` 只取这些单元（「翻译此段」/「重试失败段」），
/// `None` 取全部缓存未命中的待译单元。原文改动后失效的 key 自然被过滤掉。
fn translation_targets(
    units: &[TranslationUnit],
    cache: &TranslationCache,
    only_keys: Option<&[String]>,
) -> Vec<TranslationUnit> {
    match only_keys {
        Some(keys) => units
            .iter()
            .filter(|unit| unit.is_translatable() && keys.iter().any(|key| key == unit.key()))
            .cloned()
            .collect(),
        None => {
            let round = plan(units, cache);
            round
                .missing
                .iter()
                .map(|index| units[*index].clone())
                .collect()
        }
    }
}

/// 解析原文并切成翻译单元、收集大纲与顶层块范围；解析失败时都为空。
pub(crate) fn parse_units(
    source: &str,
) -> (
    Vec<TranslationUnit>,
    Vec<aimio_md::Heading>,
    Vec<Range<usize>>,
) {
    match Document::parse(source) {
        Ok(doc) => (
            split_units(&doc),
            aimio_md::outline(&doc),
            doc.blocks().iter().map(|block| block.range()).collect(),
        ),
        Err(_) => (Vec::new(), Vec::new(), Vec::new()),
    }
}

impl App {
    /// 编辑器内容稳定后调用：更新原文、在后台重算翻译单元、同步可见的那一侧视图。
    pub(crate) fn apply_source(&mut self, source: String, cx: &mut Context<Self>) {
        // 编辑器的 observe 也会因选区、焦点变化触发；内容没变就什么都不做，
        // 否则会顺手清掉刚设置的翻译提示。
        if source == self.source {
            return;
        }
        self.source = source;
        // 原文变了，上一轮的翻译结论（"已全部命中缓存"等）不再成立。
        self.message = None;
        self.reparse_units(cx);
        self.sync_visible_pane(cx);
        cx.notify();
    }

    /// 在后台重算翻译单元；序号对不上的结果直接丢弃（解析期间原文又变了）。
    ///
    /// 整篇解析在 10 万字文档上约 138ms，必须离开 UI 线程（Q-010）。
    pub(crate) fn reparse_units(&mut self, cx: &mut Context<Self>) {
        self.units_generation += 1;
        self.units_ready = false;
        let generation = self.units_generation;
        let text = self.source.clone();
        cx.spawn(async move |this, cx| {
            let (units, outline, blocks) = cx
                .background_executor()
                .spawn(async move { parse_units(&text) })
                .await;
            this.update(cx, |this, cx| {
                // 解析期间原文又变了：这份结果已经过期，丢弃（更新的任务会接手）。
                if this.units_generation != generation {
                    return;
                }
                this.units = units;
                this.outline = outline;
                this.block_ranges = blocks;
                this.units_ready = true;
                this.sync_visible_pane(cx);
            })
            .ok();
        })
        .detach();
    }

    /// 按译文开关同步右栏：开启时画译文，关闭时画原文预览；隐藏的一侧不刷新。
    pub(crate) fn sync_visible_pane(&mut self, cx: &mut Context<Self>) {
        if self.translation_on {
            self.refresh_view(cx);
        } else {
            self.preview_state
                .update(cx, |state, cx| state.set_text(&self.source, cx));
        }
    }

    /// 重试失败段：只重译顶栏列出的失败单元，不扩散到其它未译段。
    ///
    /// 原文在失败后又被编辑时，旧 key 可能已不在 units 里——`start_translation`
    /// 按 key 过滤，找不到的直接跳过。
    pub(crate) fn retry_failed(&mut self, cx: &mut Context<Self>) {
        if self.running || self.failures.is_empty() {
            return;
        }
        let keys: Vec<String> = self.failures.iter().map(|(key, _)| key.clone()).collect();
        self.start_translation(Some(keys), cx);
    }

    /// 开始翻译：`Some(keys)` 只译这些段（「翻译此段」/「重试失败段」）；
    /// `None` 按当前窗口取未译段（窗口化翻译）。
    ///
    /// 网络调用在后台执行器里跑（同步 provider），结果逐段回到 UI 线程写缓存并刷新视图。
    pub(crate) fn start_translation(
        &mut self,
        only_keys: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        if self.running {
            return;
        }
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            cx.notify();
            return;
        }
        let targets = match only_keys {
            Some(keys) => translation_targets(&self.units, &self.cache, Some(&keys)),
            None => self.window_targets(cx),
        };
        self.spawn_translation(targets, cx);
    }

    /// 真正启动一批翻译（窗口批次 / 重试 / 单段共用）。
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

        let streamed = self.streamed.clone();
        cx.spawn(async move |this, cx| {
            for unit in targets {
                if cancel.is_cancelled() {
                    break;
                }
                let provider = provider.clone();
                let cancel = cancel.clone();
                let streamed = streamed.clone();
                let source = unit.source().to_owned();
                let key = unit.key().to_owned();
                // 当前段的部分译文：后台只追加，UI 每 150ms 取一次。
                let partial = Arc::new(std::sync::Mutex::new(String::new()));
                if this
                    .update(cx, |this, _| {
                        this.translation.streaming = Some(StreamingBlock {
                            key: key.clone(),
                            text: partial.clone(),
                        });
                        this.translation.drawn = 0;
                    })
                    .is_err()
                {
                    break;
                }
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        provider.translate(
                            &TranslationRequest::to_chinese(source),
                            &cancel,
                            &mut |chunk| {
                                // 顶栏计数与块内回填各取所需：增量只进缓冲区，
                                // 由 UI 线程节流合入当前块。
                                streamed.fetch_add(chunk.chars().count(), Ordering::Relaxed);
                                if let Ok(mut buffer) = partial.lock() {
                                    buffer.push_str(chunk);
                                }
                            },
                        )
                    })
                    .await;
                let updated =
                    this.update(cx, |this, cx| this.on_unit_done(session, key, result, cx));
                if updated.is_err() {
                    break;
                }
            }
            this.update(cx, |this, cx| {
                this.finish_translation(session, cx);
                // 本批译完后，若用户未点停止且窗口内还有未译段就继续；否则暂停等滚动。
                if !this.cancel.is_cancelled() {
                    this.pump_window_translation(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn on_unit_done(
        &mut self,
        session: u64,
        key: String,
        result: Result<String, ProviderError>,
        cx: &mut Context<Self>,
    ) {
        // 任务属于上一篇文档（期间切换过）：结论作废，不能写进新文档的缓存。
        if session != self.session_generation {
            return;
        }
        self.translation.streaming = None;
        self.translation.drawn = 0;
        self.streamed.store(0, Ordering::Relaxed);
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

    /// 导出 `<文档>.zh.md`：目标已存在且不是本次会话刚导出的同一文件时先确认。
    pub(crate) fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(document_path) = self.document_path.clone() else {
            return;
        };
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            cx.notify();
            return;
        }
        let target = export_path(&document_path);
        if target.exists() && !self.export_is_expected(&target) {
            self.confirm_export_overwrite(target, window, cx);
            return;
        }
        self.export_now(target, cx);
    }

    /// 目标是不是本次会话刚导出、且之后没被外部改过的文件（是则不重复确认）。
    fn export_is_expected(&self, target: &Path) -> bool {
        let Some((path, stamp)) = &self.last_export else {
            return false;
        };
        path == target
            && std::fs::metadata(target)
                .and_then(|meta| meta.modified())
                .ok()
                .as_ref()
                == Some(stamp)
    }

    /// 覆盖确认：默认导出遇到已存在的文件时弹「覆盖 / 取消」。
    fn confirm_export_overwrite(
        &self,
        target: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = cx.weak_entity();
        let locale = self.locale;
        let name = target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let app = app.clone();
            let target = target.clone();
            alert
                .title(tr(locale, Text::ExportOverwriteTitle))
                .description(fill(
                    tr(locale, Text::ExportOverwriteDescription),
                    &[("name", &name)],
                ))
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("export-cancel")
                                .ghost()
                                .label(tr(locale, Text::UnsavedCancel))
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("export-confirm")
                                .primary()
                                .label(tr(locale, Text::ExportConfirm))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    app.update(cx, |this, cx| this.export_now(target.clone(), cx))
                                        .ok();
                                }),
                        ),
                )
        });
    }

    /// 清除译文缓存前的确认（破坏性动作，standards/10 §3）。
    pub(crate) fn confirm_clear_cache(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.weak_entity();
        let locale = self.locale;
        window.open_alert_dialog(cx, move |alert, _, _| {
            let app = app.clone();
            alert
                .title(tr(locale, Text::ClearCacheTitle))
                .description(tr(locale, Text::ClearCacheDesc))
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("clear-cache-cancel")
                                .ghost()
                                .label(tr(locale, Text::UnsavedCancel))
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("clear-cache-confirm")
                                .danger()
                                .label(tr(locale, Text::ClearCacheConfirm))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    app.update(cx, |this, cx| this.clear_translation_cache(cx))
                                        .ok();
                                }),
                        ),
                )
        });
    }

    /// 删除用户数据目录里的全部译文缓存，并清空内存缓存（当前视图回到未翻译）。
    fn clear_translation_cache(&mut self, cx: &mut Context<Self>) {
        let locale = self.locale;
        let result = match aimio_config::cache_dir() {
            Some(dir) if dir.exists() => clear_cache_directory(&dir),
            Some(_) => Ok(()),
            None => match &self.document_path {
                Some(document) => std::fs::remove_file(aimio_translate::legacy_cache_path(
                    document,
                ))
                .or_else(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(error)
                    }
                }),
                None => Ok(()),
            },
        };
        match result {
            Ok(()) => {
                self.cache = TranslationCache::default();
                self.cache.set_scope(self.cache_scope());
                self.failures.clear();
                self.message = Some(tr(locale, Text::ClearCacheDone).to_owned());
                self.sync_visible_pane(cx);
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::ClearCacheFailed),
                    &[("error", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 真正写译文（默认导出与「导出到」共用）。
    pub(crate) fn export_now(&mut self, target: PathBuf, cx: &mut Context<Self>) {
        let text = export_translation(&self.source, &self.units, &self.cache, self.locale);
        let locale = self.locale;
        self.message = Some(match crate::save::write_document(&target, &text) {
            Ok(()) => {
                self.last_export = std::fs::metadata(&target)
                    .and_then(|meta| meta.modified())
                    .ok()
                    .map(|stamp| (target.clone(), stamp));
                fill(
                    tr(locale, Text::Exported),
                    &[("path", &target.display().to_string())],
                )
            }
            Err(error) => fill(
                tr(locale, Text::ExportFailed),
                &[("error", &error.to_string())],
            ),
        });
        cx.notify();
    }
}

/// 删除缓存目录里的译文 `.json` 文件（保留目录本身与 models.dev 模型目录缓存）。
fn clear_cache_directory(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.file_name() == Some(std::ffi::OsStr::new("models-dev.json")) {
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(source: &str) -> Vec<TranslationUnit> {
        split_units(&Document::parse(source).expect("parse"))
    }

    #[test]
    fn only_keys_narrow_targets_to_matching_units() {
        let units = units("# 标题\n\n第一段。\n\n```\ncode\n```\n\n第二段。\n");
        let second = units
            .iter()
            .find(|unit| unit.source().contains("第二段"))
            .expect("second paragraph");
        let targets = translation_targets(
            &units,
            &TranslationCache::new(),
            Some(&[second.key().to_owned()]),
        );
        assert_eq!(targets.len(), 1);
        assert!(targets[0].source().contains("第二段"));
    }

    #[test]
    fn stale_keys_are_skipped_not_substituted() {
        let units = units("第一段。\n");
        let targets = translation_targets(
            &units,
            &TranslationCache::new(),
            Some(&["not-a-real-key".to_owned()]),
        );
        assert!(targets.is_empty());
    }

    #[test]
    fn clear_cache_directory_preserves_model_catalog() {
        let dir = std::env::temp_dir().join(format!("aimio-clear-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(dir.join("models-dev.json"), "{}").expect("catalog");
        std::fs::write(dir.join("doc-hash.json"), "{}").expect("translation");
        clear_cache_directory(&dir).expect("clear");
        assert!(dir.join("models-dev.json").exists());
        assert!(!dir.join("doc-hash.json").exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
