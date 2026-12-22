//! 文档库宫格后端（零 UI；ADR-0016 P4）。
//!
//! 内部模块私有，对外只经本文件重导出的公开入口调用；不依赖 `cpui`/`aimio-app`。
//! 渲染/卡片绘制/转场仍由 App 调 `aimio-markdown` + 媒体端口完成。

mod index;
mod scale;
mod thumb;

pub use index::{
    Card, FolderDoc, GalleryEntry, card_data, display_name, entries_from, entries_under, same_path,
    subtree_for,
};
pub use scale::{thumb_content_width, thumb_ratio};
pub use thumb::{
    DOC_ESTIMATE_FACTOR, DOC_FIXED_BYTES, MAX_BYTES, MAX_DOCS, PREFIX_BYTES, REVEAL,
    estimate_doc_bytes, plan_tasks,
};
