//! 查找替换条(源码编辑器与富编辑页共享外壳;cpui textarea 无内置,自做面板)。
//!
//! 基础版口径:ASCII 大小写不敏感的子串搜索(算法单一真源在 `aimio_richtext::search::find_ranges`);
//! Enter / 按钮跳命中;单处替换独立撤销步、全部替换一组一步撤销(P9 自研编辑器统一走模型)。
//! 匹配高亮由各视图绘制(全部命中淡色 + 当前命中实色)。

use aimio_i18n::t;
use aimio_richtext::search::find_ranges;
use std::ops::Range;

use cpui::{Color, IconName, Key, Ui};

use crate::app::App;
use crate::editor::model::{Join, TextEdit};

/// 当前命中实色(高对比琥珀;观感对齐原版内置搜索)。
pub(crate) const HIGHLIGHT_CURRENT: Color = Color::hex(0xfab818);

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
    /// 上一帧查找条输入框是否聚焦（Esc 仅此时由查找条消费）。
    pub(crate) bar_focused: bool,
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
pub(crate) fn sync_matches(state: &mut FindState, value: &str) {
    if state.query == state.searched && state.snapshot == value {
        return;
    }
    state.searched = state.query.clone();
    state.snapshot = value.to_owned();
    state.matches = find_ranges(value, &state.query);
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

    /// 替换当前命中(独立撤销步);随后命中列表下一帧重算。
    pub(crate) fn replace_current(&mut self) {
        if self.running || self.source_editor.readonly {
            return;
        }
        let Some(range) = self.find.matches.get(self.find.current).cloned() else {
            return;
        };
        let replacement = self.find.replacement.clone();
        self.editor_replace(range, &replacement, Join::Never);
    }

    /// 全部替换:一组编辑一步撤销;命中列表下一帧按新内容重算。
    pub(crate) fn replace_all(&mut self) {
        if self.running || self.source_editor.readonly {
            return;
        }
        let replacement = self.find.replacement.clone();
        let edits: Vec<TextEdit> = self
            .find
            .matches
            .iter()
            .filter_map(|range| {
                let before = self.editor.get(range.clone())?.to_owned();
                Some(TextEdit {
                    start: range.start,
                    before,
                    after: replacement.clone(),
                })
            })
            .collect();
        if edits.is_empty() {
            return;
        }
        let cursor = self.source_editor.cursor;
        let changed = self
            .source_editor
            .replace_group(&mut self.editor, edits, cursor);
        if changed {
            self.dirty = self.editor != self.saved_text;
        }
    }
}

/// 查找条输入状态（源码与编辑页共用；各自持有自己的字符串）。
pub(crate) struct FindBarState<'a> {
    pub(crate) query: &'a mut String,
    pub(crate) replacement: &'a mut String,
    pub(crate) replace_open: &'a mut bool,
    /// 上一帧查找条输入框是否聚焦（由本函数每帧更新）。
    pub(crate) bar_focused: &'a mut bool,
    /// 首次渲染查询框时自动聚焦（编辑页打开查找条用）。
    pub(crate) focus_query: bool,
}

/// 查找条上用户触发的动作（调用方按自己的查找状态处理）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FindBarAction {
    Next,
    Previous,
    ReplaceCurrent,
    ReplaceAll,
    Close,
}

