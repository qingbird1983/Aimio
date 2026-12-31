//! 编辑会话回收（离开文档页保留活文档模型，丢弃历史/选区/待定样式）。

use super::*;

impl RichEditor {
    /// 离开文档页回收编辑会话工作集：保留活文档模型，丢弃撤销/重做历史、选区与待定样式。
    pub fn release_editing_session(&mut self) {
        self.history.clear();
        self.selection = self
            .doc
            .source_selection(&DocSelection::caret(self.doc.start_pos()));
        self.pending_marks = None;
        self.smart_rollback = None;
    }
}
