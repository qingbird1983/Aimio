//! 编辑器选区命令(Q-070):加粗 / 行内代码 / 链接。
//!
//! 包裹类命令统一走「读当帧选区 → 纯函数算方案 → `replace_text` 替换 → `select_text`
//! 恢复选区」(与 cpui 官方 doctest 的加粗示例同一流程;每次替换是独立撤销步,
//! Ctrl+Z 可退)。操作范围与落点都由 [`wrap_plan`] / [`link_plan`] 纯函数算出,
//! 单测不经 UI。
//!
//! 翻译选区(直调 provider,不走块缓存)随 M3 翻译闭环落位。

use aimio_i18n::t;

use cpui::Ui;

use crate::app::App;
use crate::editor::model::Join;

pub(crate) use aimio_editor::{SelectionReceiver, link_plan, wrap_plan};

impl App {
    /// 全局快捷键包装的前提：源码编辑器聚焦且可写（菜单/键盘路径走共享命令层，不依赖此门控）。
    fn editor_editable_focused(&self) -> bool {
        self.source_editor.focused && !self.running && !self.source_editor.readonly
    }

    /// 加粗 / 行内代码（全局快捷键入口）：按标记包裹或解包裹当前选区。
    pub(crate) fn toggle_selection_wrap(&mut self, marker: &'static str) {
        if !self.editor_editable_focused() {
            return;
        }
        self.wrap_selection(marker);
    }

    /// 插入链接（全局快捷键入口）：把当前选区包成 `[文本]()`。
    pub(crate) fn insert_selection_link(&mut self) {
        if !self.editor_editable_focused() {
            return;
        }
        self.link_selection();
    }

    /// 翻译选区（全局快捷键入口）：仅编辑器聚焦时触发；执行与门控在共享命令层。
    pub(crate) fn translate_selection(&mut self, ui: &mut Ui<'_>) {
        if !self.source_editor.focused || self.running {
            return;
        }
        self.run_editor_command(ui, crate::editor::commands::EditorCommand::Translate, None);
    }

    /// 每帧收割选区译文:插入到发起时的选区尾(文档变过则丢弃,见 `translate_selection`)。
    pub(crate) fn poll_selection(&mut self) {
        let Some(rx) = self.selection_rx.as_ref() else {
            return;
        };
        let (tail, content_snapshot, result) = match rx.try_recv() {
            Ok(value) => value,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.selection_rx = None;
                self.selection_cancel = None;
                return;
            }
        };
        self.selection_rx = None;
        self.selection_cancel = None;
        match result {
            Ok(translation) => {
                // 等待期间文档编辑过(含等长编辑)、全文翻译进入只读冻结，或已进入解锁编辑页
                // （编辑态禁止后台绕过富模型事务直接改投影）则丢弃(静默;原文未被触碰)。
                if self.text.text() != content_snapshot
                    || self.running
                    || (self.layout == crate::app::Layout::Preview && !self.page_locked)
                {
                    return;
                }
                let at = if self.text.text().is_char_boundary(tail) {
                    tail
                } else {
                    self.text.text().len()
                };
                self.editor_replace(at..at, &format!("\n\n{translation}"), Join::Never);
                self.message = Some(t!("settings-translate-selection-done").to_string());
            }
            Err(error) => self.message = Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Range;

    fn plan(
        value: &str,
        selection: Range<usize>,
        marker: &str,
    ) -> (Range<usize>, String, Range<usize>) {
        wrap_plan(value, selection, marker)
    }

    #[test]
    fn selection_translation_appends_after_the_selection_tail() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.set_source_text("Hello");
        app.saved_text = String::new();
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        tx.send((5, "Hello".to_owned(), Ok("你好".to_owned())))
            .expect("send");
        app.poll_selection();
        assert_eq!(app.text.text(), "Hello\n\n你好");
        assert!(app.dirty);
        assert!(app.selection_rx.is_none());
    }

