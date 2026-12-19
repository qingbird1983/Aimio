//! 编辑页链接面板：非空选区新建、空选区光标新建、光标在链接内回显/修改/移除。

use aimio_i18n::t;
use aimio_richtext::{DocPos, LinkTarget, RichText};
use cpui::{Key, Ui};

use crate::app::App;

use super::command::{after_edit, toast_unsupported};
use super::display::DisplayKind;
use super::geometry;

/// 链接面板模式：非空选区新建、空选区新建、光标处已有链接编辑/移除。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkMode {
    NewSelected,
    NewAtCaret,
    EditExisting,
}

/// 链接输入面板状态（三字段 + 模式；Enter/应用或移除，Esc/取消关闭）。
pub(crate) struct LinkEdit {
    pub(crate) text: String,
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) mode: LinkMode,
    pub(crate) ref_target: Option<String>,
    pub(crate) focus: bool,
}

fn is_code_at(app: &App, pos: &DocPos) -> bool {
    geometry::find_display_block(&app.rich_editor, pos)
        .and_then(|index| app.rich_editor.blocks.get(index))
        .is_some_and(|block| block.kind == DisplayKind::Code)
}

fn link_fields(target: Option<LinkTarget>) -> (String, String, Option<String>) {
    match target {
        Some(LinkTarget::Inline { url, title }) => (url, title.unwrap_or_default(), None),
        Some(LinkTarget::Ref { identifier, .. }) => {
            (String::new(), String::new(), Some(identifier))
        }
        None => (String::new(), String::new(), None),
    }
}

fn link_covering(leaf: &RichText, offset: usize) -> Option<LinkTarget> {
    leaf.runs
        .iter()
        .find(|run| {
            run.marks.link.is_some()
                && run.marks.inline.is_none()
                && run.range.start <= offset
                && offset <= run.range.end
        })
        .and_then(|run| run.marks.link.clone())
}

fn build_link_edit(app: &App) -> Result<LinkEdit, ()> {
    let editor = app.rich_editor.editor.as_ref().ok_or(())?;
    let selection = &editor.selection;
    if editor.doc.blocks.is_empty() {
        return if selection.is_empty() {
            Ok(LinkEdit {
                text: String::new(),
                url: String::new(),
                title: String::new(),
                mode: LinkMode::NewAtCaret,
                ref_target: None,
                focus: true,
            })
        } else {
            Err(())
        };
    }
    if !selection.is_empty() {
        let (start, end) = editor.doc.ordered_selection(selection);
        if start.block != end.block || start.path != end.path || is_code_at(app, &start) {
            return Err(());
        }
        let leaf = editor.doc.text_at(&start).ok_or(())?;
        let slice = leaf.text.get(start.offset..end.offset).ok_or(())?;
        let trimmed = slice.trim();
        if trimmed.is_empty() {
            return Err(());
        }
        let trim_start = start.offset + (slice.len() - slice.trim_start().len());
        let trim_end = trim_start + trimmed.len();
        if leaf.runs.iter().any(|run| {
            run.range.end > trim_start && run.range.start < trim_end && run.marks.inline.is_some()
        }) {
            return Err(());
        }
        let target = leaf
            .runs
            .iter()
            .find(|run| {
                run.marks.link.is_some()
                    && run.marks.inline.is_none()
                    && run.range.start <= trim_start
                    && trim_start < run.range.end
            })
            .and_then(|run| run.marks.link.clone());
        let (url, title, ref_target) = link_fields(target);
        return Ok(LinkEdit {
            text: trimmed.to_owned(),
            url,
            title,
            mode: LinkMode::NewSelected,
            ref_target,
            focus: true,
        });
    }
    let caret = &selection.caret;
    if is_code_at(app, caret) {
        return Err(());
    }
    let leaf = editor.doc.text_at(caret).ok_or(())?;
    let target = link_covering(leaf, caret.offset);
    if let Some(link) = target {
        let run = leaf
            .runs
            .iter()
            .find(|run| {
                run.marks.link.is_some()
                    && run.marks.inline.is_none()
                    && run.range.start <= caret.offset
                    && caret.offset <= run.range.end
            })
            .ok_or(())?;
        let text = leaf.text.get(run.range.clone()).ok_or(())?;
        let (url, title, ref_target) = link_fields(Some(link));
        return Ok(LinkEdit {
            text: text.to_owned(),
            url,
            title,
            mode: LinkMode::EditExisting,
            ref_target,
            focus: true,
        });
    }
    Ok(LinkEdit {
        text: String::new(),
        url: String::new(),
        title: String::new(),
        mode: LinkMode::NewAtCaret,
        ref_target: None,
        focus: true,
    })
}

