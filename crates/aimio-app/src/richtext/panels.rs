//! 编辑页锚定输入浮层的每帧入口（Q-201-A）：推进三类的入场进度、按当前面板算锚点，
//! 再交给统一宿主绘制。面板内容与事务仍在各自的 links / callout_bar / lang_bar 里。

use cpui::{FontSystem, Rect, Response, Ui};

use crate::app::App;
use crate::md_base::{CpuiText, LaidDoc};
use crate::ui::anchor_overlay::{self, AnchorOverlayKind};

use super::bar::block_anchor;
use super::{callout_bar, lang_bar, links};

/// 本帧三类面板的入场进度，由 [`prime`] 在布局前统一推进。
pub(crate) struct PanelFades {
    link: f32,
    callout: f32,
    language: f32,
}

/// 每帧都要调用（关闭态也推进到 0），下次打开才能从 0 重新淡入。
pub(crate) fn prime(ui: &mut Ui<'_>, app: &App) -> PanelFades {
    let rich = &app.rich_editor;
    PanelFades {
        link: anchor_overlay::prime(ui, AnchorOverlayKind::Link, rich.link_edit.is_some()),
        callout: anchor_overlay::prime(ui, AnchorOverlayKind::Callout, rich.callout_edit.is_some()),
        language: anchor_overlay::prime(ui, AnchorOverlayKind::Language, rich.lang_edit.is_some()),
    }
}

/// 在正文画布与其余编辑覆盖层之后绘制当前打开的锚定输入浮层（置顶、不占流）。
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    laid: &LaidDoc,
    canvas: &Response,
    fonts: &FontSystem,
    col_w: f32,
    fades: PanelFades,
) {
    if app.rich_editor.link_edit.is_some() {
        let engine = CpuiText(fonts);
        let anchor = app
            .rich_editor
            .editor
            .as_ref()
            .map(|editor| links::anchor(laid, &engine, &editor.selection, canvas, col_w))
            .unwrap_or_else(|| {
                let origin = canvas.rect();
                Rect::new(origin.x, origin.y, col_w.max(1.0), 1.0)
            });
        links::render_panel(app, ui, anchor, fades.link);
    }
    if let Some(block) = app.rich_editor.callout_edit.as_ref().map(|edit| edit.block) {
        let anchor = block_anchor(laid, block, canvas, col_w);
        callout_bar::render_panel(app, ui, anchor, fades.callout);
    }
    if let Some(block) = app.rich_editor.lang_edit.as_ref().map(|edit| edit.block) {
        let anchor = block_anchor(laid, block, canvas, col_w);
        lang_bar::render_panel(app, ui, anchor, fades.language);
    }
}
