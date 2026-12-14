//! 编辑器查找替换(原版走 gpui-kit Editor 内置面板;cpui textarea 无内置,自做面板)。
//!
//! 基础版口径:ASCII 大小写不敏感的子串搜索;Enter / 按钮跳命中;
//! 单处与全部替换都走 `replace_text`(每次替换独立撤销步)。
//! 高亮在编辑器渲染处对 textarea 链式 `highlight`(全部命中淡色 + 当前命中实色)。

use std::ops::Range;

use aimio_i18n::{Text, tr};
use cpui::{Color, IconName, Ui};

use crate::app::App;

/// 当前命中实色(高对比琥珀;观感对齐原版内置搜索)。
const HIGHLIGHT_CURRENT: Color = Color::hex(0xfab818);

/// 查找替换的状态(编辑器打开期间保持;切文档不重置,原版同口径)。
#[derive(Default)]
pub(crate) struct FindState {
    pub(crate) open: bool,
    pub(crate) replace_open: bool,
    pub(crate) query: String,
    pub(crate) replacement: String,
    /// 与 `searched` 对应的命中列表(字节范围)。
    pub(crate) matches: Vec<Range<usize>>,
    /// 最近一次计算 matches 用的 query(变化才重算)。
    pub(crate) searched: String,
    /// 最近一次计算 matches 时的编辑器内容(替换 / 切换文档后偏移会失效)。
    pub(crate) snapshot: String,
    pub(crate) current: usize,
}

impl FindState {
    /// 丢弃命中列表(切换 / 清空文档时调用；下一帧按新内容重算)。
    pub(crate) fn reset_matches(&mut self) {
        self.matches.clear();
        self.searched.clear();
        self.snapshot.clear();
        self.current = 0;
    }
}

/// 搜索词或编辑器内容变了才重算命中：替换与切换文档都会改动内容，
/// 旧字节范围不能继续用于下一次替换。
fn sync_matches(state: &mut FindState, value: &str) {
    if state.query == state.searched && state.snapshot == value {
        return;
    }
    state.searched = state.query.clone();
    state.snapshot = value.to_owned();
    state.matches = matches(value, &state.query);
    state.current = 0;
}

impl App {
    /// Ctrl+F:打开查找;再次按关(原版面板 Esc 亦可关)。
    pub(crate) fn toggle_find(&mut self) {
        self.find.open = !self.find.open;
        if !self.find.open {
            self.find.replace_open = false;
        }
    }

    /// Ctrl+H:打开查找 + 替换。
    pub(crate) fn toggle_replace(&mut self) {
        self.find.open = true;
        self.find.replace_open = !self.find.replace_open;
    }

    /// 跳转:下一个 / 上一个命中(循环)。
    pub(crate) fn find_jump(&mut self, next: bool) {
        let count = self.find.matches.len();
        if count == 0 {
            return;
        }
        self.find.current = if next {
            (self.find.current + 1) % count
        } else {
            (self.find.current + count - 1) % count
        };
    }

    /// 替换当前命中:用 `replace_text`(独立撤销步);随后命中列表下一帧重算。
    pub(crate) fn replace_current(&mut self, ui: &mut Ui<'_>, editor: &cpui::Response) {
        let Some(range) = self.find.matches.get(self.find.current).cloned() else {
            return;
        };
        ui.replace_text(editor, range, &self.find.replacement.clone());
    }

    /// 全部替换:从后往前逐个替换(前面的范围不因后面替换而失效);
    /// 命中列表下一帧按新内容重算。
    pub(crate) fn replace_all(&mut self, ui: &mut Ui<'_>, editor: &cpui::Response) {
        for range in self.find.matches.iter().rev() {
            ui.replace_text(editor, range.clone(), &self.find.replacement.clone());
        }
    }
}