pub(crate) fn open_link_panel(app: &mut App) {
    match build_link_edit(app) {
        Ok(link) => {
            if let Some(editor) = app.rich_editor.editor.as_mut() {
                editor.clear_pending();
            }
            app.rich_editor.link_edit = Some(link);
        }
        Err(()) => toast_unsupported(app),
    }
}

/// 右键菜单条件项：空选区光标是否位于某个链接 run 内。
pub(crate) fn caret_in_link(app: &App) -> bool {
    let state = &app.rich_editor;
    let Some(editor) = state.editor.as_ref() else {
        return false;
    };
    if !editor.selection.is_empty() {
        return false;
    }
    let caret = &editor.selection.caret;
    if is_code_at(app, caret) {
        return false;
    }
    editor.doc.text_at(caret).is_some_and(|leaf| {
        leaf.runs.iter().any(|run| {
            run.marks.link.is_some()
                && run.marks.inline.is_none()
                && run.range.start <= caret.offset
                && caret.offset <= run.range.end
        })
    })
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

/// 编辑页顶部链接输入条（每帧在 canvas 前渲染）。
pub(crate) fn render_link_panel(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut link) = app.rich_editor.link_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut remove = false;
    let mut cancel = escape;
    let take_focus = link.focus;
    link.focus = false;
    let show_remove = matches!(link.mode, LinkMode::EditExisting);
    let label = t!("settings-editor-selection-link");
    let text_label = t!("richtext-link-text-label");
    let text_placeholder = t!("richtext-link-text-placeholder");
    let url_label = t!("richtext-link-url-label");
    let url_placeholder = match &link.ref_target {
        Some(target) => t!("richtext-link-ref-placeholder", target = target.as_str()),
        None => t!("richtext-link-placeholder").to_string(),
    };
    let title_label = t!("richtext-link-title-label");
    let title_placeholder = t!("richtext-link-title-placeholder");
    let apply_label = t!("richtext-link-apply");
    let remove_label = t!("richtext-link-remove-action");
    let cancel_label = t!("workspace-cancel");
    ui.flow()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            let text_input = ui
                .text_input(&mut link.text)
                .placeholder(text_placeholder)
                .aria_label(text_label)
                .w(150);
            if text_input.submitted() {
                submit = true;
            }
            let mut url_input = ui
                .text_input(&mut link.url)
                .placeholder(url_placeholder.as_str())
                .aria_label(url_label)
                .w(220);
            if take_focus {
                url_input = url_input.autofocus();
            }
            if url_input.submitted() {
                submit = true;
            }
            let title_input = ui
                .text_input(&mut link.title)
                .placeholder(title_placeholder)
                .aria_label(title_label)
                .w(150);
            if title_input.submitted() {
                submit = true;
            }
            if ui.button(apply_label).small().clicked() {
                submit = true;
            }
            if show_remove && ui.button(remove_label).small().clicked() {
                remove = true;
            }
            if ui.button(cancel_label).ghost().small().clicked() {
                cancel = true;
            }
        });
    if cancel {
        if let Some(editor) = app.rich_editor.editor.as_mut() {
            editor.clear_pending();
        }
        app.rich_editor.refocus = true;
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
        let url_required = matches!(link.mode, LinkMode::NewAtCaret);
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
