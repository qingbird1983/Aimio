//! 译文视图:块级行数据 + 逐行 Markdown 渲染(原版 translate_view.rs 同一模型)。
//!
//! 每行是 `render_blocks` 生成的 Markdown(对照 = 原文 + 引用译文;仅译文 = 译文),
//! 由 `ui.list` 虚拟化;流式回填用 `render_blocks_for_key` 只改当前块(见 `translate.rs`)。

use std::path::Path;
use std::sync::{Arc, Mutex};

use cpui::Ui;

use crate::app::App;
use crate::document_theme::DocumentColors;

/// 在飞段的部分译文:后台线程只追加;UI 150ms 节拍读取上屏。
pub(crate) struct StreamingBlock {
    pub(crate) key: String,
    pub(crate) text: Arc<Mutex<String>>,
}

impl StreamingBlock {
    /// 读出当前缓冲快照(锁粒度极短,复制小字符串)。
    pub(crate) fn snapshot(&self) -> String {
        self.text
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }
}

/// 对照 / 仅译文视图(虚拟列表,一行一个顶层块;行是 Markdown)。
///
/// 借用面:列表闭包期间只读 `translation_rows`;「翻译此段」点击收集到 `pending`,
/// 渲染后统一执行(需要 `&mut App`)。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>, base: &Path, colors: &DocumentColors) {
    let mut pending: Option<String> = None;
    let rows = &app.translation_rows;
    ui.list(rows.len())
        .estimated_row_height(48)
        .fill()
        .show(|ui, index| {
            let Some(markdown) = rows.get(index) else {
                return;
            };
            if let Some(key) = crate::md_view::render_markdown(ui, base, markdown, colors) {
                pending = Some(key);
            }
        });
    if let Some(key) = pending {
        app.start_translation(Some(vec![key]), ui);
    }
}