    #[test]
    fn stale_selection_translation_is_dropped_when_the_document_changed() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        // 发起时快照是 "Hello";落地时文档已编辑变长:旧偏移不可信,整体丢弃。
        app.set_source_text("Hello, brave new world");
        app.saved_text = "Hello".to_owned();
        app.dirty = false;
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        tx.send((5, "Hello".to_owned(), Ok("你好".to_owned())))
            .expect("send");
        app.poll_selection();
        assert_eq!(
            app.text.text(),
            "Hello, brave new world",
            "stale result must not land"
        );
        assert!(
            !app.dirty,
            "dropping a stale result must not mark the document dirty"
        );
        assert!(app.selection_rx.is_none());
    }

    #[test]
    fn switching_document_drops_an_inflight_selection_translation() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        let dir = std::env::temp_dir().join(format!(
            "aimio-selection-switch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("other.md");
        std::fs::write(&path, "# Other\n").expect("write doc");
        // 模拟发起:通道挂上、sender 留在线程侧(未 finish)。
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        let _keep_tx_alive = tx;

        app.switch_to(path);

        assert!(
            app.selection_rx.is_none(),
            "an inflight selection translation must not survive a document switch"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn clearing_the_document_drops_an_inflight_selection_translation() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        let _keep_tx_alive = tx;

        app.clear_document();

        assert!(
            app.selection_rx.is_none(),
            "an inflight selection translation must not survive clear_document"
        );
    }

    #[test]
    fn write_commands_require_visible_focus_and_are_blocked_while_running() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.set_source_text("Hello");
        app.saved_text = "Hello".to_owned();
        app.sync_editor_snapshot();
        app.text
            .set_selection(aimio_markdown::document::SourceSelection::new(0, 5));
        // 没有可见焦点（如切到预览/主页残留焦点）：写命令不生效。
        app.source_editor.focused = false;
        app.toggle_selection_wrap("**");
        app.insert_selection_link();
        assert_eq!(app.text.text(), "Hello");

        // 翻译只读冻结期：即使有焦点也不能改文档。
        app.source_editor.focused = true;
        app.running = true;
        app.source_editor.readonly = true;
        app.toggle_selection_wrap("**");
        app.insert_selection_link();
        assert_eq!(app.text.text(), "Hello");
        assert!(!app.dirty);

        app.running = false;
        app.source_editor.readonly = false;
        app.toggle_selection_wrap("**");
        assert_eq!(app.text.text(), "**Hello**");
    }

    #[test]
    fn selection_translation_is_dropped_when_full_translation_starts() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.set_source_text("Hello");
        app.saved_text = "Hello".to_owned();
        app.sync_editor_snapshot();
        app.running = true;
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        tx.send((5, "Hello".to_owned(), Ok("你好".to_owned())))
            .expect("send");
        app.poll_selection();
        assert_eq!(
            app.text.text(),
            "Hello",
            "readonly freeze must drop in-flight insert"
        );
        assert!(!app.dirty);
        assert!(app.selection_rx.is_none());
    }

    #[test]
    fn non_marker_neighbors_are_not_treated_as_wrappers() {
        let value = "a `cd` e";
        // 单反引号包裹的选区再按 `**` 包裹:不是解包裹,是加粗。
        let (_, text, _) = plan(value, 3..5, "**");
        assert_eq!(text, "**cd**");
    }

    /// 等长编辑也要丢弃:旧守卫只比字节数,「删一处又补一处」会让译文插进
    /// 无关位置、保存后写坏原文(审计 18·4)。
    #[test]
    fn equal_length_edits_still_drop_a_stale_selection() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.set_source_text("Hello");
        app.saved_text = "Hello".to_owned();
        app.sync_editor_snapshot();
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        // 快照与现 editor 字节数相同(5 == 5),内容不同:旧守卫放行、新守卫丢弃。
        tx.send((5, "01234".to_owned(), Ok("!!".to_owned())))
            .expect("send");
        app.poll_selection();
        assert_eq!(
            app.text.text(),
            "Hello",
            "equal-length edits must still drop"
        );
        assert!(!app.dirty);
        assert!(app.selection_rx.is_none());
    }
}
