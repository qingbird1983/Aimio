//! 编辑页链接面板（M1b / Q-201-A 锚定浮层）：锚定选区/光标的输入卡片，`Ctrl+K` 打开；
//! 上下文来自核心 `document::link_context`，写入经 `RichEditor::apply_link`。

use aimio_i18n::t;
use aimio_markdown::document::{DocSelection, LinkContext, LinkContextMode};
use aimio_markdown::query;
use cpui::{Rect, Response, Ui};

use crate::app::App;
use crate::md_base::{CpuiText, LaidDoc};
use crate::ui::anchor_overlay::{self, OverlayOutcome};

use super::bar::{cancel_overlay, labeled_field};
use super::command::{after_edit, toast_unsupported, with_editor};

const LINK_PANEL_WIDTH: f32 = 360.0;

/// 链接输入面板状态（三字段 + 模式；Enter/应用或移除，Esc/取消关闭）。
pub(crate) struct LinkEdit {
    pub(crate) text: String,
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) mode: LinkContextMode,
    pub(crate) ref_target: Option<String>,
    pub(crate) focus: bool,
}

impl From<LinkContext> for LinkEdit {
    fn from(context: LinkContext) -> Self {
        Self {
            text: context.text,
            url: context.url,
            title: context.title,
            mode: context.mode,
            ref_target: context.ref_target,
            focus: true,
        }
    }
}

fn finish_link_edit(app: &mut App, values: Option<(&str, &str, &str)>) -> bool {
    let result = app.rich_editor.editor.as_mut().map(|editor| match values {
        Some((text, url, title)) => editor.apply_link(Some(text), Some(url), Some(title)),
        None => editor.apply_link(None, None, None),
    });
    match result {
        Some(Ok(())) => {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            true
        }
        Some(Err(_)) => {
            toast_unsupported(app);
            false
        }
        None => false,
    }
}

/// 打开链接面板（上下文由核心按选区/光标计算；跨叶/代码块等拒绝并 toast）。
pub(crate) fn open_panel(app: &mut App) {
    let context = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| aimio_markdown::document::link_context(&editor.doc, &editor.selection));
    let Some(result) = context else {
        toast_unsupported(app);
        return;
    };
    match result {
        Ok(context) => {
            if let Some(editor) = app.rich_editor.editor.as_mut() {
                editor.clear_pending();
            }
            app.rich_editor.math_edit = None;
            app.rich_editor.lang_edit = None;
            app.rich_editor.callout_edit = None;
            app.rich_editor.focused = false;
            app.rich_editor.link_edit = Some(LinkEdit::from(context));
        }
        Err(_) => toast_unsupported(app),
    }
}

/// 光标/选区是否在已有链接内（右键菜单条件项「移除链接」可用性）。
pub(crate) fn caret_in_link(app: &App) -> bool {
    let Some(editor) = app.rich_editor.editor.as_ref() else {
        return false;
    };
    let selection = &editor.selection;
    if selection.is_empty() {
        return matches!(
            aimio_markdown::document::link_context(&editor.doc, selection),
            Ok(context) if context.mode == LinkContextMode::EditExisting
        );
    }
    // 非空选区：单叶内选区与链接 run 有交集即可移除（审计 36 Nice）。
    let (start, end) = editor.doc.ordered_selection(selection);
    if start.block != end.block || start.path != end.path {
        return false;
    }
    let Some(text) = editor.doc.text_at(&start) else {
        return false;
    };
    let Some(slice) = text.text.get(start.offset..end.offset) else {
        return false;
    };
    let trimmed = slice.trim();
    if trimmed.is_empty() {
        return false;
    }
    let trim_start = start.offset + (slice.len() - slice.trim_start().len());
    let trim_end = trim_start + trimmed.len();
    text.runs.iter().any(|run| {
        run.marks.link.is_some()
            && run.marks.inline.is_none()
            && run.range.end > trim_start
            && run.range.start < trim_end
    })
}

