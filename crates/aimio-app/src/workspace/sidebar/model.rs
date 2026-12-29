//! 侧栏可见行模型：实现已迁入 `aimio-workspace::sidebar`，此处仅重导出公开入口。
pub(crate) use aimio_workspace::{
    Row, RowKey, RowKind, build_rows, build_workspace_detail_rows, split_sections,
};
