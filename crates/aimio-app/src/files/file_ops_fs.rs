//! 文件操作纯磁盘/路径辅助：实现已迁入 `aimio-workspace::files`，此处仅重导出公开入口。
pub(crate) use aimio_workspace::{
    is_cross_device, markdown_targets, migrate_caches_in, next_path, rename_case_only_with,
    valid_component,
};
