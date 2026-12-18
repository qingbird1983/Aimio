//! 编辑器选区命令(Q-070):加粗 / 行内代码 / 链接。
//!
//! 包裹类命令统一走「读当帧选区 → 纯函数算方案 → `replace_text` 替换 → `select_text`
//! 恢复选区」(与 cpui 官方 doctest 的加粗示例同一流程;每次替换是独立撤销步,
//! Ctrl+Z 可退)。操作范围与落点都由 [`wrap_plan`] / [`link_plan`] 纯函数算出,
//! 单测不经 UI。
//!
//! 翻译选区(直调 provider,不走块缓存)随 M3 翻译闭环落位。

use aimio_i18n::t;
use std::ops::Range;

use cpui::Ui;

use crate::app::App;
use crate::editor::model::Join;

/// 选区翻译事件:(发起时的选区尾, 发起时的内容快照, 译文或失败原因)。
/// 快照整体比对而非只比长度——等长编辑也会让偏移失效(审计 18·4)。
pub(crate) type SelectionPayload = (usize, String, Result<String, String>);
pub(crate) type SelectionReceiver = std::sync::mpsc::Receiver<SelectionPayload>;

/// 选区的包裹方案:返回 (操作字节范围, 替换文本, 操作后的选区)。
///
/// 选区紧贴一对相同标记时视为已包裹 → 解包裹;空选区 → 插入成对标记、光标落中间;
/// 否则包裹选区。选区自身含标记时不做嵌套剥离,撤销即可退出。
pub(crate) fn wrap_plan(
    value: &str,
    selection: Range<usize>,
    marker: &str,
) -> (Range<usize>, String, Range<usize>) {
    let width = marker.len();
    if selection.start >= width
        && value.get(selection.start - width..selection.start) == Some(marker)
        && value.get(selection.end..selection.end + width) == Some(marker)
    {
        let inner = selection.clone();
        let range = selection.start - width..selection.end + width;
        let text = value.get(inner.clone()).unwrap_or_default().to_owned();
        return (range, text, inner);
    }
    if selection.is_empty() {
        let at = selection.start;
        let text = format!("{marker}{marker}");
        return (at..at, text, at + width..at + width);
    }
    let inner = value.get(selection.clone()).unwrap_or_default().to_owned();
    let text = format!("{marker}{inner}{marker}");
    let shifted = selection.start + width..selection.end + width;
    (selection, text, shifted)
}

/// 链接方案:选区包成 `[文本]()`,光标落 `)` 前等输入 URL(空选区落 `[]` 内)。
pub(crate) fn link_plan(
    value: &str,
    selection: Range<usize>,
) -> (Range<usize>, String, Range<usize>) {
    let inner = value.get(selection.clone()).unwrap_or_default().to_owned();
    let text = format!("[{inner}]()");
    let cursor = if inner.is_empty() {
        selection.start + 1
    } else {
        selection.start + inner.len() + 3
    };
    (selection, text, cursor..cursor)
}

impl App {
    /// 选区命令的前提:自研源码编辑器本帧可见且聚焦，且不在翻译只读冻结期。
    fn editor_target(&self) -> Option<Range<usize>> {
        (self.source_editor.focused && !self.running && !self.source_editor.readonly)
            .then(|| self.source_editor.cursor.selection())
    }

    /// 加粗 / 行内代码:按标记包裹或解包裹当前选区。
    pub(crate) fn toggle_selection_wrap(&mut self, marker: &'static str) {
        let Some(selection) = self.editor_target() else {
            return;
        };
        let (range, text, restored) = wrap_plan(&self.editor, selection, marker);
        self.editor_replace(range, &text, Join::Never);
        self.source_editor.select(restored);
    }

    /// 链接:把当前选区包成 `[文本]()`,光标落括号内等输入 URL。
    pub(crate) fn insert_selection_link(&mut self) {
        let Some(selection) = self.editor_target() else {
            return;
        };
        let (range, text, restored) = link_plan(&self.editor, selection);
        self.editor_replace(range, &text, Join::Never);
        self.source_editor.select(restored);
    }

