//! 编辑页右键菜单：编辑/格式/链接/表格行列与对齐/代码语言/行内对象命令（W3/W4）。

use aimio_i18n::t;
use aimio_richtext::{
    BlockId, BlockTarget, CalloutKind as ModelCalloutKind, FormatMark, InlineObject, InsertBlock,
    TableEdit,
};
use cpui::{IconName, Response, Ui};

use crate::app::App;
use crate::ui::menu_system::Item;

use super::command::{
    LangEdit, after_edit, apply_format, caret_in_link, open_link_panel, remove_link,
    run_block_target, run_insert, with_editor,
};
use super::{callout_panel, geometry, inline_panels, menu_groups};

/// 编辑页右键菜单内可展开分组。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuGroup {
    Convert,
    Insert,
    Callout,
}

fn inline_target(app: &App, want_math: bool) -> Option<(aimio_richtext::DocPos, InlineObject)> {
    let state = &app.rich_editor;
    let editor = state.editor.as_ref()?;
    let index = geometry::find_display_block(state, &editor.selection.caret)?;
    let block = state.blocks.get(index)?;
    let offset = editor.selection.caret.offset.min(block.text.len());
    let is_match = |object: &InlineObject| {
        matches!(
            (object, want_math),
            (InlineObject::Math(_), true)
                | (
                    InlineObject::Image { .. } | InlineObject::ImageRef { .. },
                    false
                )
        )
    };
    let mut best: Option<(&aimio_richtext::Run, u8)> = None;
    for run in &block.runs {
        let Some(object) = run.marks.inline.as_ref().filter(|object| is_match(object)) else {
            continue;
        };
        let _ = object;
        let rank = u8::from(!(run.range.start <= offset && offset <= run.range.end));
        if best.is_none_or(|(_, current)| rank < current) {
            best = Some((run, rank));
        }
    }
    let (run, _) = best?;
    let object = run.marks.inline.clone()?;
    Some((
        aimio_richtext::DocPos {
            block: block.id,
            path: block.path.clone(),
            offset: run.range.start,
        },
        object,
    ))
}

#[derive(Clone, Copy)]
struct TableContext {
    block: BlockId,
    row: usize,
    col: usize,
    cols: usize,
}

fn row_is_header(ctx: Option<TableContext>) -> bool {
    ctx.is_some_and(|ctx| ctx.row == 0)
}

fn col_is_only(ctx: Option<TableContext>) -> bool {
    ctx.is_some_and(|ctx| ctx.cols <= 1)
}

#[derive(Clone, Copy)]
enum RichCommand {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PastePlain,
    SelectAll,
    Format(FormatMark),
    Link,
    RemoveLink,
    Convert(BlockTarget),
    Insert(InsertBlock),
    Table(TableEdit),
    CodeLanguage,
    CopyCode,
    EditImage,
    EditMath,
    EditCallout(BlockId),
    ConvertCallout(BlockId, ModelCalloutKind),
}

