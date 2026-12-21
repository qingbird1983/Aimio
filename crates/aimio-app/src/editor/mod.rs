//! 编辑器侧功能：源码编辑器（模型/排版/着色/自绘视图）、选区命令与查找替换。

use std::ops::Range;

pub(crate) mod commands;
pub(crate) mod editor_commands;
pub(crate) mod find_replace;
pub(crate) mod highlight;
pub(crate) mod layout;
pub(crate) mod model;
pub(crate) mod view;

use crate::app::App;
use model::Join;

impl App {
    /// 源码编辑器统一替换入口：成功则按内容比对刷新 dirty（原文仅保存写回）。
    pub(crate) fn editor_replace(&mut self, range: Range<usize>, with: &str, join: Join) -> bool {
        let changed = self
            .source_editor
            .replace(&mut self.editor, range, with, join);
        if changed {
            self.dirty = self.editor != self.saved_text;
        }
        changed
    }

    /// 外部直接改写 `app.editor` 后同步编辑器状态（清历史、光标夹紧、刷新 dirty）。
    /// 富编辑会话由 `synced_text` 比对自动重导入；这里同步清掉旧会话避免残留选区/历史。
    pub(crate) fn editor_external_change(&mut self) {
        self.source_editor.invalidate(&self.editor);
        self.rich_editor.clear();
        self.dirty = self.editor != self.saved_text;
        // 防抖代次信号（审计 27·14）。
        self.editor_mutated = true;
    }
}
