//! 源码编辑器共享编辑命令（Q-161 P5）：键盘路径（`view/input.rs`）与右键菜单共用同一实现。
//!
//! [`EditorCommand::available`] 集中门控（运行中/只读、选区、撤销/重做栈、翻译 inflight），
//! [`App::run_editor_command`] 集中执行（写剪贴板、剪贴板粘贴、替换、撤销/重做、包裹/链接/翻译）。
//! 全局快捷键的包装（`editor_commands.rs`）仍先检查编辑器聚焦再委托到本层；菜单路径不依赖
//! 编辑器是否失焦（菜单行聚焦导致编辑器失焦时命令仍可执行）。

use aimio_markdown::document::SourceSelection;
use cpui::Ui;

use crate::app::App;
use crate::editor::editor_commands::{link_plan, wrap_plan};
use crate::editor::model::Join;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditorCommand {
    Cut,
    Copy,
    Paste,
    SelectAll,
    Undo,
    Redo,
    Bold,
    Code,
    Link,
    Translate,
}

impl EditorCommand {
    /// 命令当前是否可用（菜单禁用态 + 键盘执行门控共用）。
    pub(crate) fn available(self, app: &App) -> bool {
        let editable = !app.running && !app.source_editor.readonly;
        let selection = app.text.selection().range();
        let has_selection = !selection.is_empty();
        match self {
            Self::Cut => editable && has_selection,
            Self::Copy => has_selection,
            Self::Paste => editable,
            Self::SelectAll => true,
            Self::Undo => editable && app.text.can_undo(),
            Self::Redo => editable && app.text.can_redo(),
            Self::Bold | Self::Code | Self::Link => editable,
            Self::Translate => {
                editable
                    && has_selection
                    && app
                        .text
                        .text()
                        .get(selection)
                        .is_some_and(|text| !text.trim().is_empty())
                    && app.selection_rx.is_none()
            }
        }
    }
}

impl App {
    /// 执行一条编辑命令；`pasted` 为 IME/键盘已提交的粘贴文本（菜单粘贴传 `None` 读剪贴板）。
    /// 返回是否实际执行。
    pub(crate) fn run_editor_command(
        &mut self,
        ui: &mut Ui<'_>,
        command: EditorCommand,
        pasted: Option<&str>,
    ) -> bool {
        if !command.available(self) {
            return false;
        }
        let selection = self.text.selection().range();
        let handled = match command {
            EditorCommand::Cut => {
                let Some(text) = self.text.text().get(selection.clone()).map(str::to_owned) else {
                    return false;
                };
                if self.editor_replace(selection, "", Join::Never) {
                    ui.copy_text(text);
                    true
                } else {
                    false
                }
            }
            EditorCommand::Copy => {
                let Some(text) = self.text.text().get(selection).map(str::to_owned) else {
                    return false;
                };
                if text.is_empty() {
                    false
                } else {
                    ui.copy_text(text);
                    true
                }
            }
            EditorCommand::Paste => {
                let raw = match pasted {
                    Some(text) => text.to_owned(),
                    None => crate::ui::clipboard_text(ui).unwrap_or_default(),
                };
                self.paste_text(&raw)
            }
            EditorCommand::SelectAll => {
                let len = self.text.text().len();
                self.text.set_selection(SourceSelection::new(0, len));
                true
            }
            EditorCommand::Undo => {
                let before = self.text.text().to_owned();
                match self.text.undo() {
                    Some(_) => {
                        self.shift_pins_after(&before);
                        self.source_editor.preferred_x = None;
                        true
                    }
                    None => false,
                }
            }
            EditorCommand::Redo => {
                let before = self.text.text().to_owned();
                match self.text.redo() {
                    Some(_) => {
                        self.shift_pins_after(&before);
                        self.source_editor.preferred_x = None;
                        true
                    }
                    None => false,
                }
            }
            EditorCommand::Bold => self.wrap_selection("**"),
            EditorCommand::Code => self.wrap_selection("`"),
            EditorCommand::Link => self.link_selection(),
            EditorCommand::Translate => {
                self.start_selection_translation(ui);
                true
            }
        };
        if handled {
            self.sync_editor_snapshot();
        }
        handled
    }

