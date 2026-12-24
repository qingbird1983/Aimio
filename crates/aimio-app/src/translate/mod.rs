//! 翻译控制:单元重建、目标选取与会话入口(并发执行在 `translate_run.rs`,
//! 导出在 `translate_export.rs`,窗口化在 `translate_window.rs`)。

pub(crate) mod translate_base;
pub(crate) mod translate_export;
pub(crate) mod translate_group;
pub(crate) mod translate_run;
pub(crate) mod translate_view;
pub(crate) mod translate_window;

use aimio_i18n::t;

use crate::app::App;

pub(crate) use aimio_translate::{Parsed, parse_units, translation_targets};

/// 一次后台解析的产物（类型在 `aimio_translate::Parsed`；解析/切分/目标选择已归后端）。
/// Provider / 翻译引擎指纹：只有排版无关的字段变化时才重建 provider。
#[derive(PartialEq)]
pub(crate) struct EngineFingerprint {
    mock: bool,
    proxy: aimio_config::ProxySettings,
    translation: aimio_config::TranslationSettings,
    providers: Vec<aimio_config::ProviderProfile>,
    detected_proxy: Option<String>,
}

impl App {
    /// 编辑器内容稳定后调用(200ms 防抖期满):更新原文、在后台重算翻译单元。
    ///
    /// cpui 版由每帧防抖检查触发(`debounce_source`),替代原版的编辑器 observe。
    pub(crate) fn apply_source(&mut self, source: String) {
        // 内容没变就什么都不做,否则会顺手清掉刚设置的翻译提示。
        if source == self.source {
            return;
        }
        self.source = source;
        // 字数/行数在内容变更点算好,状态栏每帧只读缓存(审计 19 的每帧全量统计)。
        self.source_counts = crate::workspace::status_bar::counts(&self.source);
        // 原文变了,上一轮的翻译结论("已全部命中缓存"等)不再成立。
        self.message = None;
        self.reparse_units();
    }

