//! 源码编辑器模型：实现已迁入 `aimio-editor`，此处重导出 app 仍在用的公开入口。
pub(crate) use aimio_editor::{
    Cursor, EditorState, Join, TextPatch, clamp_pos, next_boundary, prev_boundary, word_left,
    word_right,
};
