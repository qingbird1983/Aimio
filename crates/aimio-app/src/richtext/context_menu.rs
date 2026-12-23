//! 编辑页右键菜单（M1c）：编辑/格式/链接/转换·插入/代码语言与复制/行内对象编辑；
//! 复用共享 `ui::menu_system::context`，命令统一经命令层与模型事务，几何/块定位来自核心 query。

use aimio_i18n::t;
use aimio_markdown::document::{
    Align, BlockId, BlockKind, BlockTarget, FormatMark, InlineObject, InsertBlock, TableEdit,
};
use aimio_markdown::query;
use aimio_markdown::scene::{Point, Scene};
use cpui::{IconName, Response, Ui};

use crate::app::App;
use crate::md_base::LaidDoc;
use crate::ui::menu_system::Item;

use super::command::{after_edit, apply_format, run_block_target, run_insert, with_editor};
use super::command_choices::{self, Choice};
use super::{inline_edit, lang_bar, links};

/// 编辑页右键菜单内可展开分组。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuGroup {
    Convert,
    Insert,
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
    CodeLanguage,
    CopyCode,
    TableEdit(TableEdit),
    TableAlign(Align),
    EditCallout,
    EditImage,
    EditMath,
}

fn code_block_at(app: &App, laid: &LaidDoc, x: f32, y: f32) -> Option<BlockId> {
    let editor = app.rich_editor.editor.as_ref()?;
    let index = query::block_at(laid, Point::new(x, y))?;
    let source = *laid.sources.get(index)?;
    let block = editor.doc.blocks.get(source)?;
    matches!(block.kind, BlockKind::CodeBlock { .. }).then_some(block.id)
}

/// 打开时记录右键上下文（对象/只读代码块/剪贴板），避免菜单打开期间光标变化丢上下文。
fn open_context(app: &mut App, ui: &mut Ui<'_>, canvas: &Response, laid: &LaidDoc, scene: &Scene) {
    app.rich_editor.menu_clipboard = ui.clipboard_text();
    app.rich_editor.menu_expand = None;
    app.rich_editor.menu_code = None;
    app.rich_editor.menu_object = None;
    let Some((px, py)) = ui.pointer() else {
        return;
    };
    let rect = canvas.rect();
    let lx = px - rect.x;
    let ly = py - rect.y;
    let object = inline_edit::object_pos_at(scene, lx, ly)
        .filter(|pos| inline_edit::object_at(app, pos).is_some());
    if object.is_some() {
        app.rich_editor.menu_object = object;
    } else if let Some(block) = code_block_at(app, laid, lx, ly) {
        app.rich_editor.menu_code = Some(block);
    }
    super::blocks::open_context(app);
}