    /// 在后台重算翻译单元;序号对不上的结果直接丢弃(解析期间原文又变了)。
    ///
    /// 整篇解析在 10 万字文档上约 138ms,必须离开 UI 线程(Q-010 口径)。
    pub(crate) fn reparse_units(&mut self) {
        self.units_generation += 1;
        self.units_ready = false;
        // 已有解析在跑：只登记「落地后再解析当前内容」，不为每次防抖叠加线程。
        if self.parse_rx.is_some() {
            self.parse_pending = true;
            return;
        }
        let generation = self.units_generation;
        let text = self.source.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.parse_rx = Some(rx);
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let outcome = parse_units(&text);
            let _ = tx.send((generation, outcome));
            if let Some(waker) = waker {
                waker.wake();
            }
        });
    }

    /// 每帧收割解析结果(代次不匹配则丢弃)。
    pub(crate) fn poll_parse(&mut self) {
        let Some(result) = self.parse_rx.as_ref().map(|rx| rx.try_recv()) else {
            return;
        };
        let (generation, parsed) = match result {
            Ok(value) => value,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                // 线程异常退出：释放通道，别让后续解析永远卡在「在途」。
                self.parse_rx = None;
                self.parse_pending = false;
                return;
            }
        };
        self.parse_rx = None;
        if self.parse_pending {
            // 在途期间内容又变了：旧结果作废，按最新 source 补跑一次。
            self.parse_pending = false;
            self.reparse_units();
            return;
        }
        if self.units_generation != generation {
            return;
        }
        self.units = parsed.units;
        self.outline = parsed.outline;
        self.outline_blocks = parsed.outline_blocks;
        self.block_ranges = parsed.block_ranges;
        self.source_doc = Some(parsed.doc);
        self.source_rich = parsed.rich;
        self.base_reading.reset_doc();
        // 脚注索引随解析落地重建一次(渲染每帧 Rc 共享,不再全树重建——审计 13·21)。
        self.footnote_index =
            std::rc::Rc::new(aimio_markdown::semantic::footnote::FootnoteIndex::build(
                self.source_doc.as_ref().expect("just set"),
            ));
        self.units_ready = true;
        // 大纲整体换新:标题纯文本按新 units + 当前缓存直接重建(不走脏标记)。
        crate::workspace::outline::rebuild_titles(self);
        self.rebuild_translation_rows();
        // 相对 `.md#anchor` 打开的新文档就绪后跳到锚点标题。
        self.consume_pending_anchor();
    }

    /// 按当前配置重建 provider 与缓存作用域。
    ///
    /// provider 只在启动时构建会让设置页改动不生效(换引擎 / 模型 / key / 免费源 / 代理
    /// 都要重启);配置写回时调用这里,作用域变了就按新作用域重建译文行。
    pub(crate) fn refresh_translation_engine(&mut self) {
        let fingerprint = EngineFingerprint {
            mock: self.mock,
            proxy: self.config.proxy.clone(),
            translation: self.config.features.translation.clone(),
            providers: self.config.providers.clone(),
            detected_proxy: self.proxy_ui.detected_url().map(str::to_owned),
        };
        if self.engine_fingerprint.as_ref() == Some(&fingerprint) {
            return;
        }
        self.engine_fingerprint = Some(fingerprint);
        let old_scope = self.cache.scope().to_owned();
        let old_domain = if old_scope.starts_with("translation/free/") {
            aimio_workspace::TranslationDomain::Free
        } else {
            aimio_workspace::TranslationDomain::Model
        };
        let new_domain = self.translation_domain();
        self.provider =
            crate::boot::build_provider(self.mock, &self.config, self.proxy_ui.detected_url());
        // 免费源与大模型译文分域存放（质量不同，互不混用）：切换域时先把旧域缓存
        // 落盘，再换读新域文件；同域内换模型/免费源继续共用文件、由 scope 隔离。
        if old_domain != new_domain
            && let Some(document) = self.document_path.clone()
        {
            let _ = self.save_cache();
            let (cache, file) = aimio_workspace::load_document_cache(
                &crate::workspace::document::cache_dir_for(&document),
                &document,
                &self.workspaces,
                new_domain,
            );
            self.cache = cache;
            self.cache_file = Some(file);
        }
        self.apply_cache_scope();
        if old_scope == self.cache.scope() {
            return;
        }
        // 作用域一变，旧模型在途结果必须作废并停止：否则会按当前作用域写进新模型缓存。
        if self.running {
            self.cancel.cancel();
            self.finish_translation(0.0);
        } else if self.translation_on {
            self.rebuild_translation_rows();
        }
        // 作用域变了,标题命中的译文键随之变化,标题缓存作废。
        crate::workspace::outline::invalidate_titles(self);
    }

    /// 视图模式:对照(原文 + 引用译文)或仅译文(原版 `ViewMode`)。
    pub(crate) fn view_mode(&self) -> aimio_translate::ViewMode {
        if self.translation_side_by_side {
            aimio_translate::ViewMode::Both
        } else {
            aimio_translate::ViewMode::TranslationOnly
        }
    }

    /// 重建每个顶层块的译文行(原版 `refresh_view` 的数据面):每行一段 Markdown,
    /// 对照模式下原文后接引用译文,未译段落带「翻译此段」链接。
    pub(crate) fn rebuild_translation_rows(&mut self) {
        if !self.units_ready {
            return;
        }
        self.translation_rows = aimio_translate::render_blocks(
            &self.source,
            &self.units,
            &self.block_ranges,
            &self.cache,
            self.view_mode(),
            None,
        );
        for row in &mut self.translation_rows {
            *row = localize_row(row);
        }
        self.stream_drawn = 0;
    }

    /// 流式节拍:把「序最小的在飞段」的最新部分译文合入它所在的块(原版
    /// `refresh_stream_view`:只改命中块,不动其他行)。
    pub(crate) fn refresh_stream_rows(&mut self) {
        if !self.translation_on || !self.units_ready {
            return;
        }
        let Some(block) = self.stream_units.values().next() else {
            return;
        };
        let key = block.key.clone();
        let text = block.snapshot();
        if text.len() <= self.stream_drawn {
            return;
        }
        self.stream_drawn = text.len();
        let updates = aimio_translate::render_blocks_for_key(
            &self.source,
            &self.units,
            &self.block_ranges,
            &self.cache,
            self.view_mode(),
            &key,
            Some(&text),
        );
        self.apply_row_updates(updates);
    }

    /// 把局部渲染结果写回译文行（`render_blocks_for_key` 的落点；完成提交与流式共用）。
    pub(crate) fn apply_row_updates(&mut self, updates: Vec<(usize, String)>) {
        for (index, rendered) in updates {
            if let Some(slot) = self.translation_rows.get_mut(index) {
                *slot = localize_row(&rendered);
            }
        }
    }

    /// 编辑器防抖:编辑器值与镜像不一致时启动计时,200ms 无变化即 apply_source
    /// (原版 PREVIEW_SYNC_DELAY 口径)。返回内容是否更新(供 dirty/预览联动)。
    pub(crate) fn debounce_source(&mut self, ui: &mut cpui::Ui<'_>) -> bool {
        // 代次门控(审计 27·14):只有编辑器值有变化信号(源码编辑 rev 前进、
        // 富编辑回写/外部改写置位)才做全量比对;常态帧 O(1) 早退,1MB 文档
        // 不再每帧全量 memcmp。
        let mutated = self.editor_mutated || self.source_editor.rev != self.debounce_rev_seen;
        self.editor_mutated = false;
        self.debounce_rev_seen = self.source_editor.rev;
        if !mutated || self.editor == self.source {
            self.source_dirty_at = None;
            return false;
        }
        let now = ui.elapsed().as_secs_f64();
        let started = *self.source_dirty_at.get_or_insert(now);
        if now - started < SOURCE_DEBOUNCE {
            // 防抖期内请求下一帧继续检查。
            ui.request_repaint_after(std::time::Duration::from_millis(
                ((SOURCE_DEBOUNCE - (now - started)) * 1000.0).ceil() as u64,
            ));
            return false;
        }
        self.source_dirty_at = None;
        let text = self.editor.clone();
        self.apply_source(text);
        true
    }

    /// 重试失败段:只重译顶栏列出的失败单元,不扩散到其它未译段。
    ///
    /// 原文在失败后又被编辑时,旧 key 可能已不在 units 里——按 key 过滤,找不到的直接跳过。
    pub(crate) fn retry_failed(&mut self, ui: &mut cpui::Ui<'_>) {
        if self.running || self.failures.is_empty() {
            return;
        }
        let keys: Vec<String> = self.failures.iter().map(|(key, _)| key.clone()).collect();
        self.start_translation(Some(keys), ui);
    }

    /// 开始翻译:`Some(keys)` 只译这些段(「翻译此段」/「重试失败段」);
    /// `None` 按当前窗口取未译段(窗口化翻译)。
    pub(crate) fn start_translation(
        &mut self,
        only_keys: Option<Vec<String>>,
        ui: &mut cpui::Ui<'_>,
    ) {
        if self.running {
            return;
        }
        if !self.units_ready {
            self.message = Some(t!("commands-parsing").to_string());
            return;
        }
        let targets = match only_keys {
            Some(keys) => translation_targets(&self.units, &self.cache, Some(&keys)),
            None => self.window_targets(),
        };
        self.spawn_translation(targets, ui);
    }
}

