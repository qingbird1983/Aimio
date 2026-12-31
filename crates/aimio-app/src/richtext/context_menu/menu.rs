//! 右键菜单状态收集、菜单项构建与命令执行（自 `context_menu.rs` 外移控体量）。

use aimio_i18n::t;
use aimio_markdown::document::{
    Align, BlockId, BlockKind, BlockTarget, FormatMark, InlineObject, InsertBlock, TableEdit,
};
use aimio_markdown::query;
use cpui::{IconName, Ui};

use crate::app::App;
use crate::ui::menu_system::Item;

use super::super::command::{after_edit, apply_format, run_block_target, run_insert, with_editor};
use super::super::command_choices::{self, Choice};
use super::super::{blocks, callout_bar, clipboard, inline_edit, lang_bar, links};
use super::{MenuGroup, RichCommand, render_group};

pub(super) struct MenuState {
    clipboard: Option<String>,
    can_paste: bool,
    can_undo: bool,
    can_redo: bool,
    has_selection: bool,
    has_editor: bool,
    can_format: bool,
    in_link: bool,
    undo: &'static str,
    redo: &'static str,
    cut: &'static str,
    copy: &'static str,
    paste: &'static str,
    select_all: &'static str,
    paste_plain: &'static str,
    bold: &'static str,
    italic: &'static str,
    strike: &'static str,
    highlight: &'static str,
    code: &'static str,
    link_label: String,
    remove_link_label: &'static str,
    convert_label: &'static str,
    insert_label: &'static str,
    convert_choices: Vec<Choice<BlockTarget>>,
    insert_choices: Vec<Choice<InsertBlock>>,
    undo_hint: Option<String>,
    redo_hint: Option<String>,
    cut_hint: Option<String>,
    copy_hint: Option<String>,
    paste_hint: Option<String>,
    select_hint: Option<String>,
    bold_hint: Option<String>,
    italic_hint: Option<String>,
    strike_hint: Option<String>,
    highlight_hint: Option<String>,
    code_hint: Option<String>,
    link_hint: Option<String>,
    code_ctx: Option<(BlockId, String, String)>,
    math_target: Option<aimio_markdown::document::DocPos>,
    table_ctx: Option<aimio_markdown::document::TableContext>,
    callout_ctx: Option<BlockId>,
    marker_pin: Option<Vec<std::ops::Range<usize>>>,
    marker_pin_label: Option<&'static str>,
}

pub(super) fn collect_menu_state(app: &App) -> MenuState {
    let clipboard = app.rich_editor.menu_clipboard.clone();
    let can_paste = clipboard.as_deref().is_some_and(|text| !text.is_empty());
    let (can_undo, can_redo, has_selection, has_editor) = match app.rich_editor.editor.as_ref() {
        Some(editor) => (
            editor.history.can_undo(),
            editor.history.can_redo(),
            !editor.doc_selection().is_empty(),
            true,
        ),
        None => (false, false, false, false),
    };
    let can_format = app.rich_editor.editor.as_ref().is_some_and(|editor| {
        query::caret::editable_selection(&editor.doc, &editor.doc_selection())
    });
    let (undo, redo) = (t!("menu-undo"), t!("menu-redo"));
    let (cut, copy, paste, select_all) = (
        t!("menu-cut"),
        t!("menu-copy"),
        t!("menu-paste"),
        t!("settings-select-all"),
    );
    let paste_plain = t!("richtext-menu-paste-plain");
    let (bold, italic, strike, highlight, code, link) = (
        crate::shell::shortcuts::label("bold"),
        crate::shell::shortcuts::label("italic"),
        crate::shell::shortcuts::label("strikethrough"),
        crate::shell::shortcuts::label("highlight"),
        crate::shell::shortcuts::label("inline-code"),
        crate::shell::shortcuts::label("link"),
    );
    let in_link = links::caret_in_link(app);
    let link_label = if in_link {
        t!("richtext-link-edit-action").to_string()
    } else {
        link.to_string()
    };
    let remove_link_label = t!("richtext-link-remove-action");
    let convert_label = t!("richtext-menu-convert");
    let insert_label = t!("richtext-menu-insert");
    let convert_choices = command_choices::convert_choices(app);
    let insert_choices = command_choices::insert_choices(app);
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
    let code_hint = crate::shell::menu::shortcut_text(&app.config, "inline-code");
    let link_hint = crate::shell::menu::shortcut_text(&app.config, "link");
    let code_ctx = app.rich_editor.menu_code.and_then(|id| {
        let editor = app.rich_editor.editor.as_ref()?;
        let block = editor.doc.find_block(id)?;
        let BlockKind::CodeBlock { lang } = &block.kind else {
            return None;
        };
        Some((
            id,
            lang.clone().unwrap_or_default(),
            block.text.text.clone(),
        ))
    });
    let math_target = app.rich_editor.menu_object.clone().and_then(|pos| {
        inline_edit::object_at(app, &pos)
            .filter(|object| matches!(object, InlineObject::Math(_)))
            .map(|_| pos)
    });
    let table_ctx = app.rich_editor.menu_table;
    let callout_ctx = app.rich_editor.menu_callout;
    let marker_pin = app.rich_editor.menu_pin.clone();
    let marker_pin_label = marker_pin.as_deref().map(|ranges| {
        if app.display.has_pin_for(ranges) {
            t!("richtext-marker-unpin")
        } else {
            t!("richtext-marker-pin")
        }
    });
    MenuState {
        clipboard,
        can_paste,
        can_undo,
        can_redo,
        has_selection,
        has_editor,
        can_format,
        in_link,
        undo,
        redo,
        cut,
        copy,
        paste,
        select_all,
        paste_plain,
        bold,
        italic,
        strike,
        highlight,
        code,
        link_label,
        remove_link_label,
        convert_label,
        insert_label,
        convert_choices,
        insert_choices,
        undo_hint,
        redo_hint,
        cut_hint,
        copy_hint,
        paste_hint,
        select_hint,
        bold_hint,
        italic_hint,
        strike_hint,
        highlight_hint,
        code_hint,
        link_hint,
        code_ctx,
        math_target,
        table_ctx,
        callout_ctx,
        marker_pin,
        marker_pin_label,
    }
}

