//! W3 格式命令、链接输入面板与编辑页右键菜单。

use aimio_i18n::t;
use aimio_richtext::{FormatMark, RichEditor};
use cpui::{IconName, Key, Response, Ui};

use crate::app::App;
use crate::ui::menu_system::Item;

/// 链接输入面板状态（Enter/应用写入选区链接，Esc/取消关闭）。
pub(crate) struct LinkEdit {
    pub(crate) url: String,
    pub(crate) focus: bool,
}

#[derive(Clone, Copy)]
enum RichCommand {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Format(FormatMark),
    Link,
}

fn with_editor(app: &mut App, action: impl FnOnce(&mut RichEditor) -> bool) -> bool {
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

fn apply_format(app: &mut App, mark: FormatMark) -> bool {
    let ok = with_editor(app, |editor| editor.toggle_format(mark).is_ok());
    after_edit(app, ok);
    ok
}

/// 格式快捷键入口：仅编辑页聚焦时生效（源码编辑器走原包裹逻辑）。
pub(crate) fn toggle_format_shortcut(app: &mut App, mark: FormatMark) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    let _ = apply_format(app, mark);
}

/// 链接快捷键入口：仅编辑页聚焦且选区非空时打开 URL 面板。
pub(crate) fn open_link_shortcut(app: &mut App) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    open_link_panel(app);
}

fn open_link_panel(app: &mut App) {
    let Some(editor) = app.rich_editor.editor.as_ref() else {
        return;
    };
    if editor.selection.is_empty() {
        return;
    }
    app.rich_editor.link_edit = Some(LinkEdit {
        url: String::new(),
        focus: true,
    });
}

/// 编辑页顶部链接输入条（每帧在 canvas 前渲染）。
pub(crate) fn render_link_panel(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut link) = app.rich_editor.link_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut cancel = escape;
    let label = t!("settings-editor-selection-link");
    let placeholder = t!("richtext-link-placeholder");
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
            let mut input = ui.text_input(&mut link.url).placeholder(placeholder).w(280);
            if link.focus {
                input = input.autofocus();
                link.focus = false;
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
            editor.set_link(Some(link.url.as_str())).is_ok()
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
    }
    app.rich_editor.link_edit = Some(link);
}

