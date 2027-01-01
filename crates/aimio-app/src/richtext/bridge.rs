//! `App` 与富编辑会话的桥：锁/布局状态机、导入同步、编辑写回投影与 dirty。

use aimio_i18n::t;

use crate::app::{ActiveSurface, App, Layout, MainView};
use crate::workspace::document::Document;
use aimio_markdown::document::{EditPlanner, RichDoc};

/// 超过此字节数的文档解锁编辑页时，后台导入 `EditPlanner`（短文档仍同步，保持即时可编辑）。
const ASYNC_SESSION_MIN_BYTES: usize = 32 * 1024;

/// 每帧收割后台编辑会话导入结果（只接受与当前 `app.text.text()` 仍一致的文本）。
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
            if started_text != app.text.text() {
                return;
            }
            match result {
                Ok(editor) => {
                    app.rich_editor.editor = Some(editor);
                    app.rich_editor.synced_text = started_text;
                    app.rich_editor.live_prefix = false;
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

/// 离屏自检页 `wysiwyg` / 默认显示「编辑」：文档就绪后自动解锁进入编辑页；仅已读成功可解锁。
pub(crate) fn poll_offscreen_unlock(app: &mut App) {
    if app.pending_open_edit && app.units_ready {
        app.pending_open_edit = false;
        if matches!(app.document, Document::Loaded { .. }) {
            app.toggle_lock();
        }
    }
    if app.offscreen_unlock && app.units_ready {
        app.offscreen_unlock = false;
        if matches!(app.document, Document::Loaded { .. }) {
            app.toggle_lock();
        }
    }
}

impl App {
    /// 后台解析落地：把富文档装入唯一活文档会话（预览/编辑同读这份 `RichDoc`）。
    /// 解锁编辑页是活文档真源：解析结果只刷新 units/outline/脚注，不替换活文档
    /// （避免块 id 重排与光标/滚动跳位）；锁住阅读 / 源码 / 分栏等非编辑会话下，
    /// 整篇解析的文本与活文档不同时替换，保证预览与源码编辑一致（Q-242）；
    /// 文本相同不替换，保住锁回编辑页后的块身份与撤销历史。
    pub(crate) fn install_parsed_rich(&mut self, rich: RichDoc, prefix: bool) {
        if self.rich_editor.editor.is_none() {
            self.install_live_rich(rich, prefix);
            return;
        }
        // 编辑会话持有活文档（含暂离文档表面、锁态残留时）：不替换。
        if self.layout == Layout::Preview && !self.page_locked {
            return;
        }
        let Some(editor) = self.rich_editor.editor.as_ref() else {
            return;
        };
        // 首屏前缀只接首次装入，不降级/不覆盖已有活文档；整篇解析按源码差异替换。
        let replace = !prefix && editor.doc.source != rich.source;
        if replace {
            self.install_live_rich(rich, false);
        }
    }

    fn install_live_rich(&mut self, rich: RichDoc, prefix: bool) {
        // 替换活文档时按内容/位置保留旧块 id，避免展开态等块 id 键控状态指向别的块（审计 47·10）。
        let rich = match self.rich_editor.editor.as_ref() {
            Some(previous) if previous.doc.source != rich.source => {
                aimio_markdown::document::adopt_fresh(rich, &previous.doc)
            }
            _ => rich,
        };
        self.rich_editor.synced_text = rich.source.clone();
        self.rich_editor.editor = Some(EditPlanner::new(rich));
        self.rich_editor.live_prefix = prefix;
        self.rich_editor.rebuild_aria_value();
        self.rich_editor.focus_reset();
        self.retain_expanded_block();
    }

    /// 展开目标块被删除/合并后收起共享源码展开状态。
    pub(crate) fn retain_expanded_block(&mut self) {
        self.display.retain_blocks(|id| {
            self.rich_editor
                .editor
                .as_ref()
                .is_some_and(|editor| editor.doc.find_block(id).is_some())
        });
    }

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
    ///
    /// 任何切换前都登记阅读视口锚点，并在切出/切入源码页与阅读页时把当前视口顶位置
    /// 换算成对侧坐标预置（审计 45 附录：此前新滚动容器从 0 覆盖 `viewport.anchor`，
    /// 切布局回文首）。
    pub(crate) fn sync_editor_selection_to_source_cursor(&mut self) {
        let Some(selection) = self
            .rich_editor
            .editor
            .as_ref()
            .map(|editor| editor.selection)
        else {
            return;
        };
        let snapped = selection.snapped(self.text.text());
        self.text.set_selection(snapped);
        self.source_editor.preferred_x = None;
    }

    pub(crate) fn sync_source_cursor_to_editor_selection(&mut self) {
        let source = self.text.selection().snapped(self.text.text());
        if let Some(editor) = self.rich_editor.editor.as_mut() {
            editor.selection = source.snapped(&editor.doc.source);
        }
    }

    pub(crate) fn set_layout(&mut self, layout: Layout) {
        if layout == self.layout {
            return;
        }
        let previous = self.layout;
        self.rich_editor.clear_pending();
        let source_byte = if previous == Layout::Source {
            crate::workspace::scroll_sync::source_byte_at_offset(self)
        } else {
            crate::workspace::scroll_sync::right_view(self).and_then(|(doc, laid)| {
                self.viewport.anchor.and_then(|anchor| {
                    crate::workspace::scroll_sync::anchor_to_byte(doc, laid, anchor)
                })
            })
        };
        if layout != Layout::Preview {
            if !self.page_locked {
                self.flush_rich_to_reading();
            }
            self.page_locked = true;
        }
        if (previous == Layout::Source
            || (previous == Layout::Split
                && layout == Layout::Preview
                && self.source_editor.focused))
            && layout != Layout::Source
        {
            self.sync_source_cursor_to_editor_selection();
        }
        if (layout == Layout::Source && previous != Layout::Source)
            || (layout == Layout::Split && previous == Layout::Preview)
        {
            self.sync_editor_selection_to_source_cursor();
        }
        self.viewport.keep_anchor();
        if layout != Layout::Split {
            self.source_scroll_byte = None;
        }
        self.layout = layout;
        match layout {
            Layout::Split => self.sync_into_split(previous),
            Layout::Source => {
                // 从预览/分栏切入源码：预置编辑器滚动字节，定位到右栏当前视口顶。
                if let Some(byte) = source_byte {
                    self.source_scroll_byte =
                        Some((byte.max(0.0) as usize).min(self.text.text().len()));
                    self.source_editor.pin_scroll();
                }
            }
            Layout::Preview => {
                // 从源码/分栏回到预览：预置阅读锚点（无已排几何时退回顶层块锚点）。
                if let Some(byte) = source_byte {
                    let anchor =
                        crate::workspace::scroll_sync::right_view(self).and_then(|(doc, laid)| {
                            crate::workspace::scroll_sync::byte_to_anchor(doc, laid, byte)
                        });
                    let anchor = anchor.or_else(|| {
                        let doc = self.translation_projection.as_ref().or_else(|| {
                            self.rich_editor.editor.as_ref().map(|editor| &editor.doc)
                        })?;
                        crate::workspace::scroll_sync::byte_to_block_anchor(doc, byte)
                    });
                    if anchor.is_some() {
                        self.viewport.pending_anchor = anchor;
                    }
                }
            }
        }
    }

    /// 切入分栏：按切入前所在页的位置初始化两侧同步锚点（不跳顶）。
    fn sync_into_split(&mut self, previous: Layout) {
        if previous == Layout::Source {
            let Some(byte) = crate::workspace::scroll_sync::source_byte_at_offset(self) else {
                return;
            };
            self.scroll_sync_anchor = crate::workspace::scroll_sync::ScrollSyncAnchor::at(byte);
            let view = if self.translation_on {
                self.translate_base.last_layout().and_then(|laid| {
                    self.translation_projection
                        .as_ref()
                        .or_else(|| self.rich_editor.editor.as_ref().map(|editor| &editor.doc))
                        .map(|doc| (doc, laid))
                })
            } else {
                self.rich_editor
                    .editor
                    .as_ref()
                    .zip(self.base_reading.last_layout())
                    .map(|(editor, laid)| (&editor.doc, laid))
            };
            if let Some((doc, laid)) = view
                && let Some(anchor) = crate::workspace::scroll_sync::byte_to_anchor(doc, laid, byte)
            {
                self.viewport.pending_anchor = Some(anchor);
            }
            return;
        }
        // 预览/编辑：按右栏当前锚点换算源码字节，编辑器下一帧定位到该行。
        let view = if self.is_editing_page() {
            self.rich_editor
                .editor
                .as_ref()
                .zip(self.rich_editor.laid.as_ref())
                .map(|(editor, laid)| (&editor.doc, laid))
        } else if self.translation_on {
            self.translate_base.last_layout().and_then(|laid| {
                self.translation_projection
                    .as_ref()
                    .or_else(|| self.rich_editor.editor.as_ref().map(|editor| &editor.doc))
                    .map(|doc| (doc, laid))
            })
        } else {
            self.rich_editor
                .editor
                .as_ref()
                .zip(self.base_reading.last_layout())
                .map(|(editor, laid)| (&editor.doc, laid))
        };
        let byte = view.and_then(|(doc, laid)| {
            self.viewport
                .anchor
                .and_then(|anchor| crate::workspace::scroll_sync::anchor_to_byte(doc, laid, anchor))
        });
        if let Some(byte) = byte {
            self.scroll_sync_anchor = crate::workspace::scroll_sync::ScrollSyncAnchor::at(byte);
            self.source_scroll_byte = Some((byte.max(0.0) as usize).min(self.text.text().len()));
        }
    }

    /// 离开编辑页（锁定回阅读 / 切到源码或分栏）前：把当前编辑内容立即投影到原文与
    /// 阅读模型，阅读页/分栏看到的是当前编辑结果，不等 200ms 防抖或后台解析；
    /// 后台解析随后补齐大纲/脚注/译文单元（完成后唤醒下一帧收割）。
    pub(crate) fn flush_rich_to_reading(&mut self) {
        self.commit_editor_edits();
        if self.rich_editor.editor.is_none() {
            return;
        }
        if self.text.text() != self.source {
            self.source = self.text.text().to_owned();
            self.source_counts = crate::workspace::status_bar::counts(&self.source);
            self.message = None;
            self.reparse_units();
        }
    }

    /// 顶栏锁按钮：锁住阅读 ↔ 解锁编辑页；翻译进行中禁止解锁并提示；
    /// 源码/分栏下点击切回预览并锁住。
    pub(crate) fn toggle_lock(&mut self) {
        match self.layout {
            Layout::Preview if !self.page_locked => {
                self.page_locked = true;
                self.rich_editor.clear_pending();
                // 回阅读页沿用编辑页滚动锚点（同一活文档与几何，只换叠加层）。
                self.flush_rich_to_reading();
                self.viewport.keep_anchor();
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
                // 编辑页从阅读位置进入，不跳回文首；按视口顶内容锚点恢复。
                self.viewport.keep_anchor();
                if let Err(error) = self.ensure_derived_doc() {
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
        self.viewport.reset();
        if let Err(error) = self.ensure_derived_doc() {
            self.page_locked = true;
            self.message = Some(t!("richtext-parse-failed", error = error).to_string());
        } else {
            self.rich_editor.refocus = true;
        }
    }

    /// 确保派生编辑文档与唯一文本真源 `TextDoc` 一致：首次解锁导入；外部改写过则重导入。
    /// 长文档改在后台线程导入（`pending` 有值期间 UI 画骨架，`poll_session` 收割）。
    pub(crate) fn ensure_derived_doc(&mut self) -> Result<(), String> {
        let source = self.text.text();
        let synced = self.rich_editor.editor.is_some() && self.rich_editor.synced_text == source;
        if synced {
            return Ok(());
        }
        if self.rich_editor.pending.is_some() {
            return Ok(());
        }
        if source.len() >= ASYNC_SESSION_MIN_BYTES {
            let text = source.to_owned();
            let waker = self.ui_waker.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            self.rich_editor.pending = Some((text.clone(), rx));
            std::thread::spawn(move || {
                let result = EditPlanner::from_markdown(&text).map_err(|error| error.to_string());
                let _ = tx.send(result);
                if let Some(waker) = waker {
                    waker.wake();
                }
            });
            return Ok(());
        }
        let editor =
            EditPlanner::from_markdown(self.text.text()).map_err(|error| error.to_string())?;
        self.rich_editor.editor = Some(editor);
        self.rich_editor.synced_text = self.text.text().to_owned();
        self.rich_editor.live_prefix = false;
        self.rich_editor.rebuild_aria_value();
        self.rich_editor.focus_reset();
        Ok(())
    }

    /// 把正文规划器产出的 `TextEdit` 队列落到唯一文本真源 `TextDoc`（一次规划一步撤销），
    /// 并把选区与派生模型对齐全量状态（`EditPlanner` 已用同一编辑重解析派生 `RichDoc`）。
    pub(crate) fn commit_editor_edits(&mut self) {
        let edits = self
            .rich_editor
            .editor
            .as_mut()
            .map(EditPlanner::take_pending_edits)
            .unwrap_or_default();
        let mut changed = false;
        for edit in edits {
            let range = edit.range.clone();
            let inserted = edit.insert.len();
            if self.text.apply(edit) {
                self.display.shift_edits(range, inserted);
                changed = true;
            }
        }
        if changed {
            self.rich_editor.synced_text = self.text.text().to_owned();
            self.rich_editor.rebuild_aria_value();
            self.sync_editor_snapshot();
            // 防抖代次信号(审计 27·14):投影变了,翻译防抖需要重新比对。
            self.editor_mutated = true;
        }
        if let Some(selection) = self
            .rich_editor
            .editor
            .as_ref()
            .map(|editor| editor.selection)
        {
            self.text.set_selection(selection);
        }
        self.retain_expanded_block();
    }

    /// 正文撤销/重做：唯一历史在 `TextDoc`；撤销后平移固定标记并从新源重建派生文档。
    pub(crate) fn history_step(&mut self, redo: bool) -> bool {
        let before = self.text.text().to_owned();
        let done = if redo {
            self.text.redo()
        } else {
            self.text.undo()
        };
        if done.is_none() {
            return false;
        }
        self.shift_pins_after(&before);
        self.rebuild_derived_doc();
        true
    }

    /// 以当前 `TextDoc` 为唯一真源重建派生 `RichDoc`（撤销/重做、源码卡/源码页编辑共用）。
    pub(crate) fn rebuild_derived_doc(&mut self) {
        let text = self.text.text().to_owned();
        let selection = self.text.selection();
        let Some(previous) = self
            .rich_editor
            .editor
            .as_ref()
            .map(|editor| editor.doc.clone())
        else {
            return;
        };
        let (start, old_end, new_end) = aimio_editor::diff_bounds(&previous.source, &text);
        let plan = aimio_markdown::document::plan_reparse(
            &previous,
            start..old_end,
            &text[start..new_end],
        );
        let Ok(doc) = aimio_markdown::document::reparse_blocks(&previous, &text, &plan) else {
            return;
        };
        if let Some(editor) = self.rich_editor.editor.as_mut() {
            editor.adopt_doc(doc, selection);
            editor.clear_pending();
        }
        self.rich_editor.synced_text = text;
        self.rich_editor.rebuild_aria_value();
        self.sync_editor_snapshot();
        self.editor_mutated = true;
        self.retain_expanded_block();
    }
}
