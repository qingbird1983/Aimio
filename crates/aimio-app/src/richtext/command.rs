//! W3/W4 编辑页命令：格式快捷键分流、链接/代码语言/行内对象输入面板、W1
//! 块转换/插入、链接面板升级与输入失败 toast。

use aimio_i18n::t;
use aimio_richtext::{
    BlockId, BlockTarget, DocPos, FormatMark, InsertBlock, PlacePath, RichEditor,
};
use cpui::{Key, Ui};

use crate::app::App;

pub(crate) use super::link_panel::{LinkEdit, caret_in_link, open_link_panel, render_link_panel};

/// 代码块语言输入面板状态（右键菜单打开，Enter/应用改围栏语言）。
pub(crate) struct LangEdit {
    pub(crate) block: BlockId,
    pub(crate) value: String,
    pub(crate) focus: bool,
}

/// 行内图片 alt/url 轻量编辑面板。
pub(crate) struct ImageEdit {
    pub(crate) block: BlockId,
    pub(crate) path: PlacePath,
    pub(crate) offset: usize,
    pub(crate) url: String,
    pub(crate) alt: String,
    pub(crate) focus: bool,
}

/// 行内公式 TeX 编辑面板。
pub(crate) struct MathEdit {
    pub(crate) block: BlockId,
    pub(crate) path: PlacePath,
    pub(crate) offset: usize,
    pub(crate) tex: String,
    pub(crate) focus: bool,
}

pub(crate) fn with_editor(app: &mut App, action: impl FnOnce(&mut RichEditor) -> bool) -> bool {
    let Some(editor) = app.rich_editor.editor.as_mut() else {
        return false;
    };
    action(editor)
}

pub(crate) fn after_edit(app: &mut App, changed: bool) {
    if changed {
        app.sync_rich_to_app();
        app.rich_editor.follow = true;
        app.rich_editor.preferred_x = None;
    }
}

pub(crate) fn toast_unsupported(app: &mut App) {
    app.message = Some(t!("richtext-edit-unsupported").to_string());
}

pub(crate) fn apply_format(app: &mut App, mark: FormatMark) -> bool {
    let outcome = app.rich_editor.editor.as_mut().map(|editor| {
        if editor.selection.is_empty() {
            editor.toggle_pending(mark);
            Ok(false)
        } else {
            editor.toggle_format(mark).map(|()| true)
        }
    });
    match outcome {
        Some(Ok(changed)) => {
            after_edit(app, changed);
            true
        }
        Some(Err(_)) => {
            toast_unsupported(app);
            false
        }
        None => false,
    }
}

/// 格式快捷键入口：仅编辑页聚焦时生效（源码编辑器走原包裹逻辑）。
pub(crate) fn toggle_format_shortcut(app: &mut App, mark: FormatMark) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    let _ = apply_format(app, mark);
}

/// 块转换快捷键入口：仅编辑页聚焦时生效（默认未绑定，可在设置页录制）。
pub(crate) fn convert_block_shortcut(app: &mut App, target: BlockTarget) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    let _ = run_block_target(app, target);
}

pub(crate) fn run_block_target(app: &mut App, target: BlockTarget) -> bool {
    let ok = with_editor(app, |editor| editor.set_block_kind(target, None).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

pub(crate) fn run_insert(app: &mut App, block: InsertBlock) -> bool {
    let ok = with_editor(app, |editor| editor.insert_block(block, None).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

pub(crate) fn remove_link(app: &mut App) -> bool {
    let ok = with_editor(app, |editor| editor.apply_link(None, None, None).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

pub(crate) fn paste_plain(app: &mut App, text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let ok = with_editor(app, |editor| editor.paste(text).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 链接快捷键入口：仅编辑页聚焦时打开 URL 面板。
pub(crate) fn open_link_shortcut(app: &mut App) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    open_link_panel(app);
}

/// 代码块语言输入条（每帧在 canvas 前渲染）。
pub(crate) fn render_lang_panel(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.rich_editor.lang_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut cancel = escape;
    let label = t!("richtext-code-language-label");
    let placeholder = t!("richtext-code-language-placeholder");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    ui.row()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            let mut input = ui
                .text_input(&mut edit.value)
                .placeholder(placeholder)
                .aria_label(label)
                .w(220);
            if edit.focus {
                input = input.autofocus();
                edit.focus = false;
            }
            if input.submitted() {
                submit = true;
            }
            if ui.button(apply_label).small().clicked() {
                submit = true;
            }
            if ui.button(cancel_label).ghost().small().clicked() {
                cancel = true;
            }
        });
    if cancel {
        app.rich_editor.refocus = true;
        return;
    }
    if submit {
        let ok = with_editor(app, |editor| {
            editor
                .set_code_language(edit.block, Some(edit.value.as_str()))
                .is_ok()
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
    }
    app.rich_editor.lang_edit = Some(edit);
}

/// 行内图片 alt/url 编辑条（右键菜单打开）。
pub(crate) fn render_image_panel(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.rich_editor.image_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut cancel = escape;
    let label = t!("richtext-image-label");
    let url_placeholder = t!("richtext-image-url-placeholder");
    let alt_placeholder = t!("richtext-image-alt-placeholder");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    ui.row()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            let mut url = ui
                .text_input(&mut edit.url)
                .placeholder(url_placeholder)
                .aria_label(url_placeholder)
                .w(200);
            if edit.focus {
                url = url.autofocus();
                edit.focus = false;
            }
            if url.submitted() {
                submit = true;
            }
            let alt = ui
                .text_input(&mut edit.alt)
                .placeholder(alt_placeholder)
                .aria_label(alt_placeholder)
                .w(140);
            if alt.submitted() {
                submit = true;
            }
            if ui.button(apply_label).small().clicked() {
                submit = true;
            }
            if ui.button(cancel_label).ghost().small().clicked() {
                cancel = true;
            }
        });
    if cancel {
        app.rich_editor.refocus = true;
        return;
    }
    if submit {
        let pos = DocPos {
            block: edit.block,
            path: edit.path.clone(),
            offset: edit.offset,
        };
        let ok = with_editor(app, |editor| {
            editor.set_inline_image(&pos, &edit.url, &edit.alt).is_ok()
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
    }
    app.rich_editor.image_edit = Some(edit);
}

/// 行内公式 TeX 编辑条（右键菜单打开）。
pub(crate) fn render_math_panel(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.rich_editor.math_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut cancel = escape;
    let label = t!("richtext-inline-math-label");
    let placeholder = t!("richtext-inline-math-placeholder");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    ui.row()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            let mut input = ui
                .text_input(&mut edit.tex)
                .placeholder(placeholder)
                .aria_label(label)
                .w(260);
            if edit.focus {
                input = input.autofocus();
                edit.focus = false;
            }
            if input.submitted() {
                submit = true;
            }
            if ui.button(apply_label).small().clicked() {
                submit = true;
            }
            if ui.button(cancel_label).ghost().small().clicked() {
                cancel = true;
            }
        });
    if cancel {
        app.rich_editor.refocus = true;
        return;
    }
    if submit {
        let pos = DocPos {
            block: edit.block,
            path: edit.path.clone(),
            offset: edit.offset,
        };
        let ok = with_editor(app, |editor| {
            editor.set_inline_math(&pos, &edit.tex).is_ok()
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
    }
    app.rich_editor.math_edit = Some(edit);
}
