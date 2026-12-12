//! 编辑器选区命令(Q-070):加粗 / 行内代码 / 链接。
//!
//! 包裹类命令统一走「读当帧选区 → 纯函数算方案 → `replace_text` 替换 → `select_text`
//! 恢复选区」(与 cpui 官方 doctest 的加粗示例同一流程;每次替换是独立撤销步,
//! Ctrl+Z 可退)。操作范围与落点都由 [`wrap_plan`] / [`link_plan`] 纯函数算出,
//! 单测不经 UI。
//!
//! 翻译选区(直调 provider,不走块缓存)随 M3 翻译闭环落位。

use std::ops::Range;

use cpui::Ui;

use crate::app::App;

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
    /// 应用包裹方案的前提:上一帧的编辑器 response 存在且聚焦。
    /// 满足时读当帧选区交给 `plan`,返回 `None`;否则返回 `None` 表示不可用。
    ///
    /// 返回 (response, 当帧选区)。
    fn editor_target(&self, ui: &Ui<'_>) -> Option<(cpui::Response, Range<usize>)> {
        let response = self.editor_response?;
        if !response.focused() {
            return None;
        }
        let selection = ui
            .text_selection(&response)
            .map(|selected| selected.range())
            .unwrap_or(0..0);
        Some((response, selection))
    }

    /// 加粗 / 行内代码:按标记包裹或解包裹当前选区。
    pub(crate) fn toggle_selection_wrap(&mut self, ui: &mut Ui<'_>, marker: &'static str) {
        let Some((response, selection)) = self.editor_target(ui) else {
            return;
        };
        let (range, text, restored) = wrap_plan(&self.editor, selection, marker);
        ui.replace_text(&response, range, &text);
        ui.select_text(&response, restored);
    }

    /// 链接:把当前选区包成 `[文本]()`,光标落括号内等输入 URL。
    pub(crate) fn insert_selection_link(&mut self, ui: &mut Ui<'_>) {
        let Some((response, selection)) = self.editor_target(ui) else {
            return;
        };
        let (range, text, restored) = link_plan(&self.editor, selection);
        ui.replace_text(&response, range, &text);
        ui.select_text(&response, restored);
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
    fn non_marker_neighbors_are_not_treated_as_wrappers() {
        let value = "a `cd` e";
        // 单反引号包裹的选区再按 `**` 包裹:不是解包裹,是加粗。
        let (_, text, _) = plan(value, 3..5, "**");
        assert_eq!(text, "**cd**");
    }
}
