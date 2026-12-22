//! 编辑器选区命令的纯方案计算：包裹/解包裹、链接插入、选区翻译载荷类型。

use std::ops::Range;

/// 选区翻译事件:(发起时的选区尾, 发起时的内容快照, 译文或失败原因)。
/// 快照整体比对而非只比长度——等长编辑也会让偏移失效(审计 18·4)。
pub type SelectionPayload = (usize, String, Result<String, String>);
pub type SelectionReceiver = std::sync::mpsc::Receiver<SelectionPayload>;

/// 选区的包裹方案:返回 (操作字节范围, 替换文本, 操作后的选区)。
///
/// 选区紧贴一对相同标记时视为已包裹 → 解包裹;空选区 → 插入成对标记、光标落中间;
/// 否则包裹选区。选区自身含标记时不做嵌套剥离,撤销即可退出。
pub fn wrap_plan(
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
pub fn link_plan(value: &str, selection: Range<usize>) -> (Range<usize>, String, Range<usize>) {
    let inner = value.get(selection.clone()).unwrap_or_default().to_owned();
    let text = format!("[{inner}]()");
    let cursor = if inner.is_empty() {
        selection.start + 1
    } else {
        selection.start + inner.len() + 3
    };
    (selection, text, cursor..cursor)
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
}
