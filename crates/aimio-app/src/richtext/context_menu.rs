//! 编辑页右键菜单（M1c）：编辑/格式/链接/转换·插入/代码语言与复制/行内对象编辑；
//! 复用共享 `ui::menu_system::context`，命令统一经命令层与模型事务，几何/块定位来自核心 query。

use aimio_markdown::document::{
    Align, BlockId, BlockKind, BlockTarget, FormatMark, InlineObject, InsertBlock, TableEdit,
};
use aimio_markdown::query;
use aimio_markdown::scene::{Point, Scene};
use cpui::{IconName, Response, Ui};

use crate::app::App;
use crate::md_base::LaidDoc;
use crate::ui::menu_system::Item;

use super::command::after_edit;
use super::command_choices::Choice;
use super::inline_edit;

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
    EditMath,
    ToggleMarkerPin,
}

fn code_block_at(app: &App, laid: &LaidDoc, x: f32, y: f32) -> Option<BlockId> {
    let editor = app.rich_editor.editor.as_ref()?;
    let index = query::block_at(laid, Point::new(x, y))?;
    let source = *laid.sources.get(index)?;
    let block = editor.doc.blocks.get(source)?;
    matches!(block.kind, BlockKind::CodeBlock { .. }).then_some(block.id)
}

/// 打开时记录右键上下文（对象/只读代码块/标记固定区间/剪贴板），避免菜单打开期间光标变化丢上下文。
fn open_context(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &Response,
    laid: &LaidDoc,
    scene: &Scene,
    engine: &crate::md_base::CpuiText<'_>,
) {
    app.rich_editor.menu_clipboard = crate::ui::clipboard_text(ui);
    app.rich_editor.menu_expand = None;
    app.rich_editor.menu_code = None;
    app.rich_editor.menu_object = None;
    app.rich_editor.menu_pin = None;
    let Some((px, py)) = ui.pointer() else {
        return;
    };
    let rect = canvas.rect();
    let lx = px - rect.x;
    let ly = py - rect.y;
    let hit_object = inline_edit::object_pos_at(scene, lx, ly);
    let object = hit_object
        .as_ref()
        .filter(|pos| {
            matches!(
                inline_edit::object_at(app, pos),
                Some(InlineObject::Math(_))
            )
        })
        .cloned();
    if object.is_some() {
        app.rich_editor.menu_object = object;
    } else if let Some(block) = code_block_at(app, laid, lx, ly) {
        app.rich_editor.menu_code = Some(block);
    }
    // 标记固定候选：右键可编辑文字处的元素/块前缀源区间（不可编辑对象与空白区无入口）。
    if hit_object.is_none() {
        app.rich_editor.menu_pin = app.rich_editor.editor.as_ref().and_then(|editor| {
            let pos =
                query::caret::hit_editable_pos(laid, &editor.doc, engine, Point::new(lx, ly))?;
            let ranges = query::marker_reveal_ranges(&editor.doc, &pos);
            (!ranges.is_empty()).then_some(ranges)
        });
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

fn clear_menu_state(app: &mut App) {
    app.rich_editor.menu_clipboard = None;
    app.rich_editor.menu_expand = None;
    app.rich_editor.menu_code = None;
    app.rich_editor.menu_object = None;
    app.rich_editor.menu_table = None;
    app.rich_editor.menu_callout = None;
    app.rich_editor.menu_pin = None;
}

mod menu;

/// 编辑页右键菜单（在输入处理与回焦之后调用，保证同帧右键落点已生效）。
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &Response,
    laid: &LaidDoc,
    scene: &Scene,
    engine: &crate::md_base::CpuiText<'_>,
) {
    let is_open = app.menu.is_open_on(canvas);
    let opening = !is_open && canvas.secondary_clicked();
    if !is_open && !opening {
        clear_menu_state(app);
        return;
    }
    if opening {
        open_context(app, ui, canvas, laid, scene, engine);
    }
    let state = menu::collect_menu_state(app);
    let mut expand = app.rich_editor.menu_expand;
    let chosen = crate::ui::menu_system::context(ui, &mut app.menu, canvas, |m| {
        menu::show_menu(m, &mut expand, &state);
    });
    if is_open && !app.menu.is_open_on(canvas) {
        // 菜单关闭时会把焦点还给编辑画布；cpui 聚焦超大画布会滚动对齐顶部，
        // 下一帧按同一视口锚点恢复。
        app.viewport.pending_anchor = app.viewport.anchor;
    }
    app.rich_editor.menu_expand = if app.menu.is_open_on(canvas) {
        expand
    } else {
        None
    };
    let Some(command) = chosen else {
        return;
    };
    clear_menu_state(app);
    let changed = menu::apply_command(app, ui, command, &state);
    // 打开持续面板/浮层的命令由面板自己接管焦点，不能把焦点抢回画布。
    let refocus = !matches!(
        command,
        RichCommand::Link
            | RichCommand::CodeLanguage
            | RichCommand::EditCallout
            | RichCommand::EditMath
    );
    if changed {
        after_edit(app, true);
    }
    if refocus {
        app.rich_editor.refocus = true;
    }
    ui.request_repaint();
}
