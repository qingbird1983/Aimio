//! 查找替换条(源码编辑器与富编辑页共享外壳;cpui textarea 无内置,自做面板)。
//!
//! 基础版口径:ASCII 大小写不敏感的子串搜索(算法单一真源在 `aimio_markdown::document::search::find_ranges`);
//! Enter / 按钮跳命中;单处替换独立撤销步、全部替换一组一步撤销(P9 自研编辑器统一走模型)。
//! 匹配高亮由各视图绘制(全部命中淡色 + 当前命中实色)。

use aimio_i18n::t;

use cpui::{IconName, Rect, Ui};

use crate::app::App;
use crate::editor::model::{Join, TextPatch};
use crate::ui::anchor_overlay::{self, OverlayOutcome};

pub(crate) use aimio_editor::{FindState, replacement_edits, step, sync_matches};

impl App {
    /// Ctrl+F:打开查找;再次按关(原版面板 Esc 亦可关)。
    pub(crate) fn toggle_find(&mut self) {
        self.find.open = !self.find.open;
        if self.find.open {
            self.find.focus_query = true;
        } else {
            self.find.replace_open = false;
            self.find.focus_query = false;
        }
    }

    /// Ctrl+H:打开查找 + 替换。
    pub(crate) fn toggle_replace(&mut self) {
        self.find.open = true;
        self.find.replace_open = !self.find.replace_open;
        self.find.focus_query = true;
    }

    /// 跳转:下一个 / 上一个命中(循环)。
    pub(crate) fn find_jump(&mut self, next: bool) {
        let count = self.find.matches.len();
        if count == 0 {
            return;
        }
        self.find.current = step(self.find.current, count, next);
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
        let edits: Vec<TextPatch> =
            replacement_edits(self.text.text(), &self.find.matches, &replacement);
        if edits.is_empty() {
            return;
        }
        let selection_after = self.text.selection();
        let edits = edits
            .into_iter()
            .map(|edit| (edit.start..edit.start + edit.before.len(), edit.after))
            .collect();
        self.editor_replace_batch(
            edits,
            selection_after,
            aimio_markdown::document::EditKind::ReplaceAll,
        );
    }
}

/// 查找条输入状态（源码与编辑页共用；各自持有自己的字符串）。
pub(crate) struct FindBarState<'a> {
    pub(crate) query: &'a mut String,
    pub(crate) replacement: &'a mut String,
    pub(crate) replace_open: &'a mut bool,
    /// 首次渲染查询框时自动聚焦（打开查找条用）。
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

/// 查找条浮层期望宽度（Q-201-B）：收起只放查询行，展开时给替换输入与两个替换动作留出一行空间。
pub(crate) fn find_bar_width(replace_open: bool) -> f32 {
    // 计数（含截断 "+"）与英文文案会加宽同一行：留出余量，close 始终由 spacer 顶到右缘。
    // ponytail: 固定宽在窄窗（< 约 850px）会被宿主夹到窗宽-8，一行内容可能挤出；
    // 需要小窗适配时改为 fit-content 并给计数预留固定槽位（避免输入框随计数出现而跳位）。
    if replace_open { 800.0 } else { 460.0 }
}

/// 共享查找条外壳：查询输入 + 计数 + 上/下 + 展开替换 + 替换/全部 + 关闭。
/// 返回本帧触发的动作；Esc / 外点关闭由统一宿主 `anchor_overlay` 消费。
pub(crate) fn render_find_bar(
    ui: &mut Ui<'_>,
    state: FindBarState<'_>,
    current: usize,
    count: usize,
    truncated: bool,
    allow_replace: bool,
) -> Option<FindBarAction> {
    let FindBarState {
        query,
        replacement,
        replace_open,
        focus_query,
    } = state;
    if !allow_replace {
        *replace_open = false;
    }
    let (find_label, with_label, all_label) = (
        t!("editor-search"),
        t!("editor-replace-with"),
        t!("editor-replace-all"),
    );
    let shift_held = ui.input().shift;
    let mut action = None;

    ui.row().w_fill().items_center().gap(6).children(|ui| {
        let mut input = crate::ui::input::TextField::new(query)
            .placeholder(find_label)
            .w(180);
        if focus_query {
            input = input.autofocus();
        }
        let response = ui.add(input).response();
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

        // 展开替换行的开关;展开后给替换输入与两个动作。只读查看器不提供替换。
        if allow_replace {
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
        }

        if *replace_open {
            let response = ui
                .add(
                    crate::ui::input::TextField::new(replacement)
                        .placeholder(with_label)
                        .w(180),
                )
                .response();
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
    action
}

/// 源码查找条浮层（Q-201-B）：贴源码编辑区右上角，不占编辑器流；替换开时一行内展开替换。
pub(crate) fn render_overlay(app: &mut App, ui: &mut Ui<'_>, pane: Rect, progress: f32) {
    if !app.find.open {
        return;
    }
    let current = app.find.current;
    let count = app.find.matches.len();
    let width = find_bar_width(app.find.replace_open);
    let focus_query = std::mem::take(&mut app.find.focus_query);
    let mut action = None;
    let outcome = anchor_overlay::show_top_end(ui, pane, width, progress, |ui| {
        action = render_find_bar(
            ui,
            FindBarState {
                query: &mut app.find.query,
                replacement: &mut app.find.replacement,
                replace_open: &mut app.find.replace_open,
                focus_query,
            },
            current,
            count,
            false,
            !app.source_editor.readonly,
        );
    });
    if outcome == OverlayOutcome::Dismissed {
        close_source_find(app);
        return;
    }
    match action {
        Some(FindBarAction::Next) => app.find_jump(true),
        Some(FindBarAction::Previous) => app.find_jump(false),
        Some(FindBarAction::ReplaceCurrent) => app.replace_current(),
        Some(FindBarAction::ReplaceAll) => app.replace_all(),
        Some(FindBarAction::Close) => close_source_find(app),
        None => {}
    }
}

/// 关闭源码查找条并让编辑区回焦（Esc / 外点 / 关闭按钮共用）。
pub(crate) fn close_source_find(app: &mut App) {
    app.find.open = false;
    app.find.replace_open = false;
    app.find.focus_query = false;
    app.source_editor.refocus = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::document::search::find_ranges;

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
        app.set_source_text("foo foo");
        app.saved_text = "foo foo".to_owned();
        app.sync_editor_snapshot();
        app.find.query = "foo".to_owned();
        app.find.replacement = "bar".to_owned();
        sync_matches(&mut app.find, app.text.text());
        app.running = true;
        app.source_editor.readonly = true;
        app.replace_current();
        app.replace_all();
        assert_eq!(
            app.text.text(),
            "foo foo",
            "readonly freeze blocks replacements"
        );
        assert!(!app.dirty);

        app.running = false;
        app.source_editor.readonly = false;
        sync_matches(&mut app.find, app.text.text());
        app.replace_all();
        assert_eq!(app.text.text(), "bar bar");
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
