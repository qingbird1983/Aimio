//! 译文视图的块级渲染与流式回填（Q-037）。
//!
//! 右栏译文是一行一个顶层块的列表：每个块单独一个 `TextView`，流式生成时只更新
//! 当前块的片段。并发翻译（Q-068）的回填按块序提交（`translate_run.rs`），所以这里
//! 看到的仍然是「文档前缀逐段完成」；流式主角恒为序最小的在飞段。这里只负责把
//! 后台追加的字符合入对应块。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gpui_kit::gpui::{Context, ListAlignment, ListState, px};

use aimio_translate::{ViewMode, render_blocks, render_blocks_for_key};

use crate::app::App;
use crate::panes::TranslationMode;

/// 正在流式生成的单元：后台线程只往 `text` 追加，UI 线程按节流读取。
#[derive(Clone)]
pub(crate) struct StreamingBlock {
    pub(crate) key: String,
    pub(crate) text: Arc<Mutex<String>>,
}

/// 译文视图的全部状态：块列表、每行片段与当前流式单元。
pub(crate) struct TranslationView {
    pub(crate) list: ListState,
    pub(crate) rows: Rc<RefCell<Vec<String>>>,
    pub(crate) streaming: Option<StreamingBlock>,
    /// 已绘制到的流式字节数：后台追加后 UI 只在变长时重渲染。
    pub(crate) drawn: usize,
}

impl Default for TranslationView {
    fn default() -> Self {
        Self {
            list: ListState::new(0, ListAlignment::Top, px(800.)),
            rows: Rc::new(RefCell::new(Vec::new())),
            streaming: None,
            drawn: 0,
        }
    }
}

impl App {
    /// 重建译文视图的块（译文没开启时什么都不做）。
    pub(crate) fn refresh_view(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if !self.translation_on {
            return;
        }
        // units 落后于原文时渲染会错位，等后台解析结果。
        if !self.units_ready {
            return;
        }
        let rows = self.render_rows(None);
        self.apply_rows(rows, cx);
    }

    fn view_mode(&self) -> ViewMode {
        match self.translation_mode {
            TranslationMode::Replace => ViewMode::TranslationOnly,
            TranslationMode::SideBySide => ViewMode::Both,
        }
    }

    /// 每个顶层块一段 Markdown；`partial` 是正在生成的那一段的未完成译文。
    fn render_rows(&self, partial: Option<(&str, &str)>) -> Vec<String> {
        render_blocks(
            &self.source,
            &self.units,
            &self.block_ranges,
            &self.cache,
            self.view_mode(),
            self.locale,
            partial,
        )
    }

    /// 写入新片段；行数变化重置列表，内容变化的行重新测量高度。
    fn apply_rows(&mut self, rows: Vec<String>, cx: &mut Context<Self>) {
        let texts = self.translation.rows.clone();
        let mut current = texts.borrow_mut();
        if current.len() != rows.len() {
            self.translation.list.reset(rows.len());
        } else {
            for (ix, (old, new)) in current.iter().zip(rows.iter()).enumerate() {
                if old != new {
                    self.translation.list.remeasure_items(ix..ix + 1);
                }
            }
        }
        *current = rows;
        drop(current);
        cx.notify();
    }

    /// 流式刷新：后台只追加字符；这里按节流把当前段的最新文本局部合入命中块。
    pub(crate) fn refresh_stream_view(&mut self, cx: &mut Context<Self>) {
        if !self.translation_on || !self.units_ready {
            return;
        }
        let Some((key, text)) = self.translation.streaming.as_ref().and_then(|stream| {
            let text = stream.text.lock().ok()?.clone();
            Some((stream.key.clone(), text))
        }) else {
            return;
        };
        if text.len() <= self.translation.drawn {
            return;
        }
        self.translation.drawn = text.len();
        if self.translation.rows.borrow().len() != self.block_ranges.len() {
            let rows = self.render_rows(Some((&key, &text)));
            self.apply_rows(rows, cx);
            return;
        }
        let updates = render_blocks_for_key(
            &self.source,
            &self.units,
            &self.block_ranges,
            &self.cache,
            self.view_mode(),
            self.locale,
            &key,
            &text,
        );
        let mut rows = self.translation.rows.borrow_mut();
        for (ix, rendered) in updates {
            if let Some(slot) = rows.get_mut(ix)
                && *slot != rendered
            {
                *slot = rendered;
                self.translation.list.remeasure_items(ix..ix + 1);
            }
        }
        drop(rows);
        cx.notify();
    }
}
