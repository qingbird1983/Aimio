//! 翻译控制：单元重建、对照视图刷新、后台翻译任务与导出。

use gpui_kit::gpui::Context;
use loommd_i18n::{Text, fill, tr};
use loommd_md::Document;
use loommd_translate::{
    CancelToken, ProviderError, TranslationRequest, TranslationUnit, ViewMode, export_path,
    export_translation, plan, render_view, split_units,
};

use crate::app::{App, TranslationMode};

/// 解析原文并切成翻译单元；解析失败时退回空列表（界面仍显示原文）。
pub(crate) fn parse_units(source: &str) -> Vec<TranslationUnit> {
    Document::parse(source)
        .map(|doc| split_units(&doc))
        .unwrap_or_default()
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
            let units = cx
                .background_executor()
                .spawn(async move { parse_units(&text) })
                .await;
            this.update(cx, |this, cx| {
                // 解析期间原文又变了：这份结果已经过期，丢弃（更新的任务会接手）。
                if this.units_generation != generation {
                    return;
                }
                this.units = units;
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

    /// 顶栏「翻译」开关：已开启就回原文，未开启就翻译全文并进入译文。
    pub(crate) fn toggle_translation(&mut self, cx: &mut Context<Self>) {
        if self.translation_on {
            self.translation_on = false;
            self.sync_visible_pane(cx);
            cx.notify();
            return;
        }
        self.start_translation(None, cx);
    }

    /// 重建译文视图的文本（译文没开启时什么都不做）。
    pub(crate) fn refresh_view(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if !self.translation_on {
            return;
        }
        // units 落后于原文时渲染会错位，等后台解析结果。
        if !self.units_ready {
            return;
        }
        let mode = match self.translation_mode {
            TranslationMode::Replace => ViewMode::TranslationOnly,
            TranslationMode::SideBySide => ViewMode::Both,
        };
        let text = render_view(&self.source, &self.units, &self.cache, mode, self.locale);
        self.view_state
            .update(cx, |state, cx| state.set_text(&text, cx));
    }

    /// 开始翻译：`only_key` 为 `Some` 时只译该段（「翻译此段」入口），否则译全部待译段落。
    ///
    /// 网络调用在后台执行器里跑（同步 provider），结果逐段回到 UI 线程写缓存并刷新视图。
    pub(crate) fn start_translation(&mut self, only_key: Option<String>, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            cx.notify();
            return;
        }
        let Some(provider) = self.provider.clone() else {
            return;
        };

        let targets: Vec<TranslationUnit> = match &only_key {
            Some(key) => self
                .units
                .iter()
                .filter(|unit| unit.is_translatable() && unit.key() == key)
                .cloned()
                .collect(),
            None => {
                let round = plan(&self.units, &self.cache);
                round
                    .missing
                    .iter()
                    .map(|index| self.units[*index].clone())
                    .collect()
            }
        };
        if targets.is_empty() {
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
        self.message = None;
        // 翻译一开始就把右栏切到译文：否则进度在跑、右栏还停在原文预览。
        self.translation_on = true;
        self.sync_visible_pane(cx);
        cx.notify();

        cx.spawn(async move |this, cx| {
            for unit in targets {
                if cancel.is_cancelled() {
                    break;
                }
                let provider = provider.clone();
                let cancel = cancel.clone();
                let source = unit.source().to_owned();
                let key = unit.key().to_owned();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        provider.translate(
                            &TranslationRequest::to_chinese(source),
                            &cancel,
                            &mut |_| {},
                        )
                    })
                    .await;
                let updated =
                    this.update(cx, |this, cx| this.on_unit_done(session, key, result, cx));
                if updated.is_err() {
                    break;
                }
            }
            this.update(cx, |this, cx| this.finish_translation(session, cx))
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
        self.cache.save(&path).err().map(|error| error.to_string())
    }

    /// 导出 `<文档>.zh.md`：仅译文，原样保留块与未译段落保留原文；原文文件不被改写。
    pub(crate) fn export(&mut self, cx: &mut Context<Self>) {
        let Some(document_path) = self.document_path.clone() else {
            return;
        };
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            cx.notify();
            return;
        }
        let target = export_path(&document_path);
        let text = export_translation(&self.source, &self.units, &self.cache, self.locale);
        let locale = self.locale;
        self.message = Some(match crate::save::write_document(&target, &text) {
            Ok(()) => fill(
                tr(locale, Text::Exported),
                &[("path", &target.display().to_string())],
            ),
            Err(error) => fill(
                tr(locale, Text::ExportFailed),
                &[("error", &error.to_string())],
            ),
        });
        cx.notify();
    }
}