    /// 翻译选区:选中文本直调 provider,译文插到选区之后(原文保留;原版 `translate_selection`)。
    ///
    /// 独立于全文批次:不冻结编辑器、不写块缓存;同一时刻只跑一个选区翻译。
    pub(crate) fn translate_selection(&mut self, ui: &mut Ui<'_>) {
        if self.running || self.selection_rx.is_some() || !self.source_editor.focused {
            return;
        }
        let selection = self.source_editor.cursor.selection();
        let text = self
            .editor
            .get(selection.clone())
            .unwrap_or_default()
            .to_owned();
        if text.trim().is_empty() {
            self.message = Some(t!("settings-translate-selection-empty").to_string());
            return;
        }
        let Some(provider) = self.provider.clone() else {
            self.message = Some(t!("commands-translate-needs-provider").to_string());
            return;
        };
        let tail = selection.end;
        // 发起时的内容快照（审计 18·4）：落地时整体比对不等就丢弃——只比长度挡不住
        // 「删一处又加一处」的等长编辑，译文会按旧偏移插进无关位置、保存后写坏原文。
        let content_snapshot = self.editor.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.selection_rx = Some(rx);
        let waker = ui.waker();
        std::thread::spawn(move || {
            let request = aimio_translate::TranslationRequest::to_chinese(text);
            let cancel = aimio_translate::CancelToken::new();
            let result = provider
                .translate(&request, &cancel, &mut |_| {})
                .map_err(|error| crate::i18n::provider_error(&error));
            let _ = tx.send((tail, content_snapshot, result));
            waker.wake();
        });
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
                return;
            }
        };
        self.selection_rx = None;
        match result {
            Ok(translation) => {
                // 等待期间文档编辑过(含等长编辑)或全文翻译进入只读冻结:丢弃(静默;原文未被触碰)。
                if self.editor != content_snapshot || self.running {
                    return;
                }
                let at = if self.editor.is_char_boundary(tail) {
                    tail
                } else {
                    self.editor.len()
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

    fn plan(
        value: &str,
        selection: Range<usize>,
        marker: &str,
    ) -> (Range<usize>, String, Range<usize>) {
        wrap_plan(value, selection, marker)
    }

    #[test]
    fn bold_wraps_selection_and_keeps_it_selected() {
        let value = "ab cd ef";
        let (range, text, selected) = plan(value, 3..5, "**");
        assert_eq!(range, 3..5);
        assert_eq!(text, "**cd**");
        assert_eq!(selected, 5..7);
    }

    #[test]
    fn bold_unwraps_when_selection_sits_inside_markers() {
        let value = "a **cd** e";
        // 选区 = "cd"(字节 4..6),前后都是 `**`。
        let (range, text, selected) = plan(value, 4..6, "**");
        assert_eq!(range, 2..8);
        assert_eq!(text, "cd");
        assert_eq!(selected, 4..6);
    }

    #[test]
    fn empty_selection_inserts_a_marker_pair_with_cursor_inside() {
        let value = "ab";
        let (range, text, selected) = plan(value, 1..1, "`");
        assert_eq!(range, 1..1);
        assert_eq!(text, "``");
        assert_eq!(selected, 2..2);
    }

    #[test]
    fn link_wraps_selection_and_parks_cursor_for_the_url() {
        let value = "文字";
        let len = value.len();
        let (range, text, cursor) = link_plan(value, 0..len);
        assert_eq!(range, 0..len);
        assert_eq!(text, "[文字]()");
        assert_eq!(cursor, len + 3..len + 3);
    }

    #[test]
    fn link_on_empty_selection_puts_cursor_inside_brackets() {
        let (range, text, cursor) = link_plan("", 0..0);
        assert_eq!(range, 0..0);
        assert_eq!(text, "[]()");
        assert_eq!(cursor, 1..1);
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
        app.editor = "Hello".to_owned();
        app.saved_text = String::new();
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        tx.send((5, "Hello".to_owned(), Ok("你好".to_owned())))
            .expect("send");
        app.poll_selection();
        assert_eq!(app.editor, "Hello\n\n你好");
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
        app.editor = "Hello, brave new world".to_owned();
        app.saved_text = "Hello".to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        tx.send((5, "Hello".to_owned(), Ok("你好".to_owned())))
            .expect("send");
        app.poll_selection();
        assert_eq!(
            app.editor, "Hello, brave new world",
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
        app.editor = "Hello".to_owned();
        app.saved_text = "Hello".to_owned();
        app.source_editor.select(0..5);
        // 没有可见焦点（如切到预览/主页残留焦点）：写命令不生效。
        app.source_editor.focused = false;
        app.toggle_selection_wrap("**");
        app.insert_selection_link();
        assert_eq!(app.editor, "Hello");

        // 翻译只读冻结期：即使有焦点也不能改文档。
        app.source_editor.focused = true;
        app.running = true;
        app.source_editor.readonly = true;
        app.toggle_selection_wrap("**");
        app.insert_selection_link();
        assert_eq!(app.editor, "Hello");
        assert!(!app.dirty);

        app.running = false;
        app.source_editor.readonly = false;
        app.toggle_selection_wrap("**");
        assert_eq!(app.editor, "**Hello**");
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
        app.editor = "Hello".to_owned();
        app.saved_text = "Hello".to_owned();
        app.running = true;
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        tx.send((5, "Hello".to_owned(), Ok("你好".to_owned())))
            .expect("send");
        app.poll_selection();
        assert_eq!(
            app.editor, "Hello",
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
        app.editor = "Hello".to_owned();
        app.saved_text = "Hello".to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        app.selection_rx = Some(rx);
        // 快照与现 editor 字节数相同(5 == 5),内容不同:旧守卫放行、新守卫丢弃。
        tx.send((5, "01234".to_owned(), Ok("!!".to_owned())))
            .expect("send");
        app.poll_selection();
        assert_eq!(app.editor, "Hello", "equal-length edits must still drop");
        assert!(!app.dirty);
        assert!(app.selection_rx.is_none());
    }
}
