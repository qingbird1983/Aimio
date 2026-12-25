//! `App` 与富编辑会话的桥：锁/布局状态机、导入同步、编辑写回投影与 dirty。

use aimio_i18n::t;

use crate::app::{ActiveSurface, App, Layout, MainView};
use crate::workspace::document::Document;

/// 超过此字节数的文档解锁编辑页时，后台导入 `RichEditor`（短文档仍同步，保持即时可编辑）。
const ASYNC_SESSION_MIN_BYTES: usize = 32 * 1024;

/// 每帧收割后台编辑会话导入结果（只接受与当前 `App.editor` 仍一致的文本）。
pub(crate) fn poll_session(app: &mut App) {
    let Some(result) = app
        .rich_editor
        .pending
        .as_ref()
        .map(|(_, rx)| rx.try_recv())
    else {
        return;
    };
    match result {
        Ok(result) => {
            let Some((started_text, _)) = app.rich_editor.pending.take() else {
                return;
            };
            if started_text != app.editor {
                return;
            }
            match result {
                Ok(editor) => {
                    app.rich_editor.editor = Some(editor);
                    app.rich_editor.synced_text = started_text;
                    app.rich_editor.rebuild_aria_value();
                    app.rich_editor.focus_reset();
                }
                Err(error) => {
                    app.page_locked = true;
                    app.message = Some(t!("richtext-parse-failed", error = error).to_string());
                }
            }
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            app.rich_editor.pending = None;
        }
    }
}

/// 离屏自检页 `wysiwyg` / 新文档子窗口：文档就绪后自动解锁进入编辑页；仅已读成功可解锁。
pub(crate) fn poll_offscreen_unlock(app: &mut App) {
    if app.offscreen_unlock && app.units_ready {
        app.offscreen_unlock = false;
        if matches!(app.document, Document::Loaded { .. }) {
            app.toggle_lock();
        }
    }
}

impl App {
    /// 当前是否处于解锁编辑页且编辑页真的可见（文档内容表面 + Preview + 未锁；
    /// 主页/设置/宫格时即便锁态残留也不算编辑页，审计 25·1）。
    pub(crate) fn is_editing_page(&self) -> bool {
        self.layout == Layout::Preview
            && !self.page_locked
            && self.main_view == MainView::Document
            && self.active_surface() == ActiveSurface::LibraryContent
    }

    /// 切换布局三态（菜单/快捷键共用）：源码/分栏没有编辑态，离开 Preview 即回到锁住；
    /// 从源码/分栏回 Preview 时阅读页默认锁住；已在 Preview 时保持当前锁态。
    pub(crate) fn set_layout(&mut self, layout: Layout) {
        if layout == self.layout {
            return;
        }
        self.rich_editor.clear_pending();
        if layout != Layout::Preview {
            if !self.page_locked {
                self.preview_scroll = self.rich_editor.view_offset;
                self.flush_rich_to_reading();
                self.preview_scroll_reset = true;
                self.base_reading
                    .set_pending_anchor(self.rich_editor.anchor);
            }
            self.page_locked = true;
        }
        self.layout = layout;
    }

    /// 离开编辑页（锁定回阅读 / 切到源码或分栏）前：把当前编辑内容立即投影到原文与
    /// 阅读模型，阅读页/分栏看到的是当前编辑结果，不等 200ms 防抖或后台解析；
    /// 后台解析随后补齐大纲/脚注/译文单元（完成后唤醒下一帧收割）。
    pub(crate) fn flush_rich_to_reading(&mut self) {
        self.sync_rich_to_app();
        let Some(editor) = self.rich_editor.editor.as_ref() else {
            return;
        };
        let doc = editor.doc.clone();
        if self.editor != self.source {
            self.source = self.editor.clone();
            self.source_counts = crate::workspace::status_bar::counts(&self.source);
            self.message = None;
            self.reparse_units();
        }
        self.source_rich = Some(doc);
        self.base_reading.reset_doc();
    }

