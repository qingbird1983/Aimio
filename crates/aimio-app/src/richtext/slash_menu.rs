//! 斜杠命令菜单（M1c / Phase-20 M2）：顶层或容器内 Paragraph/Heading 行首或空白后输入 `/` 触发；query 过滤（中英/拼音
//! 别名）、↑↓/Enter/Tab/Esc/点击确认；确认清理 `/query` 与目标转换/插入同一 Structure 步。
//! 定位只消费核心 `query::caret_rect` 与滚动视口矩形。

use aimio_i18n::t;
use aimio_markdown::document::{
    BlockId, BlockKind, BlockTarget, DocPos, DocSelection, InsertBlock, PlacePath,
};
use aimio_markdown::query;
use cpui::{IconName, Key, Place, Sizing, Style, Ui};

use crate::app::App;
use crate::md_base::{CpuiText, LaidDoc};
use crate::ui::motion;

use super::RichEditorState;
use super::command::{after_edit, toast_unsupported, with_editor};
use super::popup_list;

pub(crate) struct SlashMenu {
    pub(crate) block: BlockId,
    pub(crate) path: PlacePath,
    pub(crate) trigger_offset: usize,
    pub(crate) query: String,
    pub(crate) selected: usize,
    pub(crate) first: usize,
}

#[derive(Clone, Copy)]
enum Action {
    Convert(BlockTarget),
    Insert(InsertBlock),
}

struct Candidate {
    id: &'static str,
    zh: &'static str,
    en: &'static str,
    aliases: &'static [&'static str],
    label: String,
    icon: IconName,
    action: Action,
}

fn candidates() -> Vec<Candidate> {
    #[allow(clippy::too_many_arguments)]
    fn push(
        out: &mut Vec<Candidate>,
        id: &'static str,
        zh: &'static str,
        en: &'static str,
        aliases: &'static [&'static str],
        label: String,
        icon: IconName,
        action: Action,
    ) {
        out.push(Candidate {
            id,
            zh,
            en,
            aliases,
            label,
            icon,
            action,
        });
    }
    let mut out = Vec::with_capacity(17);
    push(
        &mut out,
        "paragraph",
        "正文",
        "Paragraph",
        &["paragraph", "zw", "text"],
        t!("richtext-target-paragraph").to_string(),
        IconName::Text,
        Action::Convert(BlockTarget::Paragraph),
    );
    for (level, id, zh, en, aliases) in [
        (
            1u8,
            "h1",
            "标题 1",
            "Heading 1",
            &["heading1", "h1", "bt1"][..],
        ),
        (2, "h2", "标题 2", "Heading 2", &["heading2", "h2", "bt2"]),
        (3, "h3", "标题 3", "Heading 3", &["heading3", "h3", "bt3"]),
        (4, "h4", "标题 4", "Heading 4", &["heading4", "h4", "bt4"]),
        (5, "h5", "标题 5", "Heading 5", &["heading5", "h5", "bt5"]),
        (6, "h6", "标题 6", "Heading 6", &["heading6", "h6", "bt6"]),
    ] {
        let label = match level {
            1 => t!("richtext-target-heading-1"),
            2 => t!("richtext-target-heading-2"),
            3 => t!("richtext-target-heading-3"),
            4 => t!("richtext-target-heading-4"),
            5 => t!("richtext-target-heading-5"),
            _ => t!("richtext-target-heading-6"),
        };
        let icon = match level {
            1 => IconName::Heading1,
            2 => IconName::Heading2,
            _ => IconName::Heading3,
        };
        push(
            &mut out,
            id,
            zh,
            en,
            aliases,
            label.to_string(),
            icon,
            Action::Convert(BlockTarget::Heading(level)),
        );
    }
    push(
        &mut out,
        "bullet",
        "无序列表",
        "Bullet list",
        &["list", "wxlb", "ul", "-"],
        t!("richtext-target-bullet-list").to_string(),
        IconName::List,
        Action::Convert(BlockTarget::BulletList),
    );
    push(
        &mut out,
        "ordered",
        "有序列表",
        "Ordered list",
        &["ol", "yxlb", "1."],
        t!("richtext-target-ordered-list").to_string(),
        IconName::ListOrdered,
        Action::Convert(BlockTarget::OrderedList),
    );
    push(
        &mut out,
        "task",
        "任务列表",
        "Task list",
        &["todo", "rw", "task"],
        t!("richtext-target-task-list").to_string(),
        IconName::SquareCheck,
        Action::Convert(BlockTarget::TaskList),
    );
    push(
        &mut out,
        "quote",
        "引用",
        "Quote",
        &["quote", "yy", ">"],
        t!("richtext-target-blockquote").to_string(),
        IconName::Quote,
        Action::Convert(BlockTarget::Blockquote),
    );
    push(
        &mut out,
        "callout",
        "提示块",
        "Callout",
        &["callout", "tsk", "note"],
        t!("richtext-insert-callout").to_string(),
        IconName::Lightbulb,
        Action::Insert(InsertBlock::Callout),
    );
    push(
        &mut out,
        "code",
        "代码块",
        "Code block",
        &["code", "dmk", "```"],
        t!("richtext-insert-code-block").to_string(),
        IconName::Code,
        Action::Insert(InsertBlock::CodeBlock),
    );
    push(
        &mut out,
        "math",
        "公式块",
        "Math block",
        &["math", "gs", "$$"],
        t!("richtext-insert-math-block").to_string(),
        IconName::Sigma,
        Action::Insert(InsertBlock::MathBlock),
    );
    push(
        &mut out,
        "table",
        "表格",
        "Table",
        &["table", "bg", "|"],
        t!("richtext-insert-table").to_string(),
        IconName::Table,
        Action::Insert(InsertBlock::Table { cols: 3 }),
    );
    push(
        &mut out,
        "hr",
        "分隔线",
        "Divider",
        &["divider", "fgx", "---"],
        t!("richtext-insert-thematic-break").to_string(),
        IconName::Minus,
        Action::Insert(InsertBlock::ThematicBreak),
    );
    push(
        &mut out,
        "image",
        "图片",
        "Image",
        &["image", "tp"],
        t!("richtext-insert-image").to_string(),
        IconName::Image,
        Action::Insert(InsertBlock::Image),
    );
    out
}

