//! 编辑页 callout 头部预设下拉（M2b / Q-201-A 锚定浮层）：直接点击提示块头部即出
//! 5 种预设（图标 + 当前项勾选），点选即经核心 `EditPlanner::set_callout_head` 写入（一步撤销）；
//! 切换类型保留原标题。面板由统一锚定浮层宿主承载，不再占正文流。

use aimio_i18n::t;
use aimio_markdown::document::{BlockId, BlockKind, CalloutFold, CalloutKind, parse_head};
use cpui::{Align, Key, Rect, Response, Ui};

use crate::app::App;
use crate::ui::anchor_overlay::{self, OverlayOutcome};
use crate::ui::menu_system::{Item, menu_item_row};

use super::bar::cancel_overlay;
use super::command::{after_edit, toast_unsupported, with_editor};

const CALLOUT_PANEL_WIDTH: f32 = 192.0;

pub(crate) struct CalloutEdit {
    pub(crate) block: BlockId,
    pub(crate) kind: CalloutKind,
    /// 当前自定义标题；切换预设时原样带上（None = 用新类型默认标题）。
    pub(crate) title: Option<String>,
    pub(crate) focus: bool,
}

fn kind_label(kind: CalloutKind) -> String {
    match kind {
        CalloutKind::Note => t!("richtext-callout-note").to_string(),
        CalloutKind::Tip => t!("richtext-callout-tip").to_string(),
        CalloutKind::Important => t!("richtext-callout-important").to_string(),
        CalloutKind::Warning => t!("richtext-callout-warning").to_string(),
        CalloutKind::Caution => t!("richtext-callout-caution").to_string(),
    }
}

/// 打开 callout 头部面板（回显类型/标题；清掉其它持续面板与 pending）。
pub(crate) fn open(app: &mut App, block: BlockId) {
    let parsed = app.rich_editor.editor.as_ref().and_then(|editor| {
        let rich = editor.doc.find_block(block)?;
        let BlockKind::Blockquote {
            callout: Some(head),
        } = &rich.kind
        else {
            return None;
        };
        Some(parse_head(&head.raw).unwrap_or((
            CalloutKind::Note,
            CalloutFold::None,
            Some(head.raw.trim().to_owned()),
        )))
    });
    let Some((kind, _fold, title)) = parsed else {
        return;
    };
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
    app.rich_editor.link_edit = None;
    app.rich_editor.math_edit = None;
    app.rich_editor.lang_edit = None;
    app.rich_editor.focused = false;
    app.rich_editor.callout_edit = Some(CalloutEdit {
        block,
        kind,
        title,
        focus: true,
    });
}

/// 绘制 callout 头部预设下拉（在正文画布之后，不占正文流）；点选立即应用，Esc/外点取消回焦。
pub(crate) fn render_panel(app: &mut App, ui: &mut Ui<'_>, anchor: Rect, progress: f32) {
    let Some(mut edit) = app.rich_editor.callout_edit.take() else {
        return;
    };
    let take_focus = edit.focus;
    edit.focus = false;
    let mut chosen: Option<CalloutKind> = None;
    let outcome = anchor_overlay::show_aligned(
        ui,
        anchor,
        Align::Start,
        CALLOUT_PANEL_WIDTH,
        progress,
        |ui| {
            let inner_w = ui.available_width();
            let mut rows: Vec<(CalloutKind, Response)> = Vec::new();
            ui.column().w_fill().gap(0).children(|ui| {
                for kind in CalloutKind::ALL {
                    let item = Item::new(kind_label(kind))
                        .icon(crate::md_base::cpui_icon(
                            aimio_markdown::typeset::callout::icon(kind),
                        ))
                        .checked(edit.kind == kind);
                    rows.push((kind, menu_item_row(ui, item, inner_w, true)));
                }
            });
            // 悬停跟随焦点；首帧把焦点放到当前预设，键盘 ↑↓/Home/End 移动、Enter/Space 选中。
            let mut active = rows
                .iter()
                .position(|(_, row)| row.hovered())
                .or_else(|| rows.iter().position(|(_, row)| row.focused()));
            if let Some(pos) = active {
                if !rows[pos].1.focused() {
                    ui.focus(&rows[pos].1);
                }
            } else if take_focus {
                let pos = rows
                    .iter()
                    .position(|(kind, _)| *kind == edit.kind)
                    .unwrap_or(0);
                if let Some((_, row)) = rows.get(pos) {
                    ui.focus(row);
                }
                active = Some(pos);
            }
            if let Some(pos) = active
                && let Some((kind, row)) = rows.get(pos)
            {
                let count = rows.len();
                let target = if ui.key_pressed_on(row, Key::Down) {
                    Some((pos + 1) % count)
                } else if ui.key_pressed_on(row, Key::Up) {
                    Some((pos + count - 1) % count)
                } else if ui.key_pressed_on(row, Key::Home) {
                    Some(0)
                } else if ui.key_pressed_on(row, Key::End) {
                    Some(count - 1)
                } else {
                    None
                };
                if let Some(target) = target {
                    if target != pos {
                        ui.focus(&rows[target].1);
                    }
                } else if ui.key_pressed_on(row, Key::Enter) || ui.key_pressed_on(row, Key::Space) {
                    chosen = Some(*kind);
                }
            }
            for (kind, row) in &rows {
                if row.clicked() {
                    chosen = Some(*kind);
                }
            }
        },
    );
    if matches!(outcome, OverlayOutcome::Dismissed) {
        cancel_overlay(app);
        return;
    }
    if let Some(kind) = chosen {
        // 再点当前预设只关面板，不写文档、不产生空撤销步。
        if kind == edit.kind {
            cancel_overlay(app);
            return;
        }
        let title = edit.title.clone();
        let ok = with_editor(app, |editor| {
            editor
                .set_callout_head(edit.block, Some((kind, title.as_deref())))
                .is_ok()
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
        toast_unsupported(app);
        edit.focus = true;
    }
    app.rich_editor.callout_edit = Some(edit);
}
