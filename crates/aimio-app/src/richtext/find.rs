//! 编辑页查找/替换（M1a）：状态、按 `(query, revision)` 重算缓存、命中高亮矩形、
//! 底部查找条与当前命中滚动定位（不改变编辑器选区）。

use std::cmp::Ordering;

use aimio_markdown::query;
use aimio_richtext::search::{FindResults, find as find_doc};
use aimio_richtext::{DocPos, DocSelection, RichDoc};
use cpui::{Color, FontSystem, Response, Ui};

use crate::app::App;
use crate::editor::find_replace::{
    FindBarAction, FindBarState, HIGHLIGHT_CURRENT, render_find_bar,
};
use crate::md_base::{CpuiText, LaidDoc};

use super::RichEditorState;
use super::command::{toast_unsupported, with_editor};

/// 编辑页查找/替换状态（独立于源码编辑器 `App.find`；关闭/重导入时清）。
#[derive(Default)]
pub(crate) struct FindEdit {
    pub(crate) open: bool,
    pub(crate) replace_open: bool,
    pub(crate) query: String,
    pub(crate) replacement: String,
    pub(crate) results: FindResults,
    pub(crate) current: usize,
    pub(crate) searched_query: String,
    pub(crate) searched_revision: u64,
    pub(crate) focus_query: bool,
    pub(crate) bar_focused: bool,
    pub(crate) scroll_pending: Option<usize>,
}

impl FindEdit {
    pub(crate) fn close(&mut self) {
        self.open = false;
        self.replace_open = false;
        self.focus_query = false;
        self.bar_focused = false;
        self.scroll_pending = None;
    }

    /// 仅当 query 或文档 revision 变化时重算；`current` 重算后 clamp。
    pub(crate) fn sync(&mut self, doc: &RichDoc, revision: u64) {
        if !self.open {
            return;
        }
        if self.searched_query == self.query && self.searched_revision == revision {
            return;
        }
        let query_changed = self.searched_query != self.query;
        let had_matches = !self.results.matches.is_empty();
        let previous_current = self.current;
        self.searched_query.clone_from(&self.query);
        self.searched_revision = revision;
        self.results = find_doc(doc, &self.query);
        let count = self.results.matches.len();
        if query_changed || count == 0 {
            self.current = 0;
        } else if self.current >= count {
            self.current = count - 1;
        }
        if count > 0 && (query_changed || !had_matches || self.current != previous_current) {
            self.scroll_pending = Some(self.current);
        } else if count == 0 {
            self.scroll_pending = None;
        }
    }
}

/// 进入每帧渲染前按当前模型重算查找缓存。
pub(crate) fn sync_state(state: &mut RichEditorState) {
    let RichEditorState { editor, find, .. } = state;
    let Some(editor) = editor.as_ref() else {
        return;
    };
    find.sync(&editor.doc, editor.rev());
}

impl App {
    /// 编辑页 Ctrl+F：打开并聚焦查询框；已开则关闭并回焦编辑区。
    pub(crate) fn rich_toggle_find(&mut self) {
        if self.rich_editor.find.open {
            self.rich_editor.find.close();
            self.rich_editor.refocus = true;
        } else {
            self.rich_editor.find.open = true;
            self.rich_editor.find.focus_query = true;
        }
    }

    /// 编辑页 Ctrl+H：打开并展开/收起替换行，聚焦查询框。
    pub(crate) fn rich_toggle_replace(&mut self) {
        let find = &mut self.rich_editor.find;
        find.open = true;
        find.replace_open = !find.replace_open;
        find.focus_query = true;
    }
}

/// 关闭查找条并回焦编辑区（Esc / 快捷键切换关闭共用）。
pub(crate) fn close_and_refocus(app: &mut App) {
    app.rich_editor.find.close();
    app.rich_editor.refocus = true;
}

/// 编辑页底部查找条（打开时占一行，位置与源码查找条一致）。
pub(crate) fn render_row(app: &mut App, ui: &mut Ui<'_>) {
    if !app.rich_editor.find.open {
        return;
    }
    ui.column().w_fill().px(24.).pb(12.).children(|ui| {
        render_bar(app, ui);
    });
}

fn render_bar(app: &mut App, ui: &mut Ui<'_>) {
    let state = &mut app.rich_editor.find;
    let current = state.current;
    let count = state.results.matches.len();
    let truncated = state.results.truncated;
    let focus_query = std::mem::take(&mut state.focus_query);
    let action = render_find_bar(
        ui,
        FindBarState {
            query: &mut state.query,
            replacement: &mut state.replacement,
            replace_open: &mut state.replace_open,
            bar_focused: &mut state.bar_focused,
            focus_query,
        },
        current,
        count,
        truncated,
    );
    let Some(action) = action else {
        return;
    };
    match action {
        FindBarAction::Next => jump(app, true),
        FindBarAction::Previous => jump(app, false),
        FindBarAction::ReplaceCurrent => replace_current(app),
        FindBarAction::ReplaceAll => replace_all(app),
        FindBarAction::Close => close_and_refocus(app),
    }
}

fn jump(app: &mut App, next: bool) {
    let find = &mut app.rich_editor.find;
    let count = find.results.matches.len();
    if count == 0 {
        return;
    }
    find.current = if next {
        (find.current + 1) % count
    } else {
        (find.current + count - 1) % count
    };
    find.scroll_pending = Some(find.current);
}

