//! 资料库概览（本轮占位）：统计/活跃度/最近打开后续单独设计。
//! 本轮只显示标题与说明，不读取或采集任何数据。

use aimio_i18n::t;
use cpui::{IconName, Ui};

pub(crate) fn render(ui: &mut Ui<'_>) {
    let title = crate::workspace::section::SectionId::Library.title();
    let hint = t!("library-overview-hint");
    let muted = ui.theme().muted_foreground;
    let ink = ui.theme().foreground;
    let small = ui.theme().font_size_sm;
    ui.column().w_fill().h_fill().center().children(|ui| {
        ui.column().items_center().gap(6.).children(|ui| {
            ui.icon(IconName::FolderOpen)
                .size(crate::ui::tokens::ICON_MD)
                .text_color(muted);
            ui.text(title).text_size(20.).text_color(ink);
            ui.text(hint).muted().text_size(small);
        });
    });
}
