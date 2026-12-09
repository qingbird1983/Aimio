//! 编辑器选区命令（Q-070）：加粗 / 行内代码 / 链接 / 翻译选区。
//!
//! gpui-kit 的编辑器没有「任意 range 原地替换」的公开 API，包裹类命令统一走
//! 「`set_selected_range(操作范围)` → `replace(新文本)` → 恢复选区」三步：`replace`
//! 替换当前选区并进撤销栈（Ctrl+Z 可退），操作范围与落点都由 [`wrap_plan`] /
//! [`link_plan`] 纯函数算出。
//!
//! 查找替换直接用编辑器内置面板（`searchable(true)`，Ctrl+F / Ctrl+H），不另造浮层。
//!
//! 翻译选区不走单元与缓存（选区不是文档块，进块缓存会弄脏按块组织的失效语义）：
//! 独立后台任务直调 provider，译文插到当前选区之后——原文保留，供比对。

use std::ops::Range;

use aimio_i18n::{Text, tr};
use aimio_translate::{CancelToken, ProviderError, TranslationRequest};
use gpui_kit::gpui::{Context, Window};

use crate::app::App;

/// 选区的包裹方案：返回 (操作字节范围, 替换文本, 操作后的选区)。
///
/// 选区紧贴一对相同标记时视为已包裹 → 解包裹；空选区 → 插入成对标记、光标落中间；
/// 否则包裹选区。`shortcut: 选区自身含标记时不做嵌套剥离，撤销即可退出。`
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

/// 链接方案：选区包成 `[文本]()`，光标落 `)` 前等输入 URL（空选区落 `[]` 内）。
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
    fn apply_selection_plan(
        &mut self,
        plan: (Range<usize>, String, Range<usize>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (range, text, selection) = plan;
        self.editor_state.update(cx, |editor, cx| {
            editor.set_selected_range(range, cx);
            editor.replace(text, window, cx);
            editor.set_selected_range(selection, cx);
        });
    }

    /// 加粗 / 行内代码：按标记包裹或解包裹当前选区。
    pub(crate) fn toggle_selection_wrap(
        &mut self,
        marker: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let plan = {
            let editor = self.editor_state.read(cx);
            let range = editor.selected_range();
            wrap_plan(&editor.value(), range, marker)
        };
        self.apply_selection_plan(plan, window, cx);
    }

    /// 链接：把当前选区包成 `[文本]()`，光标落括号内等输入 URL。
    pub(crate) fn insert_selection_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let plan = {
            let editor = self.editor_state.read(cx);
            let range = editor.selected_range();
            link_plan(&editor.value(), range)
        };
        self.apply_selection_plan(plan, window, cx);
    }

    /// 翻译选区：当前选中文本直调 provider，译文插入选区之后（原文保留）。
    ///
    /// 独立于全文翻译批次：不冻结编辑器、不写块缓存；同一时刻只跑一个选区翻译。
    pub(crate) fn translate_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running || self.selection_translation.is_some() {
            return;
        }
        let Some(provider) = self.provider.clone() else {
            self.message = Some(tr(self.locale, Text::TranslateNeedsProvider).to_owned());
            cx.notify();
            return;
        };
        let text = {
            let editor = self.editor_state.read(cx);
            let range = editor.selected_range();
            editor.value().get(range).unwrap_or_default().to_owned()
        };
        if text.trim().is_empty() {
            self.message = Some(tr(self.locale, Text::TranslateSelectionEmpty).to_owned());
            cx.notify();
            return;
        }
        let handle = window.window_handle();
        let session = self.session_generation;
        let cancel = CancelToken::new();
        let task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    provider.translate(&TranslationRequest::to_chinese(text), &cancel, &mut |_| {})
                })
                .await;
            // 插入译文要 window：经窗口句柄回窗内再借 App（窗口已关则放弃）。
            handle
                .update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| {
                        this.selection_translation = None;
                        // 翻译期间切换过文档：译文不再落进新文档。
                        if this.session_generation == session {
                            this.insert_selection_translation(result, window, cx);
                        }
                        cx.notify();
                    })
                    .ok();
                })
                .ok();
        });
        self.selection_translation = Some(task);
    }

    /// 选区译文落点：当前选区之后（换行接续，原文保留）。
    ///
    /// `shortcut: 插入锚定当前选区尾而非发起时的位置，翻译期间编辑过文档会错位，撤销即可。`
    fn insert_selection_translation(
        &mut self,
        result: Result<String, ProviderError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(translation) => {
                let tail = self.editor_state.read(cx).selected_range().end;
                self.editor_state.update(cx, |editor, cx| {
                    editor.set_selected_range(tail..tail, cx);
                    editor.insert(format!("\n\n{translation}"), window, cx);
                });
                self.notify_success(tr(self.locale, Text::TranslateSelectionDone), cx);
            }
            Err(ProviderError::Cancelled) => {}
            Err(error) => self.notify_error(error.message(self.locale), cx),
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
        // 选区 = "cd"（字节 4..6），前后都是 `**`。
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
    fn non_marker_neighbors_are_not_treated_as_wrappers() {
        let value = "a `cd` e";
        // 单反引号包裹的选区再按 `**` 包裹：不是解包裹，是加粗。
        let (_, text, _) = plan(value, 3..5, "**");
        assert_eq!(text, "**cd**");
    }
}