pub(super) fn show_menu<'c>(
    m: &mut crate::ui::menu_system::MenuBuilder<'c, RichCommand>,
    expand: &'c mut Option<MenuGroup>,
    state: &'c MenuState,
) {
    let has_code = state.code_ctx.is_some();
    let has_math = state.math_target.is_some();
    let code_lang_label = t!("richtext-code-language-action");
    let code_copy_label = t!("richtext-code-copy-action");
    let callout_label = t!("richtext-callout-edit");
    let math_label = t!("richtext-inline-math-edit");
    m.item(
        Item::new(state.undo)
            .icon(IconName::Undo)
            .shortcut_if(state.undo_hint.clone())
            .disabled(!state.can_undo),
        RichCommand::Undo,
    );
    m.item(
        Item::new(state.redo)
            .icon(IconName::Redo)
            .shortcut_if(state.redo_hint.clone())
            .disabled(!state.can_redo),
        RichCommand::Redo,
    );
    m.separator();
    m.item(
        Item::new(state.cut)
            .icon(IconName::Scissors)
            .shortcut_if(state.cut_hint.clone())
            .disabled(!state.has_selection),
        RichCommand::Cut,
    );
    m.item(
        Item::new(state.copy)
            .icon(IconName::Copy)
            .shortcut_if(state.copy_hint.clone())
            .disabled(!state.has_selection),
        RichCommand::Copy,
    );
    m.item(
        Item::new(state.paste)
            .icon(IconName::Clipboard)
            .shortcut_if(state.paste_hint.clone())
            .disabled(!state.can_paste),
        RichCommand::Paste,
    );
    m.item(
        Item::new(state.paste_plain)
            .icon(IconName::Clipboard)
            .disabled(!state.can_paste),
        RichCommand::PastePlain,
    );
    m.item(
        Item::new(state.select_all)
            .icon(IconName::SquareCheck)
            .shortcut_if(state.select_hint.clone()),
        RichCommand::SelectAll,
    );
    m.separator();
    m.item(
        Item::new(state.bold)
            .icon(IconName::Bold)
            .shortcut_if(state.bold_hint.clone())
            .disabled(!state.can_format),
        RichCommand::Format(FormatMark::Bold),
    );
    m.item(
        Item::new(state.italic)
            .icon(IconName::Italic)
            .shortcut_if(state.italic_hint.clone())
            .disabled(!state.can_format),
        RichCommand::Format(FormatMark::Italic),
    );
    m.item(
        Item::new(state.strike)
            .icon(IconName::Strikethrough)
            .shortcut_if(state.strike_hint.clone())
            .disabled(!state.can_format),
        RichCommand::Format(FormatMark::Delete),
    );
    m.item(
        Item::new(state.highlight)
            .icon(IconName::Highlight)
            .shortcut_if(state.highlight_hint.clone())
            .disabled(!state.can_format),
        RichCommand::Format(FormatMark::Highlight),
    );
    m.item(
        Item::new(state.code)
            .icon(IconName::Code)
            .shortcut_if(state.code_hint.clone())
            .disabled(!state.can_format),
        RichCommand::Format(FormatMark::Code),
    );
    m.item(
        Item::new(state.link_label.as_str())
            .icon(IconName::ExternalLink)
            .shortcut_if(state.link_hint.clone())
            .disabled(!state.has_editor),
        RichCommand::Link,
    );
    if state.in_link {
        m.item(
            Item::new(state.remove_link_label).icon(IconName::Unlink),
            RichCommand::RemoveLink,
        );
    }
    if let Some(label) = state.marker_pin_label {
        m.separator();
        m.item(
            Item::new(label).icon(IconName::Pin),
            RichCommand::ToggleMarkerPin,
        );
    }
    m.separator();
    m.custom(|ui| {
        if let Some(target) = render_group(
            ui,
            expand,
            MenuGroup::Convert,
            state.convert_label,
            &state.convert_choices,
        ) {
            return Some(RichCommand::Convert(target));
        }
        render_group(
            ui,
            expand,
            MenuGroup::Insert,
            state.insert_label,
            &state.insert_choices,
        )
        .map(RichCommand::Insert)
    });
    if let Some(table) = state.table_ctx {
        m.separator();
        for (op, label) in [
            (
                TableEdit::InsertRowAbove,
                t!("richtext-table-row-above").to_string(),
            ),
            (
                TableEdit::InsertRowBelow,
                t!("richtext-table-row-below").to_string(),
            ),
            (
                TableEdit::DeleteRow,
                t!("richtext-table-row-delete").to_string(),
            ),
            (
                TableEdit::InsertColLeft,
                t!("richtext-table-col-left").to_string(),
            ),
            (
                TableEdit::InsertColRight,
                t!("richtext-table-col-right").to_string(),
            ),
            (
                TableEdit::DeleteCol,
                t!("richtext-table-col-delete").to_string(),
            ),
        ] {
            m.item(
                Item::new(label).disabled(!table.can(op)),
                RichCommand::TableEdit(op),
            );
        }
        m.separator();
        for (align, label) in [
            (Align::None, t!("richtext-table-align-none").to_string()),
            (Align::Left, t!("richtext-table-align-left").to_string()),
            (Align::Center, t!("richtext-table-align-center").to_string()),
            (Align::Right, t!("richtext-table-align-right").to_string()),
        ] {
            m.item(Item::new(label), RichCommand::TableAlign(align));
        }
    }
    if state.callout_ctx.is_some() {
        m.separator();
        m.item(
            Item::new(callout_label).icon(IconName::Lightbulb),
            RichCommand::EditCallout,
        );
    }
    if has_code {
        m.separator();
        m.item(
            Item::new(code_lang_label).icon(IconName::Code),
            RichCommand::CodeLanguage,
        );
        m.item(
            Item::new(code_copy_label).icon(IconName::Copy),
            RichCommand::CopyCode,
        );
    }
    if has_math {
        m.separator();
        m.item(
            Item::new(math_label).icon(IconName::Sigma),
            RichCommand::EditMath,
        );
    }
}

