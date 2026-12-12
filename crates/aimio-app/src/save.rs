//! 保存：把编辑器内容写回原文件、判定未保存改动、关闭前确认。
//!
//! 保存是所有者显式动作，也是唯一会写原文的路径——翻译与导出只产出派生文件
//! （见 roadmap §4 决策日志）。

use std::path::{Path, PathBuf};
use std::rc::Rc;

use aimio_i18n::{Locale, Text, fill, tr};
use gpui_kit::actions;
use gpui_kit::component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::DialogFooter,
};
use gpui_kit::gpui::{Context, ParentElement as _, WeakEntity, Window};

use crate::app::App;
use crate::document::Document;

actions!([Save]);

/// 把 `text` 写到 `path`。保存原文与导出译文共用。
///
/// 走 `aimio_config::write_atomic`（同目录唯一临时文件 → fsync → 改名覆盖）：
/// 保存是唯一写原文的路径，不能先截断再写，也不能多窗口共用固定临时名。
pub(crate) fn write_document(path: &Path, text: &str) -> std::io::Result<()> {
    aimio_config::write_atomic(path, text.as_bytes())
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
                // 内容变了：首页快照已过期，重新入队后台静默生成（Q-075）。
                // 刚保存的文档用户正盯着，插队首。
                crate::thumb_shot::enqueue(cx, vec![path.clone()], true);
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

    /// 关窗前的最后一次落盘：译文缓存与配置。
    ///
    /// 翻译不改原文所以通常不脏，关窗拦截会直接放行——已译段落只在内存里，
    /// 不落盘就随窗口一起没了（切换文档路径已处理，关窗是漏网的对称路径）。
    /// 侧栏拖宽（350ms）与设置页编辑（300ms）均有防抖，关窗前一并 flush。
    pub(crate) fn flush_before_close(&mut self, cx: &mut Context<Self>) {
        let _ = self.save_cache();
        let pending =
            self.rail_save_task.take().is_some() | self.settings_save_task.take().is_some();
        if pending {
            self.save_config(cx);
        }
    }
}

/// 确认后要做什么：关闭 → 移除窗口；切换文档 → 载入另一篇。
type Proceed = Rc<dyn Fn(&mut App, &mut Window, &mut Context<App>)>;

/// 未保存改动的三选确认（保存 / 不保存 / 取消）。
///
/// `proceed` 在「不保存」与「保存成功」两条路径上都会调用——关闭窗口与切换文档共用本对话框，
/// 只是确认后的落点不同。调用方（`on_window_should_close` / `open_document`）负责在回调里返回
/// `false` 拦下原本的动作。
/// `locale` 与 `name` 由调用方传入：本函数可能在持有 `&mut App` 的 listener 里被调用，
/// 此时再 `entity.read(cx)` 会触发 gpui 的双重租借 panic。
pub(crate) fn confirm_unsaved(
    app: &WeakEntity<App>,
    window: &mut Window,
    cx: &mut gpui_kit::App,
    locale: Locale,
    name: String,
    proceed: Proceed,
) {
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
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                // 留在原文档：自绘高亮按 `document_path` 判定，不需要拉回。
                            }),
                    )
                    .child(
                        Button::new("unsaved-discard")
                            .danger()
                            .label(tr(locale, Text::UnsavedDiscard))
                            .on_click({
                                let app = app.clone();
                                let proceed = proceed.clone();
                                move |_, window, cx| {
                                    window.close_dialog(cx);
                                    app.update(cx, |this, cx| proceed(this, window, cx)).ok();
                                }
                            }),
                    )
                    .child(
                        Button::new("unsaved-save")
                            .primary()
                            .label(tr(locale, Text::Save))
                            .on_click({
                                let app = app.clone();
                                let proceed = proceed.clone();
                                move |_, window, cx| {
                                    let saved =
                                        app.update(cx, |this, cx| this.save(cx)).unwrap_or(false);
                                    window.close_dialog(cx);
                                    if saved {
                                        app.update(cx, |this, cx| proceed(this, window, cx)).ok();
                                    }
                                }
                            }),
                    ),
            )
    });
}

/// 关闭前确认：有未保存改动时给出「保存 / 不保存 / 取消」，确认后移除窗口。
pub(crate) fn confirm_close(app: &WeakEntity<App>, window: &mut Window, cx: &mut gpui_kit::App) {
    let Some(entity) = app.upgrade() else {
        return;
    };
    // 关闭窗口的回调里没有持有 `&mut App`，可以安全读取。
    let (locale, name) = {
        let this = entity.read(cx);
        (this.locale, this.document_name())
    };
    // `remove_window()` 不会再次触发关闭拦截，可安全用于确认后关闭。
    confirm_unsaved(
        app,
        window,
        cx,
        locale,
        name,
        Rc::new(|_, window, _| window.remove_window()),
    );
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
            "aimio-app-save-{}-{name}-{nanos}.md",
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
    fn atomic_write_leaves_no_temporary_behind() {
        // 独立子目录：系统临时目录里并行测试也写 `.aimio-tmp`，扫整层会误判成残留。
        let dir = std::env::temp_dir().join(format!("aimio-app-save-tmp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("doc.md");
        write_document(&path, "content").expect("write");

        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".aimio-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reports_error_when_target_cannot_be_opened() {
        let base = std::env::temp_dir().join(format!("aimio-save-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // write_document 会自动建父目录（write_atomic，Q-076），「父目录不存在」
        // 不再是失败场景；改为目标位置被同名目录占住——临时文件写得进 base，
        // 改名覆盖到已存在目录上必败。
        let path = base.join("doc.md");
        std::fs::create_dir(&path).unwrap();
        assert!(write_document(&path, "text").is_err());
        std::fs::remove_dir_all(&base).ok();
    }
}
