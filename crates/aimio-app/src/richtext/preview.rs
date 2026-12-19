//! 编辑页复杂块预览缓存（公式 / Mermaid）：挂在 `RichEditorState`，
//! 布局阶段与自绘阶段经 `RefCell` 共用同一份 LRU 缓存。

use crate::preview::highlight::HighlightCache;
use crate::preview::math::MathCache;
use crate::preview::mermaid::MermaidCache;

#[derive(Default)]
pub(crate) struct PreviewCaches {
    pub(crate) math: MathCache,
    pub(crate) mermaid: MermaidCache,
    pub(crate) highlight: HighlightCache,
}