    /// 粘贴文本（统一换行并沿用文件换行风格；替换选区或插入光标处）。命令层与键盘 IME 粘贴共用。
    pub(crate) fn paste_text(&mut self, raw: &str) -> bool {
        if raw.is_empty() {
            return false;
        }
        let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
        let newline = aimio_editor::preferred_newline(self.text.text());
        let text = if newline == "\n" {
            normalized
        } else {
            normalized.replace('\n', newline)
        };
        self.editor_cursor_replace(&text, Join::Never)
    }

    /// 用 `with` 替换光标处选区（或插入到光标）。
    fn editor_cursor_replace(&mut self, with: &str, join: Join) -> bool {
        let range = self.text.selection().range();
        self.editor_replace(range, with, join)
    }

    /// 选区包裹/解包（加粗 `**`、行内代码 `` ` ``），恢复选区。
    pub(crate) fn wrap_selection(&mut self, marker: &'static str) -> bool {
        let selection = self.text.selection().range();
        let (range, text, restored) = wrap_plan(self.text.text(), selection, marker);
        let changed = self.editor_replace(range, &text, Join::Never);
        self.text
            .set_selection(SourceSelection::new(restored.start, restored.end));
        changed
    }

    /// 选区转 `[文本]()` 并停在 URL 位置。
    pub(crate) fn link_selection(&mut self) -> bool {
        let selection = self.text.selection().range();
        let (range, text, restored) = link_plan(self.text.text(), selection);
        let changed = self.editor_replace(range, &text, Join::Never);
        self.text
            .set_selection(SourceSelection::new(restored.start, restored.end));
        changed
    }

