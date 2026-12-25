//! 编辑页命令（第一轮基础文本）：格式快捷键/块转换/插入走 `RichEditor` 模型事务；
//! 链接/查找替换等属性块或高级面板暂提示后期实现，不再依赖自造渲染层。

use aimio_i18n::t;
use aimio_markdown::document::{
    BlockId, BlockMove, BlockTarget, FormatMark, RichEditor, block_markdown, can_move_block,
};
use aimio_markdown::query;
use cpui::Ui;

use crate::app::App;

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

fn can_edit_selection(app: &App) -> bool {
    app.rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| query::caret::editable_selection(&editor.doc, &editor.selection))
}

pub(crate) fn apply_format(app: &mut App, mark: FormatMark) -> bool {
    if !can_edit_selection(app) {
        toast_unsupported(app);
        return false;
    }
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
    if !can_edit_selection(app) {
        toast_unsupported(app);
        return false;
    }
    let ok = with_editor(app, |editor| editor.set_block_kind(target, None).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 插入新块（表格/代码块/公式块/提示块/分隔线/图片；空选区/选区清理由核心事务）。
pub(crate) fn run_insert(app: &mut App, block: aimio_markdown::document::InsertBlock) -> bool {
    if !can_edit_selection(app) {
        toast_unsupported(app);
        return false;
    }
    let ok = with_editor(app, |editor| editor.insert_block(block, None).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 链接面板快捷键入口（编辑页聚焦时打开顶部链接条；上下文校验在核心）。
pub(crate) fn open_link_shortcut(app: &mut App) {
    if !app.is_editing_page()
        || !(app.rich_editor.focused || app.rich_editor.image_link_edit.is_some())
    {
        return;
    }
    super::links::open_panel(app);
}

/// 光标所在顶层块 id。
fn caret_top_block(editor: &RichEditor) -> Option<BlockId> {
    let index = editor.doc.top_index(editor.selection.caret.block)?;
    editor.doc.blocks.get(index).map(|block| block.id)
}

/// 块移动快捷键入口（`Alt+↑/↓` 或录制键）：仅编辑页聚焦时生效；边界处静默不动。
pub(crate) fn move_block_shortcut(app: &mut App, dir: BlockMove) {
    if !app.is_editing_page() || !app.rich_editor.focused {
        return;
    }
    let Some(block) = app.rich_editor.editor.as_ref().and_then(caret_top_block) else {
        return;
    };
    if !app
        .rich_editor
        .editor
        .as_ref()
        .is_some_and(|editor| can_move_block(&editor.doc, block, dir))
    {
        return;
    }
    let _ = run_move_block(app, block, dir);
}

/// 画布聚焦时消费被 cpui 视作编辑键占用的块移动快捷键（默认 `Alt+↑/↓` 等 Named 键，
/// 全局 action 会被 `.ime()` 键占用挡住）；按生效键位移除原始键并执行，返回是否命中。
pub(crate) fn consume_move_shortcut(app: &mut App, ui: &mut Ui<'_>) -> bool {
    let mut hit = false;
    for (id, dir) in [
        ("block_move_up", BlockMove::Up),
        ("block_move_down", BlockMove::Down),
    ] {
        let Some(shortcut) = crate::shell::shortcuts::hint(&app.config, id) else {
            continue;
        };
        let cpui::KeyCode::Named(key) = shortcut.key else {
            continue;
        };
        if ui.input().shortcuts.contains(&shortcut) {
            ui.take_key(key);
            move_block_shortcut(app, dir);
            hit = true;
        }
    }
    hit
}

/// 顶层块上移/下移一步（菜单与快捷键共用；`Structure` 一步撤销）。
pub(crate) fn run_move_block(app: &mut App, block: BlockId, dir: BlockMove) -> bool {
    let ok = with_editor(app, |editor| editor.move_block(block, dir).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 把顶层块重排到最终下标（拖拽落点；`Structure` 一步撤销；与快捷键/菜单共用命令语义）。
pub(crate) fn run_move_block_to(app: &mut App, block: BlockId, target: usize) -> bool {
    let ok = with_editor(app, |editor| editor.move_block_to(block, target).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 删除顶层块（`Structure` 一步撤销；光标落邻块起点）。
pub(crate) fn run_delete_block(app: &mut App, block: BlockId) -> bool {
    let ok = with_editor(app, |editor| editor.delete_block(block).is_ok());
    if ok {
        after_edit(app, true);
    } else {
        toast_unsupported(app);
    }
    ok
}

/// 复制顶层块 Markdown 到剪贴板（不改文档、不进撤销）。
pub(crate) fn run_copy_block_markdown(app: &mut App, ui: &mut Ui<'_>, block: BlockId) -> bool {
    let markdown = app
        .rich_editor
        .editor
        .as_ref()
        .and_then(|editor| block_markdown(&editor.doc, block).ok());
    let Some(markdown) = markdown else {
        toast_unsupported(app);
        return false;
    };
    ui.copy_text(markdown);
    app.message = Some(t!("richtext-block-copied").to_string());
    true
}
