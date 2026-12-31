//! 编辑页查找/替换（M1a）：状态、按 `(query, revision)` 重算缓存、命中高亮矩形、
//! 右上角查找条浮层（Q-201-B）与当前命中滚动定位（不改变编辑器选区）。

use std::collections::HashMap;

use aimio_markdown::document::{BlockId, DocPos, DocSelection};
use aimio_markdown::query;
use cpui::{Color, FontSystem, Rect, Response, Ui};

use crate::app::App;
use crate::editor::find_replace::{FindBarAction, FindBarState, find_bar_width, render_find_bar};
use crate::md_base::{CpuiText, LaidDoc};
use crate::preview::document_theme::FIND_HIGHLIGHT_CURRENT;
use crate::ui::anchor_overlay::{self, OverlayOutcome};

use super::RichEditorState;
use super::command::{toast_unsupported, with_editor};

pub(crate) use aimio_editor::FindEdit;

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

/// 编辑页查找条浮层（Q-201-B）：贴编辑区右上角、不占正文流；Esc / 外点由统一宿主接住关闭。
pub(crate) fn render_overlay(app: &mut App, ui: &mut Ui<'_>, pane: Rect, progress: f32) {
    if !app.rich_editor.find.open {
        return;
    }
    let (current, count, truncated, width) = {
        let find = &app.rich_editor.find;
        (
            find.current,
            find.results.matches.len(),
            find.results.truncated,
            find_bar_width(find.replace_open),
        )
    };
    let focus_query = std::mem::take(&mut app.rich_editor.find.focus_query);
    let mut action = None;
    let outcome = anchor_overlay::show_top_end(ui, pane, width, progress, |ui| {
        let find = &mut app.rich_editor.find;
        action = render_find_bar(
            ui,
            FindBarState {
                query: &mut find.query,
                replacement: &mut find.replacement,
                replace_open: &mut find.replace_open,
                focus_query,
            },
            current,
            count,
            truncated,
            true,
        );
    });
    if outcome == OverlayOutcome::Dismissed {
        close_and_refocus(app);
        return;
    }
    match action {
        Some(FindBarAction::Next) => jump(app, true),
        Some(FindBarAction::Previous) => jump(app, false),
        Some(FindBarAction::ReplaceCurrent) => replace_current(app),
        Some(FindBarAction::ReplaceAll) => replace_all(app),
        Some(FindBarAction::Close) => close_and_refocus(app),
        None => {}
    }
}

fn jump(app: &mut App, next: bool) {
    app.rich_editor.find.step(next);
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
        aimio_editor::next_match_after(
            &editor.doc,
            &find.results.matches,
            &editor.doc_selection().caret,
        )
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
    // 帧首建块几何表：命中先按所在块预筛，视口外的块不量测也不 clone path。
    let block_bounds: HashMap<BlockId, (f32, f32)> = laid
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            laid.tops
                .get(index)
                .map(|top| (block.id, (*top, *top + block.height)))
        })
        .collect();
    let faded = FIND_HIGHLIGHT_CURRENT.alpha(0.22);
    let mut out = Vec::new();
    for (index, matched) in find.results.matches.iter().enumerate() {
        let Some(&(top, bottom)) = block_bounds.get(&matched.block) else {
            continue;
        };
        if bottom < viewport.0 || top > viewport.1 {
            continue;
        }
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
                FIND_HIGHLIGHT_CURRENT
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