fn candidate_matches(candidate: &Candidate, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let needle = query.to_lowercase();
    let hit = |text: &str| text.to_lowercase().contains(&needle);
    hit(candidate.id)
        || hit(candidate.zh)
        || hit(candidate.en)
        || candidate.aliases.iter().any(|alias| hit(alias))
}

fn filtered(query: &str) -> Vec<Candidate> {
    candidates()
        .into_iter()
        .filter(|candidate| candidate_matches(candidate, query))
        .collect()
}

fn filtered_count(query: &str) -> usize {
    candidates()
        .iter()
        .filter(|candidate| candidate_matches(candidate, query))
        .count()
}

/// 段落/标题文本叶（顶层或嵌套容器内；表格单元格/代码块/源码框不算）。
fn is_text_block(doc: &aimio_markdown::document::RichDoc, pos: &DocPos) -> bool {
    query::caret::resolve_block(doc, pos)
        .is_some_and(|block| matches!(block.kind, BlockKind::Paragraph | BlockKind::Heading { .. }))
}

/// 每帧校验菜单状态：焦点/选区/块/文本切片变化或出现空白 → 关闭；query 变化重置选中。
pub(crate) fn validate(state: &mut RichEditorState) {
    let Some(menu) = state.slash.as_ref() else {
        return;
    };
    let block_id = menu.block;
    let path = menu.path.clone();
    let trigger = menu.trigger_offset;
    let mut valid = state.focused;
    let mut query = String::new();
    if valid {
        valid = false;
        if let Some(editor) = state.editor.as_ref() {
            let caret = &editor.doc_selection().caret;
            if editor.doc_selection().is_empty()
                && caret.block == block_id
                && caret.path == path
                && is_text_block(&editor.doc, caret)
                && let Some(leaf) = editor.doc.text_at(caret)
            {
                let text = leaf.text.as_str();
                if trigger < text.len()
                    && text.is_char_boundary(trigger)
                    && text.is_char_boundary(trigger + 1)
                    && caret.offset > trigger
                    && caret.offset <= text.len()
                    && text.is_char_boundary(caret.offset)
                    && text[trigger..].starts_with('/')
                {
                    let tail = &text[trigger + 1..caret.offset];
                    if !tail.chars().any(char::is_whitespace) {
                        query = tail.to_owned();
                        valid = true;
                    }
                }
            }
        }
    }
    if !valid {
        state.slash = None;
        return;
    }
    let view_h = state.view_h;
    let Some(menu) = state.slash.as_mut() else {
        return;
    };
    if menu.query != query {
        menu.query = query;
        menu.selected = 0;
        menu.first = 0;
    }
    let count = filtered_count(&menu.query);
    if count == 0 {
        menu.selected = 0;
        menu.first = 0;
    } else if menu.selected >= count {
        menu.selected = count - 1;
    }
    popup_list::reveal(&mut menu.first, menu.selected, count.max(1), view_h);
}

