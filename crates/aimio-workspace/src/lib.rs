//! 工作区/文件/文档域后端（零 UI；ADR-0016 P1）。
//!
//! 内部模块私有，对外只经本文件重导出的公开入口调用；不依赖 `cpui`/`aimio-app`。

mod dir_view;
mod document;
mod file_kind;
mod files;
mod filter;
mod image_menu;
mod links;
mod outline;
mod path;
mod quick_open;
mod recent;
mod save;
mod scan;
mod sidebar;
mod storage;
mod trail;
mod viewer;
pub mod workspace_color;

pub use aimio_translate::{normalized_path_text, same_path_resolved, same_spelling};
pub use dir_view::{
    DirListing, DirNode, FolderSummary, NodeEntry, NodeFolder, RootSummary, ShallowDoc,
    ShallowFile, ShallowFolder, cleanup_legacy_workspace_snapshots, listing_entries,
    load_dir_listing, load_dir_listing_deferred, load_folder_summary, node_path, persist_dir_node,
    read_node, read_root_summary, read_saved_node, refresh_dir_listing, remove_dir_node,
    remove_workspace_nodes, write_dir_node, write_dir_node_pruning_gone_children,
};
pub use document::{
    Document, TranslationDomain, cache_bucket_for, cache_dir_for, cache_scope, legacy_cache_scopes,
    load_document_cache, modified_since, read_text, remember_document,
    remove_workspace_cache_bucket, save_target, translation_cache_path, translation_domain,
};
pub use file_kind::{FileKind, file_kind};
pub use files::{
    FileError, create_folder, delete, delete_with, dir_count, drop_cache_files, duplicate,
    is_cross_device, markdown_targets, migrate_caches_in, move_targets, move_to, next_path, rename,
    rename_case_only_with, valid_component,
};
pub use filter::{WorkspaceFilter, filter_outcome, format_of, is_selected};
pub use image_menu::{ImageMenuData, image_menu_data};
pub use links::{
    LinkTarget, OpenTarget, WikiTarget, heading_slugs, is_markdown_link, is_wiki_href,
    normalize_anchor, open_target, parse_wiki_href, percent_decode, resolve_link,
    resolve_wiki_href, resolve_wiki_image, resolve_wiki_link, same_file,
};
pub use outline::{extract_outline, heading_plain, plain_titles};
pub use path::{
    absolute, map_path, native, normalize_config_paths, path_starts_with, plain, relative_under,
    same_path, strip_path_prefix, workspace_root_for, workspace_root_for_normalized,
    workspace_root_for_original,
};
pub use quick_open::{
    QuickOpenEntry, QuickOpenHit, QuickOpenKind, QuickOpenResults, collect_entries, recent_hits,
    search,
};
pub use recent::{RecentEntry, RecentKind, new_document_dir, recent_entries, remember_workspace};
pub use save::{SaveAsError, plan_save_as, write_document};
pub use scan::{
    Entry, Kind, SCAN_MAX_DEPTH, SCAN_MAX_ENTRIES, ScanOutcome, collect_files, is_markdown,
    markdown_stem, root_label, scan, scanned_files,
};
pub use sidebar::{
    Row, RowKey, RowKind, SectionId, SidebarSections, build_rows, build_workspace_detail_rows,
    split_sections,
};
pub use storage::{
    StorageUsage, TRANSLATION_MAX_AGE_SECS, TRANSLATION_MAX_BYTES,
    cleanup_legacy_translation_cache, clear_all_caches, clear_remote_images,
    clear_translation_domain, clear_tree_snapshots, dir_size, format_bytes, now_epoch_secs,
    prune_translation_cache, storage_usage,
};
pub use trail::{TrailCacheEntry, document_trail};
pub use viewer::{
    DocumentKind, IMAGE_VIEW_MAX_BYTES, TEXT_VIEW_MAX_BYTES, ViewerError, document_kind,
    load_image_view_bytes, load_text_view,
};
