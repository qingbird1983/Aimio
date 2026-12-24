//! 文档库宫格后端（零 UI；ADR-0016 P4）。
//!
//! 内部模块私有，对外只经本文件重导出的公开入口调用；不依赖 `cpui`/`aimio-app`。
//! 渲染/卡片绘制/转场仍由 App 调 `aimio-markdown` + 媒体端口完成。

mod index;
mod scale;
mod sort;
mod thumb;
mod workspace_view;

pub use index::{
    Card, FolderDoc, GalleryEntry, ListRow, card_data, display_name, entries_from,
    entries_from_listing, entries_from_sorted, entries_under, entries_under_sorted, list_rows,
    list_rows_from_listing, same_path, subtree_for, workspace_entry_from_listing,
    workspace_entry_from_root_summary,
};
pub use scale::{thumb_content_width, thumb_ratio};
pub use sort::{
    LocalTime, RecentLookup, SortField, SortOrder, SortSpec, effective_sort, format_time,
    to_sort_spec,
};
pub use thumb::{
    DOC_ESTIMATE_FACTOR, DOC_FIXED_BYTES, MAX_BYTES, MAX_DOCS, PREFIX_BYTES, REVEAL,
    estimate_doc_bytes, folder_paths_in_rows, plan_tasks, thumb_keep_tasks_in_rows,
    thumb_tasks_in_rows,
};
pub use workspace_view::{
    workspace_entries, workspace_entries_from_listings, workspace_entries_from_root_summaries,
};