/// 查找面板渲染:编辑器列内、textarea 上方的一行;替换开时展开替换行。
pub(crate) fn render_bar(app: &mut App, ui: &mut Ui<'_>, editor: &cpui::Response) {
    if !app.find.open {
        return;
    }
    let theme = ui.theme();
    let locale = app.locale;
    let (find_label, with_label, all_label) = (
        tr(locale, Text::Search),
        tr(locale, Text::ReplaceWith),
        tr(locale, Text::ReplaceAll),
    );

    // 搜索词或内容变化才重算命中(大文档每帧搜索不可接受；替换后内容会变)。
    sync_matches(&mut app.find, &app.editor);

    ui.row()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            let input = ui
                .text_input(&mut app.find.query)
                .placeholder(find_label)
                .w(180);
            if input.submitted() {
                app.find_jump(true);
            }

            let count = app.find.matches.len();
            if !app.find.query.is_empty() {
                if count == 0 {
                    ui.text("0").muted();
                } else {
                    ui.text(format_args!("{}/{}", app.find.current + 1, count));
                }
            }

            if ui
                .button("")
                .ghost()
                .small()
                .tooltip(tr(locale, Text::SearchPrevious))
                .icon(IconName::ChevronUp)
                .clicked()
            {
                app.find_jump(false);
            }
            if ui
                .button("")
                .ghost()
                .small()
                .tooltip(tr(locale, Text::SearchNext))
                .icon(IconName::ChevronDown)
                .clicked()
            {
                app.find_jump(true);
            }

            // 展开替换行的开关;展开后给替换输入与两个动作。
            let expanded = ui
                .button("")
                .ghost()
                .small()
                .icon(if app.find.replace_open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .clicked();
            if expanded {
                app.find.replace_open = !app.find.replace_open;
            }

            if app.find.replace_open {
                ui.text_input(&mut app.find.replacement)
                    .placeholder(with_label)
                    .w(180);
                if ui
                    .button("")
                    .ghost()
                    .small()
                    .icon(IconName::Repeat)
                    .clicked()
                {
                    app.replace_current(ui, editor);
                }
                if ui.button(all_label).small().clicked() {
                    app.replace_all(ui, editor);
                }
            }

            ui.spacer();

            if ui
                .button("")
                .ghost()
                .small()
                .icon(IconName::Close)
                .clicked()
            {
                app.find.open = false;
            }
        });
}

/// 高亮当前命中(编辑器渲染处调用;链式追加到 textarea 的 Element 上)。
pub(crate) fn highlight_current<'t, 'u, 'a>(
    state: &'u FindState,
    editor: cpui::Element<'u, 'a, cpui::TextInput<'t>>,
) -> cpui::Element<'u, 'a, cpui::TextInput<'t>> {
    match state.matches.get(state.current) {
        Some(range) => editor.highlight(range.clone(), HIGHLIGHT_CURRENT),
        None => editor,
    }
}

/// ASCII 大小写不敏感的子串搜索;非重叠语义(命中后跳到命中末尾继续,
/// 编辑器惯例;「全部替换」按列表逐个改才不会错位),窗口起点落在字符边界
/// (多字节安全)。
pub(crate) fn matches(value: &str, needle: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    if needle.is_empty() {
        return ranges;
    }
    let hay = value.as_bytes();
    let needle_bytes = needle.as_bytes();
    if needle_bytes.len() > hay.len() {
        return ranges;
    }
    // 逐字节推进、只在字符边界比较(needle 是合法 UTF-8,命中末尾必是边界)。
    let mut start = 0;
    while start <= hay.len() - needle_bytes.len() {
        if value.is_char_boundary(start) {
            let end = start + needle_bytes.len();
            let window = &hay[start..end];
            if window
                .iter()
                .zip(needle_bytes)
                .all(|(byte, wanted)| byte.eq_ignore_ascii_case(wanted))
            {
                ranges.push(start..end);
                // 命中后跳过整段,不产出重叠命中。
                start = end;
                continue;
            }
        }
        start += 1;
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_case_insensitive_matches() {
        let hits = matches("Hello hello HELLO", "hello");
        assert_eq!(hits, vec![0..5, 6..11, 12..17]);
    }

    #[test]
    fn multibyte_text_is_safe() {
        let hits = matches("文字abc文字", "abc");
        assert_eq!(hits, vec![6..9]);
    }

    #[test]
    fn overlapping_hits_are_not_reported() {
        // 重叠命中会让「全部替换」按列表逐个改时错位改文;标准语义是非重叠。
        assert_eq!(matches("aaaa", "aa"), vec![0..2, 2..4]);
        assert_eq!(matches("ababa", "aba"), vec![0..3]);
        assert_eq!(matches("aaa", "aa"), vec![0..2]);
    }

    #[test]
    fn overlapping_hits_stay_safe_with_multibyte_text() {
        // 「一二一二一」找「一二一」:命中 0..9 后跳到末尾,不再报 6..15。
        assert_eq!(matches("一二一二一", "一二一"), vec![0..9]);
        // 叠词场景(审计触发的真实案例)。
        assert_eq!(matches("天天天天", "天天"), vec![0..6, 6..12]);
    }

    #[test]
    fn empty_needle_has_no_matches() {
        assert!(matches("abc", "").is_empty());
    }

    #[test]
    fn matches_recompute_after_replace_changes_content() {
        let mut state = FindState {
            query: "foo".to_owned(),
            ..FindState::default()
        };
        sync_matches(&mut state, "foo foo");
        assert_eq!(state.matches, vec![0..3, 4..7]);

        // 模拟替换掉后一处：内容变了，旧范围不能继续用于下一次替换。
        sync_matches(&mut state, "foo bar");
        assert_eq!(state.matches, vec![0..3]);
    }

    #[test]
    fn switching_content_with_the_same_query_recomputes() {
        let mut state = FindState {
            query: "foo".to_owned(),
            ..FindState::default()
        };
        sync_matches(&mut state, "foo foo");
        state.reset_matches();
        sync_matches(&mut state, "bar foo");
        assert_eq!(state.matches, vec![4..7]);
    }
}