/// 文本输入成功后：已有菜单则更新 query；否则在行首/空白后输入 `/` 时打开菜单。
pub(crate) fn after_text_input(app: &mut App, inserted: &str) {
    if app.rich_editor.slash.is_some() {
        validate(&mut app.rich_editor);
        return;
    }
    if !inserted.ends_with('/') || !app.rich_editor.focused {
        return;
    }
    let state = &mut app.rich_editor;
    let (block_id, path, caret, live_text) = {
        let Some(editor) = state.editor.as_ref() else {
            return;
        };
        let selection = &editor.doc_selection();
        if !selection.is_empty() || !is_text_block(&editor.doc, &selection.caret) {
            return;
        }
        let Some(leaf) = editor.doc.text_at(&selection.caret) else {
            return;
        };
        (
            selection.caret.block,
            selection.caret.path.clone(),
            selection.caret.offset,
            leaf.text.clone(),
        )
    };
    if caret == 0 || caret > live_text.len() {
        return;
    }
    let slash_start = caret - 1;
    if !live_text.is_char_boundary(slash_start) || &live_text[slash_start..caret] != "/" {
        return;
    }
    let before_ok = live_text[..slash_start]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    if !before_ok {
        return;
    }
    state.slash = Some(SlashMenu {
        block: block_id,
        path,
        trigger_offset: slash_start,
        query: String::new(),
        selected: 0,
        first: 0,
    });
}

/// 键盘拦截（斜杠菜单打开时在 input 最前调用）：↑↓ 循环、Enter/Tab 确认、Esc 关闭。
pub(crate) fn intercept_key(app: &mut App, key: Key) -> bool {
    let Some(menu) = app.rich_editor.slash.as_ref() else {
        return false;
    };
    let query = menu.query.clone();
    let selected = menu.selected;
    match key {
        Key::Escape => {
            app.rich_editor.slash = None;
            true
        }
        Key::Up | Key::Down => {
            let count = filtered_count(&query);
            if count == 0 {
                return true;
            }
            let next = if key == Key::Down {
                (selected + 1) % count
            } else {
                (selected + count - 1) % count
            };
            let view_h = app.rich_editor.view_h;
            if let Some(menu) = app.rich_editor.slash.as_mut() {
                menu.selected = next;
                popup_list::reveal(&mut menu.first, next, count, view_h);
            }
            true
        }
        Key::Enter | Key::Tab => {
            let count = filtered_count(&query);
            if count == 0 {
                return true;
            }
            let selected = selected.min(count.saturating_sub(1));
            let _ = accept(app, selected);
            true
        }
        _ => false,
    }
}

/// 确认一项：清理 `[trigger, caret)` 并在同一步转换/插入（`EditKind::Structure`，一步撤销）。
pub(crate) fn accept(app: &mut App, choice: usize) -> bool {
    let Some(menu) = app.rich_editor.slash.take() else {
        return false;
    };
    let items = filtered(&menu.query);
    let Some(candidate) = items.get(choice) else {
        return false;
    };
    let action = candidate.action;
    let (caret, ok_prepare) = {
        let Some(editor) = app.rich_editor.editor.as_ref() else {
            return false;
        };
        let caret = editor.doc_selection().caret.clone();
        let ok = editor.doc_selection().is_empty()
            && caret.block == menu.block
            && caret.path == menu.path
            && caret.offset > menu.trigger_offset;
        (caret, ok)
    };
    if !ok_prepare {
        return false;
    }
    let trigger = DocPos {
        block: menu.block,
        path: menu.path,
        offset: menu.trigger_offset,
    };
    let cleanup = DocSelection::new(trigger, caret);
    let ok = with_editor(app, |editor| match action {
        Action::Convert(target) => editor.set_block_kind(target, Some(cleanup)).is_ok(),
        Action::Insert(block) => editor.insert_block(block, Some(cleanup)).is_ok(),
    });
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    app.rich_editor.refocus = true;
    ok
}

