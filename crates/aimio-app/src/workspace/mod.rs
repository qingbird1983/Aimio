//! 工作区域：纯逻辑（扫描/路径/面包屑/侧栏行模型等）已迁入 `aimio-workspace`
//! （ADR-0016 P1），此处重导出公开入口；本模块保留仍依赖 UI/App 编排的适配模块。

pub(crate) mod doc_viewport;
pub(crate) mod document;
mod document_cache_scope;
pub(crate) mod filter;
pub(crate) mod history;
pub(crate) mod home;
pub(crate) mod links;
pub(crate) mod outline;
pub(crate) mod panes;
pub(crate) mod reading_base;
pub(crate) mod reading_geometry;
pub(crate) mod scroll_motion;
#[cfg(test)]
mod scroll_persist_tests;
pub(crate) mod scroll_sync;
pub(crate) mod section;
pub(crate) mod sidebar;
pub(crate) mod status_bar;
pub(crate) mod unsaved_dialog;
pub(crate) mod viewer;
pub(crate) mod wiki;

pub(crate) use aimio_workspace::same_path as path_eq;
pub(crate) use aimio_workspace::{
    Entry, Kind, ScanOutcome, TrailCacheEntry, absolute, document_trail, native,
    normalize_config_paths, path_starts_with, plain, relative_under, root_label, same_path, scan,
    workspace_root_for_normalized, workspace_root_for_original,
};
