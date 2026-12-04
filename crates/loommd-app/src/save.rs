//! 保存：把编辑器内容写回原文件、判定未保存改动、关闭前确认。
//!
//! 保存是所有者显式动作，也是唯一会写原文的路径——翻译与导出只产出派生文件
//! （见 roadmap §4 决策日志）。

use std::path::{Path, PathBuf};

use gpui_kit::actions;
use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::DialogFooter,
};
use gpui_kit::gpui::{Context, ParentElement as _, WeakEntity, Window};
use loommd_i18n::{Text, fill, tr};

use crate::app::App;
use crate::boot::Document;

actions!([Save]);

/// 把 `text` 写回 `path`。
pub(crate) fn write_document(path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(path, text)
}

impl App {
    /// 保存目标：只有成功读入的文档才有——读取失败时保存等于用空内容覆盖原文件。
    pub(crate) fn save_target(&self) -> Option<PathBuf> {
        match (&self.document, &self.document_path) {
            (Document::Loaded { .. }, Some(path)) => Some(path.clone()),
            _ => None,
        }
    }

    /// 保存：把编辑器当前内容写回原文件，成功返回 `true`。
    pub(crate) fn save(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(path) = self.save_target() else {
            return false;
        };
        // 取编辑器当前值而不是 `source`：预览同步有 200ms 防抖，用 `source` 会丢掉最后的输入。
        let text = self.editor_state.read(cx).value().to_string();
        self.apply_source(text.clone(), cx);

        let locale = self.locale;
        match write_document(&path, &text) {
            Ok(()) => {
                self.saved_text = text;
                self.dirty = false;
                self.message = Some(tr(locale, Text::Saved).to_owned());
                cx.notify();
                true
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(locale, Text::SaveFailed),
                    &[("error", &error.to_string())],
                ));
                cx.notify();
                false
            }
        }
    }
}

/// 关闭前确认：有未保存改动时给出「保存 / 不保存 / 取消」。
///
/// 调用方（`on_window_should_close`）返回 `false` 拦下关闭，由这里决定去留。
pub(crate) fn confirm_close(app: &WeakEntity<App>, window: &mut Window, cx: &mut gpui_kit::App) {
    let Some(entity) = app.upgrade() else {
        return;
    };
    let (locale, name) = {
        let this = entity.read(cx);
        (this.locale, this.document_name())
    };
    let app = app.clone();

    window.open_alert_dialog(cx, move |alert, _, _| {
        let app = app.clone();
        alert
            .title(tr(locale, Text::UnsavedTitle))
            .description(fill(
                tr(locale, Text::UnsavedDescription),
                &[("name", &name)],
            ))
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("unsaved-cancel")
                            .ghost()
                            .label(tr(locale, Text::UnsavedCancel))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("unsaved-discard")
                            .danger()
                            .label(tr(locale, Text::UnsavedDiscard))
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                                window.remove_window();
                            }),
                    )
                    .child(
                        Button::new("unsaved-save")
                            .primary()
                            .label(tr(locale, Text::Save))
                            .on_click(move |_, window, cx| {
                                let saved =
                                    app.update(cx, |this, cx| this.save(cx)).unwrap_or(false);
                                window.close_dialog(cx);
                                if saved {
                                    window.remove_window();
                                }
                            }),
                    ),
            )
    });
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "loommd-app-save-{}-{name}-{nanos}.md",
            std::process::id()
        ))
    }

    #[test]
    fn writes_exact_bytes_including_crlf() {
        let path = temp_path("roundtrip");
        std::fs::write(&path, "old\r\n").expect("seed");
        write_document(&path, "new\r\nline\n").expect("write");
        assert_eq!(std::fs::read(&path).expect("read"), b"new\r\nline\n");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn reports_error_when_target_cannot_be_opened() {
        let path = temp_path("missing-dir").join("doc.md");
        assert!(write_document(&path, "text").is_err());
    }
}