    /// 顶栏锁按钮：锁住阅读 ↔ 解锁编辑页；翻译进行中禁止解锁并提示；
    /// 源码/分栏下点击切回预览并锁住。
    pub(crate) fn toggle_lock(&mut self) {
        match self.layout {
            Layout::Preview if !self.page_locked => {
                self.page_locked = true;
                self.rich_editor.clear_pending();
                // 回阅读页沿用编辑页滚动位置（与阅读→编辑对称），并立即同步编辑内容。
                self.preview_scroll = self.rich_editor.view_offset;
                self.flush_rich_to_reading();
                self.preview_scroll_reset = true;
                self.base_reading
                    .set_pending_anchor(self.rich_editor.anchor);
            }
            Layout::Preview => {
                if self.running {
                    self.message = Some(t!("richtext-lock-blocked-running").to_string());
                    return;
                }
                // 骨架/读取失败/无文档都不能解锁成空编辑会话（审计 35·8 / 36 Should 17）：
                // 慢盘长文档骨架期与读盘失败时页面没有可编辑内容，建会话会与真实文档错位。
                if !matches!(self.document, Document::Loaded { .. }) {
                    return;
                }
                self.translation_on = false;
                self.visible_blocks = None;
                self.scroll_jump = None;
                self.jump_row = None;
                self.page_locked = false;
                // 编辑页从阅读位置进入，不跳回文首；按视口顶内容块恢复。
                self.rich_editor.view_offset = self.preview_scroll;
                self.rich_editor.scroll_to = Some(self.preview_scroll);
                self.rich_editor.pending_anchor = self.base_reading.current_anchor();
                if let Err(error) = self.ensure_rich_session() {
                    self.page_locked = true;
                    self.message = Some(t!("richtext-parse-failed", error = error).to_string());
                }
            }
            Layout::Source | Layout::Split => {
                self.layout = Layout::Preview;
                self.page_locked = true;
                self.rich_editor.clear_pending();
            }
        }
    }

    /// 新建文档载入后直接进入所见即所得编辑页并聚焦画布（无需先点锁按钮）。
    pub(crate) fn enter_new_document_editing(&mut self) {
        self.layout = Layout::Preview;
        self.page_locked = false;
        self.translation_on = false;
        self.visible_blocks = None;
        self.scroll_jump = None;
        self.jump_row = None;
        self.rich_editor.view_offset = 0.0;
        self.rich_editor.scroll_to = Some(0.0);
        self.rich_editor.pending_anchor = None;
        if let Err(error) = self.ensure_rich_session() {
            self.page_locked = true;
            self.message = Some(t!("richtext-parse-failed", error = error).to_string());
        } else {
            self.rich_editor.refocus = true;
        }
    }

    /// 确保富编辑会话与 `App.editor` 一致：首次解锁导入；外部改写过投影则重导入并清历史。
    /// 长文档改在后台线程导入（`pending` 有值期间 UI 画骨架，`poll_session` 收割）。
    pub(crate) fn ensure_rich_session(&mut self) -> Result<(), String> {
        let synced =
            self.rich_editor.editor.is_some() && self.rich_editor.synced_text == self.editor;
        if synced {
            return Ok(());
        }
        if self.rich_editor.pending.is_some() {
            return Ok(());
        }
        if self.editor.len() >= ASYNC_SESSION_MIN_BYTES {
            let text = self.editor.clone();
            let waker = self.ui_waker.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            self.rich_editor.pending = Some((text.clone(), rx));
            std::thread::spawn(move || {
                let result = aimio_markdown::document::RichEditor::from_source(&text)
                    .map_err(|error| error.to_string());
                let _ = tx.send(result);
                if let Some(waker) = waker {
                    waker.wake();
                }
            });
            return Ok(());
        }
        let editor = aimio_markdown::document::RichEditor::from_source(&self.editor)
            .map_err(|error| error.to_string())?;
        self.rich_editor.editor = Some(editor);
        self.rich_editor.synced_text = self.editor.clone();
        self.rich_editor.rebuild_aria_value();
        self.rich_editor.focus_reset();
        Ok(())
    }

    /// 编辑事务落位后写回 `App.editor` 投影并刷新 dirty；同步 `synced_text` 防误判外部修改。
    pub(crate) fn sync_rich_to_app(&mut self) {
        let Some(exported) = self
            .rich_editor
            .editor
            .as_ref()
            .map(|editor| editor.export().to_owned())
        else {
            return;
        };
        if self.editor != exported {
            self.editor = exported;
            self.rich_editor.synced_text = self.editor.clone();
            self.rich_editor.rebuild_aria_value();
            self.dirty = self.editor != self.saved_text;
            // 防抖代次信号(审计 27·14):投影变了,翻译防抖需要重新比对。
            self.editor_mutated = true;
        }
    }
}