/// 渲染斜杠命令菜单与外部点击遮罩（canvas 之后调用；窗口坐标锚定 `/` 光标行）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &cpui::Response,
    laid: &LaidDoc,
    engine: &CpuiText<'_>,
    scroll_rect: cpui::Rect,
) {
    validate(&mut app.rich_editor);
    let Some(menu) = app.rich_editor.slash.as_ref() else {
        render_closing(&mut app.rich_editor, ui);
        return;
    };
    app.rich_editor.slash_closing = None;
    let block_id = menu.block;
    let path = menu.path.clone();
    let trigger = menu.trigger_offset;
    let query = menu.query.clone();
    let selected = menu.selected;
    let first = menu.first;
    let col_x = app.rich_editor.col_x;
    let col_w = app.rich_editor.col_w;
    let anchor = DocPos {
        block: block_id,
        path,
        offset: trigger,
    };
    let Some(hit) = query::caret_rect(laid, engine, &anchor) else {
        return;
    };
    let canvas_rect = canvas.rect();
    let gx = canvas_rect.x + hit.x;
    let gy = canvas_rect.y + hit.y;
    let glh = hit.height;
    let items = filtered(&query);
    let has_match = !items.is_empty();
    let mut rows: Vec<popup_list::Row> = items
        .iter()
        .map(|candidate| popup_list::Row {
            label: candidate.label.clone(),
            icon: Some(candidate.icon),
            disabled: false,
        })
        .collect();
    if !has_match {
        rows.push(popup_list::Row {
            label: t!("richtext-slash-empty").to_string(),
            icon: None,
            disabled: true,
        });
    }
    let view_h = scroll_rect.h.max(1.0);
    let (win_w, win_h) = ui.window_size();
    let panel_w = 264.0f32.min((win_w - 8.0).max(120.0));
    let panel_h = popup_list::panel_height(rows.len(), view_h);
    let col_left = canvas_rect.x + col_x;
    let col_right = col_left + col_w;
    let min_x = col_left.min((win_w - panel_w - 4.0).max(4.0));
    let max_x = (col_right - panel_w).max(min_x);
    let x = gx.clamp(min_x, max_x);
    let view_top = scroll_rect.y;
    let view_bottom = scroll_rect.bottom();
    let below = gy + glh + 4.0;
    let above = gy - 4.0 - panel_h;
    let mut y = if below + panel_h <= view_bottom - 8.0 {
        below
    } else if above >= view_top + 8.0 {
        above
    } else {
        below
    };
    let min_y = view_top + 8.0;
    let max_y = (view_bottom - panel_h - 8.0).max(min_y);
    y = y.clamp(min_y, max_y);
    // 按下/拖动在菜单面板内：保持编辑器焦点（非聚焦 canvas 按下会清焦点）。
    if let Some(pt) = ui.pointer()
        && (ui.input().pressed || ui.input().down)
        && popup_list::panel_contains(x, y, panel_w, panel_h, pt)
    {
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }
    // 全屏透明遮罩接住外部点击（关闭菜单，不穿透）。
    let mut outside = false;
    ui.overlay(Place::Fill)
        .style(Style::column().w(win_w).h(win_h))
        .children(|ui| {
            let mask = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {});
            if mask.pressed() || mask.secondary_clicked() {
                outside = true;
            }
        });
    if outside {
        app.rich_editor.slash = None;
        ui.focus(canvas);
        app.rich_editor.refocus = true;
        return;
    }
    let snapshot = popup_list::Snapshot {
        x,
        y,
        width: panel_w,
        rows,
        selected: has_match.then_some(selected),
        first,
        viewport_h: view_h,
    };
    let progress = motion::fold(ui, "slash-popup", true);
    app.rich_editor.slash_shown = Some(snapshot.clone());
    let event = popup_list::render(ui, &snapshot, progress, true);
    if event.pressed {
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }
    if let Some(index) = event.clicked
        && has_match
    {
        let _ = accept(app, index);
        ui.focus(canvas);
        app.rich_editor.refocus = true;
    }
}

/// Q-204-A：斜杠菜单关闭后按上一帧快照淡出，进度归零才丢弃；淡出中不接输入。
fn render_closing(state: &mut RichEditorState, ui: &mut Ui<'_>) {
    if let Some(shown) = state.slash_shown.take() {
        state.slash_closing = Some(shown);
    }
    let Some(snapshot) = state.slash_closing.take() else {
        // 未显示时以 0 预热键：cpui 首次见键即落 target，下次打开才能从 0 淡入。
        let _ = motion::fold(ui, "slash-popup", false);
        return;
    };
    let progress = motion::fold(ui, "slash-popup", false);
    if progress > 0.0 {
        popup_list::render(ui, &snapshot, progress, false);
        state.slash_closing = Some(snapshot);
    }
}