/// 编辑页右键菜单（共享 `ui::menu_system::context`）：编辑/格式/链接/表格/代码语言命令。
pub(crate) fn context_menu(app: &mut App, ui: &mut Ui<'_>, canvas: &Response) {
    let is_open = app.menu.is_open_on(canvas);
    let opening = !is_open && canvas.secondary_clicked();
    if !is_open && !opening {
        app.rich_editor.menu_clipboard = None;
        app.rich_editor.menu_expand = None;
        return;
    }
    if opening {
        app.rich_editor.menu_clipboard = ui.clipboard_text();
        app.rich_editor.menu_expand = None;
    }
    let clipboard = app.rich_editor.menu_clipboard.clone();
    let can_paste = clipboard.as_deref().is_some_and(|text| !text.is_empty());
    let (can_undo, can_redo, has_selection, has_editor) = match app.rich_editor.editor.as_ref() {
        Some(editor) => (
            editor.history.can_undo(),
            editor.history.can_redo(),
            !editor.selection.is_empty(),
            true,
        ),
        None => (false, false, false, false),
    };
    let (undo, redo) = (t!("menu-undo"), t!("menu-redo"));
    let (cut, copy, paste, select_all) = (
        t!("menu-cut"),
        t!("menu-copy"),
        t!("menu-paste"),
        t!("settings-select-all"),
    );
    let paste_plain_label = t!("richtext-menu-paste-plain");
    let (bold, italic, strike, highlight, code, link) = (
        t!("settings-editor-selection-bold"),
        t!("settings-editor-selection-italic"),
        t!("settings-editor-selection-strike"),
        t!("settings-editor-selection-highlight"),
        t!("settings-editor-selection-code"),
        t!("settings-editor-selection-link"),
    );
    let in_link = caret_in_link(app);
    let link_label = if in_link {
        t!("richtext-link-edit-action")
    } else {
        link
    };
    let remove_link_label = t!("richtext-link-remove-action");
    let convert_label = t!("richtext-menu-convert");
    let insert_label = t!("richtext-menu-insert");
    let convert_choices = menu_groups::convert_choices(app);
    let insert_choices = menu_groups::insert_choices(app);
    let mut expand = app.rich_editor.menu_expand;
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
    let can_format = has_editor;
    let table_ctx = app.rich_editor.editor.as_ref().and_then(|editor| {
        let (block, row, col, cols) =
            geometry::current_table_cell(&app.rich_editor, &editor.selection.caret)?;
        Some(TableContext {
            block,
            row,
            col,
            cols,
        })
    });
    let code_ctx = app.rich_editor.editor.as_ref().and_then(|editor| {
        let state = &app.rich_editor;
        let index = geometry::find_display_block(state, &editor.selection.caret)?;
        let block = state.blocks.get(index)?;
        (block.kind == super::display::DisplayKind::Code).then(|| {
            (
                block.own_id,
                block.code_lang.clone().unwrap_or_default(),
                block.text.clone(),
            )
        })
    });
    let callout_id = callout_panel::caret_callout_id(app);
    let quote_id = callout_panel::caret_quote_id(app);
    let table_labels = (
        t!("richtext-table-row-above"),
        t!("richtext-table-row-below"),
        t!("richtext-table-row-delete"),
        t!("richtext-table-col-left"),
        t!("richtext-table-col-right"),
        t!("richtext-table-col-delete"),
    );
    let align_labels = (
        t!("richtext-table-align-none"),
        t!("richtext-table-align-left"),
        t!("richtext-table-align-center"),
        t!("richtext-table-align-right"),
    );
    let code_lang_label = t!("richtext-code-language-action");
    let code_copy_label = t!("richtext-code-copy-action");
    let callout_edit_label = t!("richtext-callout-edit");
    let callout_convert_label = t!("richtext-callout-convert");
    let callout_choices = menu_groups::callout_choices();
    let image_target = inline_target(app, false);
    let math_target = inline_target(app, true);
    let image_label = t!("richtext-image-edit");
    let math_label = t!("richtext-inline-math-edit");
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
            Item::new(paste_plain_label)
                .icon(IconName::Clipboard)
                .disabled(!can_paste),
            RichCommand::PastePlain,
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
            Item::new(link_label)
                .icon(IconName::ExternalLink)
                .shortcut_if(link_hint)
                .disabled(!has_editor),
            RichCommand::Link,
        );
        if in_link {
            m.item(
                Item::new(remove_link_label).icon(IconName::Unlink),
                RichCommand::RemoveLink,
            );
        }
        m.separator();
        m.custom(|ui| {
            if let Some(target) = menu_groups::render_group(
                ui,
                &mut expand,
                MenuGroup::Convert,
                convert_label,
                &convert_choices,
            ) {
                return Some(RichCommand::Convert(target));
            }
            if let Some(kind) = menu_groups::render_group(
                ui,
                &mut expand,
                MenuGroup::Insert,
                insert_label,
                &insert_choices,
            ) {
                return Some(RichCommand::Insert(kind));
            }
            if let Some(quote) = quote_id {
                return menu_groups::render_group(
                    ui,
                    &mut expand,
                    MenuGroup::Callout,
                    callout_convert_label,
                    &callout_choices,
                )
                .map(|kind| RichCommand::ConvertCallout(quote, kind));
            }
            None
        });
        if let Some(id) = callout_id {
            m.item(
                Item::new(callout_edit_label).icon(IconName::Lightbulb),
                RichCommand::EditCallout(id),
            );
        }
        if table_ctx.is_some() {
            m.separator();
            let (above, below, delete_row, left, right, delete_col) = table_labels;
            m.item(
                Item::new(above)
                    .icon(IconName::Plus)
                    .disabled(row_is_header(table_ctx)),
                RichCommand::Table(TableEdit::InsertRowAbove),
            );
            m.item(
                Item::new(below).icon(IconName::Plus),
                RichCommand::Table(TableEdit::InsertRowBelow),
            );
            m.item(
                Item::new(delete_row)
                    .icon(IconName::Minus)
                    .disabled(row_is_header(table_ctx)),
                RichCommand::Table(TableEdit::DeleteRow),
            );
            m.item(
                Item::new(left).icon(IconName::Plus),
                RichCommand::Table(TableEdit::InsertColLeft),
            );
            m.item(
                Item::new(right).icon(IconName::Plus),
                RichCommand::Table(TableEdit::InsertColRight),
            );
            m.item(
                Item::new(delete_col)
                    .icon(IconName::Minus)
                    .disabled(col_is_only(table_ctx)),
                RichCommand::Table(TableEdit::DeleteCol),
            );
            let (none, left_a, center_a, right_a) = align_labels;
            m.item(
                Item::new(none),
                RichCommand::Table(TableEdit::SetAlign(aimio_richtext::Align::None)),
            );
            m.item(
                Item::new(left_a),
                RichCommand::Table(TableEdit::SetAlign(aimio_richtext::Align::Left)),
            );
            m.item(
                Item::new(center_a),
                RichCommand::Table(TableEdit::SetAlign(aimio_richtext::Align::Center)),
            );
            m.item(
                Item::new(right_a),
                RichCommand::Table(TableEdit::SetAlign(aimio_richtext::Align::Right)),
            );
        }
        if code_ctx.is_some() {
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
        if image_target.is_some() || math_target.is_some() {
            m.separator();
            if image_target.is_some() {
                m.item(
                    Item::new(image_label).icon(IconName::Image),
                    RichCommand::EditImage,
                );
            }
            if math_target.is_some() {
                m.item(
                    Item::new(math_label).icon(IconName::Sigma),
                    RichCommand::EditMath,
                );
            }
        }
    });
    app.rich_editor.menu_expand = if app.menu.is_open_on(canvas) {
        expand
    } else {
        None
    };
    let Some(command) = chosen else {
        return;
    };
    app.rich_editor.menu_clipboard = None;
    app.rich_editor.menu_expand = None;
    let mut changed = false;
    match command {
        RichCommand::Undo => changed = with_editor(app, |editor| editor.undo()),
        RichCommand::Redo => changed = with_editor(app, |editor| editor.redo()),
        RichCommand::Cut => changed = super::clipboard::copy_selection(app, ui, true),
        RichCommand::Copy => {
            let _ = super::clipboard::copy_selection(app, ui, false);
        }
        RichCommand::Paste => {
            if let Some(text) = clipboard.as_deref() {
                changed = super::clipboard::paste_clipboard(app, text, false);
            }
        }
        RichCommand::PastePlain => {
            if let Some(text) = clipboard.as_deref() {
                let _ = super::clipboard::paste_clipboard(app, text, true);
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
        RichCommand::Link => open_link_panel(app),
        RichCommand::RemoveLink => {
            let _ = remove_link(app);
        }
        RichCommand::Convert(target) => {
            let _ = run_block_target(app, target);
        }
        RichCommand::Insert(block) => {
            let _ = run_insert(app, block);
        }
        RichCommand::Table(op) => {
            if let Some(ctx) = table_ctx {
                changed = with_editor(app, |editor| {
                    editor.edit_table(ctx.block, ctx.row, ctx.col, op).is_ok()
                });
            }
        }
        RichCommand::CodeLanguage => {
            if let Some((block, lang, _)) = code_ctx.as_ref() {
                app.rich_editor.lang_edit = Some(LangEdit {
                    block: *block,
                    value: lang.clone(),
                    focus: true,
                });
            }
        }
        RichCommand::CopyCode => {
            if let Some((block, _, text)) = code_ctx.as_ref() {
                ui.copy_text(text.clone());
                let now = ui.elapsed().as_millis() as u64;
                app.rich_editor.copied_code = Some((*block, now + 1200));
            }
        }
        RichCommand::EditImage => {
            if let Some((pos, object)) = image_target {
                inline_panels::open_object_edit(app, pos, &object);
            }
        }
        RichCommand::EditMath => {
            if let Some((pos, object)) = math_target {
                inline_panels::open_object_edit(app, pos, &object);
            }
        }
        RichCommand::EditCallout(id) => callout_panel::open_callout(app, id),
        RichCommand::ConvertCallout(id, kind) => {
            let _ = callout_panel::convert_quote(app, id, kind);
        }
    }
    if changed {
        after_edit(app, true);
    }
    ui.request_repaint();
}
