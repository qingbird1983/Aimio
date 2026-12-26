//! 译文视图：唯一路径走 `translate_base`（与预览同一整篇基座排版 + 阅读覆盖层）；
//! 本模块保留流式译文块数据。

use std::sync::{Arc, Mutex};

/// 对照 / 仅译文视图：唯一实现转交 [`super::translate_base::render`]。
pub(crate) fn render(
    app: &mut crate::app::App,
    ui: &mut cpui::Ui<'_>,
    base: &std::path::Path,
    colors: &crate::preview::document_theme::ReadingStyle,
    geo: crate::workspace::reading_geometry::ReadingGeometry,
) {
    super::translate_base::render(app, ui, base, colors, geo);
}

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