    /// 启动选区翻译后台任务（`poll_selection` 每帧收割并插入译文）。
    fn start_selection_translation(&mut self, ui: &mut Ui<'_>) {
        if self.running || self.selection_rx.is_some() {
            return;
        }
        let selection = self.text.selection().range();
        let text = self
            .text
            .text()
            .get(selection.clone())
            .unwrap_or_default()
            .to_owned();
        if text.trim().is_empty() {
            self.message = Some(aimio_i18n::t!("settings-translate-selection-empty").to_string());
            return;
        }
        let Some(provider) = self.provider.clone() else {
            self.message = Some(aimio_i18n::t!("commands-translate-needs-provider").to_string());
            return;
        };
        let tail = selection.end;
        // 翻译期间内容快照：回流时只有原文未变才插入，避免长编辑后按旧偏移错位。
        let content_snapshot = self.text.text().to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        self.selection_rx = Some(rx);
        // 取消句柄挂 App（审计 43·28）：在途任务有可追踪的状态句柄，不再只等超时。
        let cancel = aimio_translate::CancelToken::new();
        self.selection_cancel = Some(cancel.clone());
        // 在途反馈（审计 43·28）：原来点完没有任何提示，用户不知道在途。
        self.message = Some(aimio_i18n::t!("settings-translate-selection-running").to_string());
        let waker = ui.waker();
        std::thread::spawn(move || {
            let request = aimio_translate::TranslationRequest::to_chinese(text);
            let result = provider
                .translate(&request, &cancel, &mut |_| {})
                .map_err(|error| crate::i18n::provider_error(&error));
            let _ = tx.send((tail, content_snapshot, result));
            waker.wake();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::EditorCommand::*;
    use aimio_markdown::document::SourceSelection;

    fn app_with(text: &str) -> crate::app::App {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.set_source_text(text);
        app.saved_text = text.to_owned();
        app.sync_editor_snapshot();
        app
    }

    #[test]
    fn availability_tracks_selection_history_and_readonly() {
        let mut app = app_with("hello");
        app.text.set_selection(SourceSelection::new(0, 5));
        assert!(Copy.available(&app));
        assert!(Cut.available(&app));
        assert!(Paste.available(&app));
        assert!(SelectAll.available(&app));
        assert!(Bold.available(&app) && Code.available(&app) && Link.available(&app));
        assert!(!Undo.available(&app) && !Redo.available(&app));
        assert!(
            Translate.available(&app),
            "no provider is reported at run time"
        );

        // No selection: copy/cut/translate are disabled; wrap commands remain available.
        app.text.set_selection(SourceSelection::caret(2));
        assert!(!Copy.available(&app));
        assert!(!Cut.available(&app));
        assert!(!Translate.available(&app));
        assert!(Bold.available(&app));

        // Readonly/running: only Copy (and SelectAll) remain available.
        app.text.set_selection(SourceSelection::new(0, 5));
        app.running = true;
        app.source_editor.readonly = true;
        assert!(Copy.available(&app));
        assert!(SelectAll.available(&app));
        for cmd in [Cut, Paste, Undo, Redo, Bold, Code, Link, Translate] {
            assert!(
                !cmd.available(&app),
                "{cmd:?} must be disabled while running"
            );
        }
    }

    #[test]
    fn paste_text_replaces_selection_and_normalizes_newlines() {
        let mut app = app_with("hello world");
        app.text.set_selection(SourceSelection::new(6, 11));
        assert!(app.paste_text("there\r\nfriend"));
        assert_eq!(app.text.text(), "hello there\nfriend");
        assert_eq!(app.text.selection().range(), 18..18);
        assert!(app.dirty);
        assert!(!app.paste_text(""));
    }

    #[test]
    fn undo_and_redo_shift_marker_pins() {
        let mut app = app_with("Body\n");
        app.display.marker_pins = std::iter::once(2..4).collect();
        assert!(app.editor_replace(0..0, "XX", crate::editor::model::Join::Typing));
        assert_eq!(app.display.marker_pins, vec![4..6]);
        let before = app.text.text().to_owned();
        assert!(app.text.undo().is_some());
        app.shift_pins_after(&before);
        assert_eq!(app.display.marker_pins, vec![2..4]);
        let before = app.text.text().to_owned();
        assert!(app.text.redo().is_some());
        app.shift_pins_after(&before);
        assert_eq!(app.display.marker_pins, vec![4..6]);
    }

    #[test]
    fn batch_replace_and_multiline_indent_shift_pins_with_cumulative_offsets() {
        use aimio_markdown::document::EditKind;
        let mut app = app_with("0123456789X0123456789Y");
        app.display.marker_pins = vec![0..2, 15..17, 21..22];
        assert!(app.editor_replace_batch(
            vec![(10..11, String::new()), (21..22, String::new())],
            SourceSelection::caret(0),
            EditKind::ReplaceAll,
        ));
        assert_eq!(app.text.text(), "01234567890123456789");
        assert_eq!(
            app.display.marker_pins,
            vec![0..2, 14..16],
            "pin inside the second deleted match is dropped after the first delta"
        );

        let mut app = app_with("a\nb\nc\n");
        app.text.set_selection(SourceSelection::new(0, 6));
        app.display.marker_pins = vec![0..1, 4..5];
        assert!(app.indent_source(false));
        assert_eq!(app.text.text(), "    a\n    b\n    c\n");
        assert_eq!(
            app.display.marker_pins,
            vec![4..5, 16..17],
            "pins follow their text through every inserted indent"
        );
    }

    #[test]
    fn wrap_and_link_commands_edit_and_keep_selection() {
        let mut app = app_with("ab cd");
        app.text.set_selection(SourceSelection::new(3, 5));
        assert!(app.wrap_selection("**"));
        assert_eq!(app.text.text(), "ab **cd**");
        assert_eq!(app.text.selection().range(), 5..7);
        assert!(app.wrap_selection("**"));
        assert_eq!(app.text.text(), "ab cd");
        app.text.set_selection(SourceSelection::new(0, 2));
        assert!(app.link_selection());
        assert_eq!(app.text.text(), "[ab]() cd");
        assert_eq!(app.text.selection().range(), 5..5);
    }
}