/// 编辑页右键菜单（共享 `ui::menu_system::context`）：编辑/格式/链接命令。
pub(crate) fn context_menu(app: &mut App, ui: &mut Ui<'_>, canvas: &Response) {
    let is_open = app.menu.is_open_on(canvas);
    let opening = !is_open && canvas.secondary_clicked();
    if !is_open && !opening {
        app.rich_editor.menu_clipboard = None;
        return;
    }
    if opening {
        app.rich_editor.menu_clipboard = ui.clipboard_text();
    }
    let clipboard = app.rich_editor.menu_clipboard.clone();
    let can_paste = clipboard.as_deref().is_some_and(|text| !text.is_empty());
    let (can_undo, can_redo, has_selection) = match app.rich_editor.editor.as_ref() {
        Some(editor) => (
            editor.history.can_undo(),
            editor.history.can_redo(),
            !editor.selection.is_empty(),
        ),
        None => (false, false, false),
    };
    let (undo, redo) = (t!("menu-undo"), t!("menu-redo"));
    let (cut, copy, paste, select_all) = (
        t!("menu-cut"),
        t!("menu-copy"),
        t!("menu-paste"),
        t!("settings-select-all"),
    );
    let (bold, italic, strike, highlight, code, link) = (
        t!("settings-editor-selection-bold"),
        t!("settings-editor-selection-italic"),
        t!("settings-editor-selection-strike"),
        t!("settings-editor-selection-highlight"),
        t!("settings-editor-selection-code"),
        t!("settings-editor-selection-link"),
    );
    let undo_hint = Some(cpui::Shortcut::command('z').to_string());
    let redo_hint = Some(cpui::Shortcut::command('z').shift().to_string());
    let cut_hint = Some(cpui::Shortcut::command('x').to_string());
    let copy_hint = Some(cpui::Shortcut::command('c').to_string());
    let paste_hint = Some(cpui::Shortcut::command('v').to_string());
    let select_hint = Some(cpui::Shortcut::command('a').to_string());
    let bold_hint = crate::shell::menu::shortcut_text(&app.config, "bold");
    let italic_hint = crate::shell::menu::shortcut_text(&app.config, "italic");
    let strike_hint = crate::shell::menu::shortcut_text(&app.config, "strikethrough");
    let highlight_hint = crate::shell::menu::shortcut_text(&app.config, "highlight");
    let code_hint = crate::shell::menu::shortcut_text(&app.config, "inline_code");
    let link_hint = crate::shell::menu::shortcut_text(&app.config, "link");
    let can_format = has_selection;
    let chosen = crate::ui::menu_system::context(ui, &mut app.menu, canvas, |m| {
        m.item(
            Item::new(undo)
                .icon(IconName::Undo)
                .shortcut_if(undo_hint)
                .disabled(!can_undo),
            RichCommand::Undo,
        );
        m.item(
            Item::new(redo)
                .icon(IconName::Redo)
                .shortcut_if(redo_hint)
                .disabled(!can_redo),
            RichCommand::Redo,
        );
        m.separator();
        m.item(
            Item::new(cut)
                .icon(IconName::Scissors)
                .shortcut_if(cut_hint)
                .disabled(!has_selection),
            RichCommand::Cut,
        );
        m.item(
            Item::new(copy)
                .icon(IconName::Copy)
                .shortcut_if(copy_hint)
                .disabled(!has_selection),
            RichCommand::Copy,
        );
        m.item(
            Item::new(paste)
                .icon(IconName::Clipboard)
                .shortcut_if(paste_hint)
                .disabled(!can_paste),
            RichCommand::Paste,
        );
        m.item(
            Item::new(select_all)
                .icon(IconName::SquareCheck)
                .shortcut_if(select_hint),
            RichCommand::SelectAll,
        );
        m.separator();
        m.item(
            Item::new(bold)
                .icon(IconName::Bold)
                .shortcut_if(bold_hint)
                .disabled(!can_format),
            RichCommand::Format(FormatMark::Bold),
        );
        m.item(
            Item::new(italic)
                .icon(IconName::Italic)
                .shortcut_if(italic_hint)
                .disabled(!can_format),
            RichCommand::Format(FormatMark::Italic),
        );
        m.item(
            Item::new(strike)
                .icon(IconName::Strikethrough)
                .shortcut_if(strike_hint)
                .disabled(!can_format),
            RichCommand::Format(FormatMark::Delete),
        );
        m.item(
            Item::new(highlight)
                .icon(IconName::Highlight)
                .shortcut_if(highlight_hint)
                .disabled(!can_format),
            RichCommand::Format(FormatMark::Highlight),
        );
        m.item(
            Item::new(code)
                .icon(IconName::Code)
                .shortcut_if(code_hint)
                .disabled(!can_format),
            RichCommand::Format(FormatMark::Code),
        );
        m.item(
            Item::new(link)
                .icon(IconName::ExternalLink)
                .shortcut_if(link_hint)
                .disabled(!can_format),
            RichCommand::Link,
        );
    });
    let Some(command) = chosen else {
        return;
    };
    app.rich_editor.menu_clipboard = None;
    let mut changed = false;
    match command {
        RichCommand::Undo => changed = with_editor(app, |editor| editor.undo()),
        RichCommand::Redo => changed = with_editor(app, |editor| editor.redo()),
        RichCommand::Cut => changed = super::input::copy_selection(app, ui, true),
        RichCommand::Copy => {
            let _ = super::input::copy_selection(app, ui, false);
        }
        RichCommand::Paste => {
            if let Some(text) = clipboard.as_deref() {
                changed = with_editor(app, |editor| editor.paste(text).is_ok());
            }
        }
        RichCommand::SelectAll => {
            let _ = with_editor(app, |editor| {
                editor.select_all();
                true
            });
        }
        RichCommand::Format(mark) => changed = apply_format(app, mark),
        RichCommand::Link => open_link_panel(app),
    }
    if changed {
        after_edit(app, true);
    }
    ui.request_repaint();
}