/// 移除选区/光标处链接（保留文字；一步撤销）。
pub(crate) fn remove_link(app: &mut App) -> bool {
    let ok = with_editor(app, |editor| editor.apply_link(None, None, None).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 链接编辑的锚点：选区包围盒，空选区取光标行，取不到退回内容列顶部（窗口坐标）。
pub(crate) fn anchor(
    laid: &LaidDoc,
    engine: &CpuiText<'_>,
    selection: &DocSelection,
    canvas: &Response,
    col_w: f32,
) -> Rect {
    let origin = canvas.rect();
    if !selection.is_empty() {
        let mut bounds: Option<(f32, f32, f32, f32)> = None;
        for rect in query::selection_rects(laid, engine, selection) {
            let (x0, y0) = (rect.x, rect.y);
            let (x1, y1) = (rect.x + rect.width, rect.y + rect.height);
            bounds = Some(match bounds {
                None => (x0, y0, x1, y1),
                Some((a, b, c, d)) => (a.min(x0), b.min(y0), c.max(x1), d.max(y1)),
            });
        }
        if let Some((x0, y0, x1, y1)) = bounds {
            return Rect::new(
                origin.x + x0,
                origin.y + y0,
                (x1 - x0).max(2.0),
                (y1 - y0).max(1.0),
            );
        }
    }
    if let Some(rect) = query::caret_rect(laid, engine, &selection.caret) {
        return Rect::new(
            origin.x + rect.x,
            origin.y + rect.y,
            rect.width.max(2.0),
            rect.height.max(1.0),
        );
    }
    Rect::new(origin.x, origin.y, col_w.max(1.0), 1.0)
}

/// 绘制链接编辑锚定浮层（在正文画布之后，不占正文流）。
pub(crate) fn render_panel(app: &mut App, ui: &mut Ui<'_>, anchor: Rect, progress: f32) {
    let Some(mut link) = app.rich_editor.link_edit.take() else {
        return;
    };
    let take_focus = link.focus;
    link.focus = false;
    let show_remove = matches!(link.mode, LinkContextMode::EditExisting);
    let text_label = t!("richtext-link-text-label");
    let text_placeholder = t!("richtext-link-text-placeholder");
    let url_label = t!("richtext-link-url-label");
    let url_placeholder = match &link.ref_target {
        Some(target) => t!("richtext-link-ref-placeholder", target = target.as_str()).to_string(),
        None => t!("richtext-link-placeholder").to_string(),
    };
    let title_label = t!("richtext-link-title-label");
    let title_placeholder = t!("richtext-link-title-placeholder");
    let apply_label = t!("richtext-link-apply");
    let remove_label = t!("richtext-link-remove-action");
    let cancel_label = t!("workspace-cancel");
    let mut submit = false;
    let mut remove = false;
    let mut cancel_button = false;
    let outcome = anchor_overlay::show(ui, anchor, LINK_PANEL_WIDTH, progress, |ui| {
        if labeled_field(ui, text_label, &mut link.text, text_placeholder, false) {
            submit = true;
        }
        if labeled_field(
            ui,
            url_label,
            &mut link.url,
            url_placeholder.as_str(),
            take_focus,
        ) {
            submit = true;
        }
        if labeled_field(ui, title_label, &mut link.title, title_placeholder, false) {
            submit = true;
        }
        ui.row().w_fill().items_center().gap(8).children(|ui| {
            if show_remove && ui.button(remove_label).small().clicked() {
                remove = true;
            }
            ui.spacer();
            if ui.button(cancel_label).ghost().small().clicked() {
                cancel_button = true;
            }
            if ui.button(apply_label).primary().small().clicked() {
                submit = true;
            }
        });
    });
    if cancel_button || matches!(outcome, OverlayOutcome::Dismissed) {
        cancel_overlay(app);
        return;
    }
    if remove {
        if finish_link_edit(app, None) {
            return;
        }
        link.focus = true;
        app.rich_editor.link_edit = Some(link);
        return;
    }
    if submit {
        let text_ok = !link.text.trim().is_empty();
        let url_required = matches!(link.mode, LinkContextMode::NewAtCaret);
        let url_ok = !url_required || !link.url.trim().is_empty();
        if !text_ok || !url_ok {
            app.message = Some(t!("richtext-link-text-required").to_string());
            link.focus = true;
            app.rich_editor.link_edit = Some(link);
            return;
        }
        if finish_link_edit(app, Some((&link.text, &link.url, &link.title))) {
            return;
        }
        link.focus = true;
    }
    app.rich_editor.link_edit = Some(link);
}
