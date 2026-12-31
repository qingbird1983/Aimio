//! 编辑页锚定输入浮层的每帧入口（Q-201-A）：推进三类面板与查找条的入场进度、按当前面板算锚点，
//! 再交给统一宿主绘制。面板内容与事务仍在各自的 links / callout_bar / lang_bar / find 里。

use aimio_markdown::document::BlockId;
use aimio_markdown::scene::{ActionKind, HitPayload, Scene};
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
    /// 查找条浮层（Q-201-B）的入场进度；贴编辑区右上角，由 `find::render_overlay` 绘制。
    pub(super) find: f32,
}

/// 每帧都要调用（关闭态也推进到 0），下次打开才能从 0 重新淡入。
pub(crate) fn prime(ui: &mut Ui<'_>, app: &App) -> PanelFades {
    let rich = &app.rich_editor;
    PanelFades {
        link: anchor_overlay::prime(ui, AnchorOverlayKind::Link, rich.link_edit.is_some()),
        callout: anchor_overlay::prime(ui, AnchorOverlayKind::Callout, rich.callout_edit.is_some()),
        language: anchor_overlay::prime(ui, AnchorOverlayKind::Language, rich.lang_edit.is_some()),
        find: anchor_overlay::prime(ui, AnchorOverlayKind::Find, rich.find.open),
    }
}

/// 在正文画布与其余编辑覆盖层之后绘制当前打开的锚定输入浮层（置顶、不占流）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    laid: &LaidDoc,
    scene: &Scene,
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
            .map(|editor| links::anchor(laid, &engine, &editor.doc_selection(), canvas, col_w))
            .unwrap_or_else(|| {
                let origin = canvas.rect();
                Rect::new(origin.x, origin.y, col_w.max(1.0), 1.0)
            });
        links::render_panel(app, ui, anchor, fades.link);
    }
    if let Some(block) = app.rich_editor.callout_edit.as_ref().map(|edit| edit.block) {
        let anchor = callout_anchor(laid, scene, block, canvas, col_w);
        callout_bar::render_panel(app, ui, anchor, fades.callout);
    }
    if let Some(block) = app.rich_editor.lang_edit.as_ref().map(|edit| edit.block) {
        let anchor = block_anchor(laid, block, canvas, col_w);
        lang_bar::render_panel(app, ui, anchor, fades.language);
    }
}

/// Callout 头部锚点：取编辑态头部命中的下缘（下拉紧贴头部下方，不盖住点击位置，避免
/// 静止指针命中第一行把键盘焦点拉回）；命中缺失（如块被滚出布局）退回块顶。
fn callout_anchor(
    laid: &LaidDoc,
    scene: &Scene,
    block: BlockId,
    canvas: &Response,
    col_w: f32,
) -> Rect {
    let origin = canvas.rect();
    if let Some(rect) = scene.hits.iter().find_map(|hit| match &hit.payload {
        HitPayload::Action {
            kind: ActionKind::CalloutEdit,
            scope,
            ..
        } if *scope == block => Some(hit.rect),
        _ => None,
    }) {
        let x = origin.x + rect.x;
        let y = origin.y + rect.y + rect.height;
        return Rect::new(x, y, 1.0, 1.0);
    }
    let fallback = block_anchor(laid, block, canvas, col_w);
    Rect::new(fallback.x, fallback.y, 1.0, 1.0)
}