pub(super) fn apply_command(
    app: &mut App,
    ui: &mut Ui<'_>,
    command: RichCommand,
    state: &MenuState,
) -> bool {
    let mut changed = false;
    match command {
        RichCommand::Undo => changed = with_editor(app, |editor| editor.undo()),
        RichCommand::Redo => changed = with_editor(app, |editor| editor.redo()),
        RichCommand::Cut => changed = clipboard::copy_selection(app, ui, true),
        RichCommand::Copy => {
            let _ = clipboard::copy_selection(app, ui, false);
        }
        RichCommand::Paste => {
            if let Some(text) = state.clipboard.as_deref()
                && clipboard::paste_clipboard(app, text, false)
            {
                after_edit(app, true);
            }
        }
        RichCommand::PastePlain => {
            if let Some(text) = state.clipboard.as_deref()
                && clipboard::paste_clipboard(app, text, true)
            {
                after_edit(app, true);
            }
        }
        RichCommand::SelectAll => {
            let _ = with_editor(app, |editor| {
                editor.select_all();
                true
            });
        }
        RichCommand::Format(mark) => {
            let _ = apply_format(app, mark);
        }
        RichCommand::Link => links::open_panel(app),
        RichCommand::RemoveLink => {
            let _ = links::remove_link(app);
        }
        RichCommand::Convert(target) => {
            let _ = run_block_target(app, target);
        }
        RichCommand::Insert(block) => {
            let _ = run_insert(app, block);
        }
        RichCommand::CodeLanguage => {
            if let Some((block, lang, _)) = &state.code_ctx {
                lang_bar::open(app, *block, lang.clone());
            }
        }
        RichCommand::CopyCode => {
            if let Some((_, _, text)) = &state.code_ctx {
                ui.copy_text(text.clone());
            }
        }
        RichCommand::TableEdit(op) => {
            if let Some(table) = state.table_ctx {
                changed = blocks::run_table_edit(app, table, op);
            }
        }
        RichCommand::TableAlign(align) => {
            if let Some(table) = state.table_ctx {
                changed = blocks::run_table_edit(app, table, TableEdit::SetAlign(align));
            }
        }
        RichCommand::EditCallout => {
            if let Some(block) = state.callout_ctx {
                callout_bar::open(app, block);
            }
        }
        RichCommand::EditMath => {
            if let Some(pos) = &state.math_target {
                inline_edit::open_at(app, pos.clone());
            }
        }
        RichCommand::ToggleMarkerPin => {
            if let Some(ranges) = state.marker_pin.as_deref() {
                if app.display.has_pin_for(ranges) {
                    app.display.unpin_reveal_ranges(ranges);
                } else {
                    app.display.pin_reveal_ranges(ranges);
                }
            }
        }
    }
    changed
}