/// 编辑器内容防抖(200ms;原版 PREVIEW_SYNC_DELAY 口径)。
const SOURCE_DEBOUNCE: f64 = 0.2;

/// 逻辑层的占位 token → 当前界面语言文案（语言切换后由重建重新生成）。
fn localize_row(markdown: &str) -> String {
    if !markdown.contains(aimio_translate::UNTRANSLATED_TOKEN)
        && !markdown.contains(aimio_translate::TRANSLATE_THIS_TOKEN)
    {
        return markdown.to_owned();
    }
    markdown
        .replace(
            aimio_translate::UNTRANSLATED_TOKEN,
            t!("preview-untranslated"),
        )
        .replace(
            aimio_translate::TRANSLATE_THIS_TOKEN,
            t!("preview-translate-this"),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::parse::Document;
    use aimio_translate::{TranslationCache, TranslationUnit, split_units};

    #[test]
    fn outline_maps_headings_to_top_level_blocks() {
        let parsed = parse_units("# A\n\npara\n\n## B\n\npara2\n");
        assert_eq!(parsed.outline.len(), 2);
        assert_eq!(parsed.outline_blocks, vec![0, 2]);
        assert_eq!(parsed.block_ranges.len(), 4);
    }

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
    fn only_keys_deduplicates_identical_units() {
        let units = units("Same line.\n\nSame line.\n");
        assert_eq!(units.len(), 2);
        let key = units[0].key().to_owned();
        let targets = translation_targets(&units, &TranslationCache::new(), Some(&[key]));
        assert_eq!(targets.len(), 1);
    }
}