fn replace_current(app: &mut App) {
    let (matched, replacement) = {
        let find = &app.rich_editor.find;
        let Some(matched) = find.results.matches.get(find.current).cloned() else {
            return;
        };
        (matched, find.replacement.clone())
    };
    let ok = with_editor(app, |editor| {
        editor.replace_match(&matched, &replacement).is_ok()
    });
    if !ok {
        toast_unsupported(app);
        return;
    }
    app.sync_rich_to_app();
    sync_state(&mut app.rich_editor);
    app.rich_editor.follow = false;
    let next = {
        let RichEditorState { editor, find, .. } = &app.rich_editor;
        let Some(editor) = editor.as_ref() else {
            return;
        };
        if find.results.matches.is_empty() {
            None
        } else {
            let caret = &editor.selection.caret;
            let index = find
                .results
                .matches
                .iter()
                .position(|matched| {
                    let pos = DocPos {
                        block: matched.block,
                        path: matched.path.clone(),
                        offset: matched.range.start,
                    };
                    editor.doc.cmp_pos(&pos, caret) != Ordering::Less
                })
                .unwrap_or(0);
            Some(index)
        }
    };
    let find = &mut app.rich_editor.find;
    if let Some(index) = next {
        find.current = index;
        find.scroll_pending = Some(index);
    } else {
        find.current = 0;
        find.scroll_pending = None;
    }
}

fn replace_all(app: &mut App) {
    let (query, replacement) = {
        let find = &app.rich_editor.find;
        (find.query.clone(), find.replacement.clone())
    };
    let ok = with_editor(app, |editor| {
        editor.replace_all(&query, &replacement).is_ok()
    });
    if !ok {
        toast_unsupported(app);
        return;
    }
    app.sync_rich_to_app();
    sync_state(&mut app.rich_editor);
    app.rich_editor.follow = false;
    let find = &mut app.rich_editor.find;
    find.current = 0;
    find.scroll_pending = (!find.results.matches.is_empty()).then_some(0);
}

/// 查找命中高亮矩形（内容坐标，仅视口内；当前命中实色、其余淡色）。
pub(crate) fn highlight_rects(
    laid: &LaidDoc,
    engine: &CpuiText<'_>,
    find: &FindEdit,
    viewport: (f32, f32),
) -> Vec<(cpui::Rect, Color)> {
    if !find.open || find.results.matches.is_empty() {
        return Vec::new();
    }
    let faded = HIGHLIGHT_CURRENT.alpha(0.22);
    let mut out = Vec::new();
    for (index, matched) in find.results.matches.iter().enumerate() {
        let start = DocPos {
            block: matched.block,
            path: matched.path.clone(),
            offset: matched.range.start,
        };
        let end = DocPos {
            block: matched.block,
            path: matched.path.clone(),
            offset: matched.range.end,
        };
        let selection = DocSelection::new(start, end);
        for rect in query::selection_rects(laid, engine, &selection) {
            if rect.y + rect.height < viewport.0 || rect.y > viewport.1 {
                continue;
            }
            let color = if index == find.current {
                HIGHLIGHT_CURRENT
            } else {
                faded
            };
            out.push((
                cpui::Rect::new(rect.x, rect.y, rect.width, rect.height),
                color,
            ));
            if out.len() >= 4096 {
                return out;
            }
        }
    }
    out
}

/// 当前命中变化后滚动到命中可见（不改编辑器选区）；离屏估算块用块 y 定位。
pub(crate) fn scroll_to_match(
    app: &mut App,
    ui: &mut Ui<'_>,
    scroll: &Response,
    laid: &LaidDoc,
    fonts: &FontSystem,
    page_top: f32,
) {
    let Some(index) = app.rich_editor.find.scroll_pending else {
        return;
    };
    let Some(matched) = app.rich_editor.find.results.matches.get(index).cloned() else {
        app.rich_editor.find.scroll_pending = None;
        return;
    };
    app.rich_editor.find.scroll_pending = None;
    let state = &app.rich_editor;
    if state.view_h <= 1.0 {
        return;
    }
    let pos = DocPos {
        block: matched.block,
        path: matched.path.clone(),
        offset: matched.range.start,
    };
    let engine = CpuiText(fonts);
    let (cy, line_h) = match query::caret_rect(laid, &engine, &pos) {
        Some(rect) if rect.height > 0.0 => (page_top + rect.y, rect.height),
        _ => {
            let Some(block) = laid
                .blocks
                .iter()
                .enumerate()
                .find(|(_, block)| block.id == matched.block)
            else {
                return;
            };
            let top = laid.tops.get(block.0).copied().unwrap_or(0.0);
            (page_top + top + (block.1.height * 0.5).min(24.0), 16.0)
        }
    };
    let offset = ui.scroll_offset(scroll);
    let max_offset = ui
        .scroll_metrics(scroll)
        .map_or(f32::MAX, |metrics| metrics.max_offset());
    let margin = line_h.max(16.0);
    let view_h = state.view_h;
    let target = if cy - margin < offset {
        (cy - margin).max(0.0)
    } else if cy + line_h + margin > offset + view_h {
        cy + line_h + margin - view_h
    } else {
        offset
    };
    let target = target.clamp(0.0, max_offset);
    if (target - offset).abs() > 0.5 {
        ui.set_scroll_offset(scroll, target);
    }
}
