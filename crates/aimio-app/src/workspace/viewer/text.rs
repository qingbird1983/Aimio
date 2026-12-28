//! 文本/代码只读查看器页（Phase-28）：复用源码编辑器只读路径 + 只读状态栏。

use aimio_i18n::t;
use aimio_workspace::ViewerError;
use cpui::Ui;

use super::{ViewerState, render_error};
use crate::app::App;
use crate::workspace::status_bar::HEIGHT as STATUS_HEIGHT;

enum TextMode {
    Loading,
    Failed(ViewerError),
    Ready,
}

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let mode = match app.viewer.as_ref().map(|viewer| &viewer.state) {
        None | Some(ViewerState::Loading) => TextMode::Loading,
        Some(ViewerState::Failed(error)) => TextMode::Failed(error.clone()),
        Some(ViewerState::Text) => TextMode::Ready,
        Some(ViewerState::Image { .. }) => return,
    };
    match mode {
        TextMode::Loading => {
            crate::workspace::panes::render_document_skeleton(ui);
            return;
        }
        TextMode::Failed(error) => {
            render_error(app, ui, &error);
            return;
        }
        TextMode::Ready => {}
    }
    ui.column().w_fill().h_fill().children(|ui| {
        crate::editor::view::render_editor_pane(app, ui);
        let (muted, size) = {
            let theme = ui.theme();
            (theme.muted_foreground, theme.font_size_sm - 1.)
        };
        let lines = app.source_counts.1;
        let text = format!(
            "{} · {}",
            t!("viewer-readonly"),
            t!("viewer-status-lines", count = lines)
        );
        ui.row()
            .w_fill()
            .h(STATUS_HEIGHT)
            .items_center()
            .justify_end()
            .px(12.)
            .children(|ui| {
                ui.text(text).text_size(size).text_color(muted);
            });
    });
}
