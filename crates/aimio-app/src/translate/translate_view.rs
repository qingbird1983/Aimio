//! 译文视图:块级行数据 + 逐行 Markdown 渲染(原版 translate_view.rs 同一模型)。
//!
//! 每行是 `render_blocks` 生成的 Markdown(对照 = 原文 + 引用译文;仅译文 = 译文),
//! 由 `ui.list` 虚拟化;流式回填用 `render_blocks_for_key` 只改当前块(见 `translate.rs`)。

use std::path::Path;
use std::sync::{Arc, Mutex};

use cpui::Ui;

use crate::app::App;
use crate::preview::document_theme::DocumentColors;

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
    let count = app.translation_rows.len();
    let rows = &app.translation_rows;
    let mut code_session = std::mem::take(&mut app.code_session);
    let mut math_cache = std::mem::take(&mut app.math_cache);
    let mut mermaid_cache = std::mem::take(&mut app.mermaid_cache);
    let mut remote_images = std::mem::take(&mut app.remote_images);
    let mut lightbox = std::mem::take(&mut app.lightbox);
    remote_images.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    let mut code = crate::preview::code::CodeCtx::new(
        &mut code_session,
        &mut math_cache,
        &mut mermaid_cache,
        &mut remote_images,
        &mut lightbox,
        app.locale,
    );
    let docs = &mut app.row_docs;
    let list = ui
        .list(count)
        .estimated_row_height(48)
        .fill()
        .show(|ui, index| {
            let Some(markdown) = rows.get(index) else {
                return;
            };
            let parsed = docs.get_mut(index).and_then(|slot| {
                if slot.is_none() {
                    *slot = aimio_md::Document::parse(markdown).ok();
                }
                slot.as_ref()
            });
            match parsed {
                Some(doc) => {
                    if let Some(click) =
                        crate::preview::md_view::render_markdown(ui, base, doc, colors, &mut code)
                        && let crate::preview::md_view::LinkClick::Translate(key) = click
                    {
                        pending = Some(key);
                    }
                }
                // 解析失败(库 panic 已被兜底)按原文显示，下一帧再试。
                None => {
                    ui.text(markdown.clone()).text_color(colors.text);
                }
            }
        });
    app.code_session = code_session;
    app.math_cache = math_cache;
    app.mermaid_cache = mermaid_cache;
    app.remote_images = remote_images;
    app.lightbox = lightbox;
    // 可见行 → 顶层块窗口(行与块一一对应):滚动到哪,窗口化翻译就续到哪。
    let (top, _) = ui.top_row(&list);
    if count > 0 {
        let visible = (list.rect().h.max(1.) / 40.).ceil() as usize + 2;
        app.visible_blocks = Some(top.min(count)..(top + visible).min(count));
    }
    if let Some(key) = pending {
        app.start_translation(Some(vec![key]), ui);
    }
}