/// 共享查找条外壳：查询输入 + 计数 + 上/下 + 展开替换 + 替换/全部 + 关闭。
/// 返回本帧触发的动作；Esc 关闭由外壳统一消费。
pub(crate) fn render_find_bar(
    ui: &mut Ui<'_>,
    state: FindBarState<'_>,
    current: usize,
    count: usize,
    truncated: bool,
) -> Option<FindBarAction> {
    let FindBarState {
        query,
        replacement,
        replace_open,
        bar_focused,
        focus_query,
    } = state;
    if *bar_focused && ui.take_key(Key::Escape) {
        *bar_focused = false;
        return Some(FindBarAction::Close);
    }
    let theme = ui.theme();
    let (find_label, with_label, all_label) = (
        t!("editor-search"),
        t!("editor-replace-with"),
        t!("editor-replace-all"),
    );
    let shift_held = ui.input().shift;
    let mut action = None;
    let mut input_focused = false;

    ui.row()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            let mut input = ui.text_input(query).placeholder(find_label).w(180);
            if focus_query {
                input = input.autofocus();
            }
            let response = input.response();
            input_focused |= response.focused();
            if response.submitted() {
                action = Some(if shift_held {
                    FindBarAction::Previous
                } else {
                    FindBarAction::Next
                });
            }

            if !query.is_empty() {
                if count == 0 {
                    ui.text("0").muted();
                } else {
                    ui.text(format_args!("{}/{}", current + 1, count));
                }
                if truncated {
                    ui.text("+").muted().tooltip(t!("editor-search-truncated"));
                }
            }

            if ui
                .button("")
                .ghost()
                .small()
                .aria_label(t!("editor-search-previous"))
                .tooltip(t!("editor-search-previous"))
                .icon(IconName::ChevronUp)
                .clicked()
            {
                action = Some(FindBarAction::Previous);
            }
            if ui
                .button("")
                .ghost()
                .small()
                .aria_label(t!("editor-search-next"))
                .tooltip(t!("editor-search-next"))
                .icon(IconName::ChevronDown)
                .clicked()
            {
                action = Some(FindBarAction::Next);
            }

            // 展开替换行的开关;展开后给替换输入与两个动作。
            let expanded = ui
                .button("")
                .ghost()
                .small()
                .aria_label(t!("editor-replace-toggle"))
                .tooltip(t!("editor-replace-toggle"))
                .icon(if *replace_open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .clicked();
            if expanded {
                *replace_open = !*replace_open;
            }

            if *replace_open {
                let input = ui.text_input(replacement).placeholder(with_label).w(180);
                let response = input.response();
                input_focused |= response.focused();
                if response.submitted() {
                    action = Some(FindBarAction::ReplaceCurrent);
                }
                if ui
                    .button("")
                    .ghost()
                    .small()
                    .aria_label(t!("editor-replace-current"))
                    .tooltip(t!("editor-replace-current"))
                    .icon(IconName::Repeat)
                    .clicked()
                {
                    action = Some(FindBarAction::ReplaceCurrent);
                }
                if ui.button(all_label).small().clicked() {
                    action = Some(FindBarAction::ReplaceAll);
                }
            }

            ui.spacer();

            if ui
                .button("")
                .ghost()
                .small()
                .aria_label(t!("editor-search-close"))
                .tooltip(t!("editor-search-close"))
                .icon(IconName::Close)
                .clicked()
            {
                action = Some(FindBarAction::Close);
            }
        });
    *bar_focused = input_focused;
    action
}

/// 源码查找面板渲染:编辑器列底部一行;替换开时展开替换行。
pub(crate) fn render_bar(app: &mut App, ui: &mut Ui<'_>) {
    if !app.find.open {
        return;
    }
    let current = app.find.current;
    let count = app.find.matches.len();
    let action = render_find_bar(
        ui,
        FindBarState {
            query: &mut app.find.query,
            replacement: &mut app.find.replacement,
            replace_open: &mut app.find.replace_open,
            bar_focused: &mut app.find.bar_focused,
            focus_query: false,
        },
        current,
        count,
        false,
    );
    match action {
        Some(FindBarAction::Next) => app.find_jump(true),
        Some(FindBarAction::Previous) => app.find_jump(false),
        Some(FindBarAction::ReplaceCurrent) => app.replace_current(),
        Some(FindBarAction::ReplaceAll) => app.replace_all(),
        Some(FindBarAction::Close) => {
            app.find.open = false;
            app.find.replace_open = false;
            app.find.bar_focused = false;
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_case_insensitive_matches() {
        let hits = find_ranges("Hello hello HELLO", "hello");
        assert_eq!(hits, vec![0..5, 6..11, 12..17]);
    }

    #[test]
    fn multibyte_text_is_safe() {
        let hits = find_ranges("文字abc文字", "abc");
        assert_eq!(hits, vec![6..9]);
    }

    #[test]
    fn overlapping_hits_are_not_reported() {
        // 重叠命中会让「全部替换」按列表逐个改时错位改文;标准语义是非重叠。
        assert_eq!(find_ranges("aaaa", "aa"), vec![0..2, 2..4]);
        assert_eq!(find_ranges("ababa", "aba"), vec![0..3]);
        assert_eq!(find_ranges("aaa", "aa"), vec![0..2]);
    }

    #[test]
    fn overlapping_hits_stay_safe_with_multibyte_text() {
        // 「一二一二一」找「一二一」:命中 0..9 后跳到末尾,不再报 6..15。
        assert_eq!(find_ranges("一二一二一", "一二一"), vec![0..9]);
        // 叠词场景(审计触发的真实案例)。
        assert_eq!(find_ranges("天天天天", "天天"), vec![0..6, 6..12]);
    }

    #[test]
    fn empty_needle_has_no_matches() {
        assert!(find_ranges("abc", "").is_empty());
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
    fn replace_commands_respect_the_translation_readonly_freeze() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.editor = "foo foo".to_owned();
        app.saved_text = "foo foo".to_owned();
        app.find.query = "foo".to_owned();
        app.find.replacement = "bar".to_owned();
        sync_matches(&mut app.find, &app.editor);
        app.running = true;
        app.source_editor.readonly = true;
        app.replace_current();
        app.replace_all();
        assert_eq!(app.editor, "foo foo", "readonly freeze blocks replacements");
        assert!(!app.dirty);

        app.running = false;
        app.source_editor.readonly = false;
        sync_matches(&mut app.find, &app.editor);
        app.replace_all();
        assert_eq!(app.editor, "bar bar");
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