fn render_group<T: Copy>(
    ui: &mut Ui<'_>,
    expand: &mut Option<MenuGroup>,
    group: MenuGroup,
    label: &str,
    choices: &[Choice<T>],
) -> Option<T> {
    let expanded = *expand == Some(group);
    let width = ui.available_width();
    let header = Item::new(label)
        .icon(if expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
        .disabled(choices.iter().all(|choice| choice.disabled));
    if crate::ui::menu_system::custom_item(ui, header, width, true) {
        *expand = if expanded { None } else { Some(group) };
        ui.request_repaint();
    }
    if !expanded {
        return None;
    }
    for choice in choices {
        let item = Item::new(choice.label.as_str())
            .icon(choice.icon)
            .shortcut_if(choice.shortcut.clone())
            .disabled(choice.disabled);
        if crate::ui::menu_system::custom_item(ui, item, width, true) {
            return Some(choice.value);
        }
    }
    None
}

/// 编辑页右键菜单（在输入处理与回焦之后调用，保证同帧右键落点已生效）。
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &Response,
    laid: &LaidDoc,
    scene: &Scene,
) {
    let is_open = app.menu.is_open_on(canvas);
    let opening = !is_open && canvas.secondary_clicked();
    if !is_open && !opening {
        app.rich_editor.menu_clipboard = None;
        app.rich_editor.menu_expand = None;
        app.rich_editor.menu_code = None;
        app.rich_editor.menu_object = None;
        app.rich_editor.menu_table = None;
        app.rich_editor.menu_callout = None;
        return;
    }
    if opening {
        open_context(app, ui, canvas, laid, scene);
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
    let can_format = app
        .rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| query::caret::editable_selection(&editor.doc, &editor.selection));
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
    let has_code = code_ctx.is_some();
    let code_lang_label = t!("richtext-code-language-action");
    let code_copy_label = t!("richtext-code-copy-action");
    let object_target = app.rich_editor.menu_object.clone().and_then(|pos| {
        inline_edit::object_at(app, &pos)
            .filter(|object| {
                matches!(
                    object,
                    InlineObject::Math(_)
                        | InlineObject::Image { .. }
                        | InlineObject::ImageRef { .. }
                )
            })
            .map(|object| (pos, matches!(object, InlineObject::Math(_))))
    });
    let has_image = object_target.as_ref().is_some_and(|(_, math)| !*math);
    let has_math = object_target.as_ref().is_some_and(|(_, math)| *math);
    let image_label = t!("richtext-image-edit");
    let math_label = t!("richtext-inline-math-edit");
    let table_ctx = app.rich_editor.menu_table;
    let callout_ctx = app.rich_editor.menu_callout;
    let callout_label = t!("richtext-callout-edit");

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
            if let Some(target) = render_group(
                ui,
                &mut expand,
                MenuGroup::Convert,
                convert_label,
                &convert_choices,
            ) {
                return Some(RichCommand::Convert(target));
            }
            render_group(
                ui,
                &mut expand,
                MenuGroup::Insert,
                insert_label,
                &insert_choices,
            )
            .map(RichCommand::Insert)
        });
        if let Some(table) = table_ctx {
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
        if callout_ctx.is_some() {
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
        if has_image || has_math {
            m.separator();
            if has_image {
                m.item(
                    Item::new(image_label).icon(IconName::Image),
                    RichCommand::EditImage,
                );
            }
            if has_math {
                m.item(
                    Item::new(math_label).icon(IconName::Sigma),
                    RichCommand::EditMath,
                );
            }
        }
    });
    if is_open && !app.menu.is_open_on(canvas) {
        // 菜单关闭时会把焦点还给编辑画布；cpui 聚焦超大画布会滚动对齐顶部，
        // 用 scroll_to 在下一趟排版恢复当前滚动偏移。
        app.rich_editor.scroll_to = Some(app.rich_editor.view_offset);
    }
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
    app.rich_editor.menu_code = None;
    app.rich_editor.menu_object = None;
    app.rich_editor.menu_table = None;
    app.rich_editor.menu_callout = None;
    let mut changed = false;
    // 打开持续面板/浮层的命令由面板自己接管焦点，不能把焦点抢回画布。
    let refocus = !matches!(
        command,
        RichCommand::Link
            | RichCommand::CodeLanguage
            | RichCommand::EditCallout
            | RichCommand::EditImage
            | RichCommand::EditMath
    );
    match command {
        RichCommand::Undo => changed = with_editor(app, |editor| editor.undo()),
        RichCommand::Redo => changed = with_editor(app, |editor| editor.redo()),
        RichCommand::Cut => changed = super::clipboard::copy_selection(app, ui, true),
        RichCommand::Copy => {
            let _ = super::clipboard::copy_selection(app, ui, false);
        }
        RichCommand::Paste => {
            if let Some(text) = clipboard.as_deref()
                && super::clipboard::paste_clipboard(app, text, false)
            {
                after_edit(app, true);
            }
        }
        RichCommand::PastePlain => {
            if let Some(text) = clipboard.as_deref()
                && super::clipboard::paste_clipboard(app, text, true)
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
            if let Some((block, lang, _)) = &code_ctx {
                lang_bar::open(app, *block, lang.clone());
            }
        }
        RichCommand::CopyCode => {
            if let Some((_, _, text)) = &code_ctx {
                ui.copy_text(text.clone());
            }
        }
        RichCommand::TableEdit(op) => {
            if let Some(table) = table_ctx {
                changed = super::blocks::run_table_edit(app, table, op);
            }
        }
        RichCommand::TableAlign(align) => {
            if let Some(table) = table_ctx {
                changed = super::blocks::run_table_edit(app, table, TableEdit::SetAlign(align));
            }
        }
        RichCommand::EditCallout => {
            if let Some(block) = callout_ctx {
                super::callout_bar::open(app, block);
            }
        }
        RichCommand::EditImage | RichCommand::EditMath => {
            if let Some((pos, _)) = &object_target {
                inline_edit::open_at(app, pos.clone());
            }
        }
    }
    if changed {
        after_edit(app, true);
    }
    if refocus {
        app.rich_editor.refocus = true;
    }
    ui.request_repaint();
}
