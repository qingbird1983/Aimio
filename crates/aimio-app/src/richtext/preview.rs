//! 编辑页复杂块预览缓存（公式 / Mermaid），由 `RichEditorState` 持有；
//! 排版经核心 `MediaProvider` 端口借用，绘制与浮层共享同一 LRU 缓存。

use crate::preview::math::MathCache;
use crate::preview::mermaid::MermaidCache;

#[derive(Default)]
pub(crate) struct PreviewCaches {
    pub(crate) math: MathCache,
    pub(crate) mermaid: MermaidCache,
}
