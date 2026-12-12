//! 通知层:M1 为底部单条消息(保存结果 / 配置错误等);M6 换 cpui toast
//! (按 NoticeKind 同类替换 + 一次性队列,原版 notice.rs 口径)。

use crate::app::App;

/// 底部消息条:有 message 时显示,可手动关闭。
pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let Some(message) = app.message.clone() else {
        return;
    };
    // 主题 token 是 Copy:取值后链式构建,避免构建期间反复读 ui。
    let theme = ui.theme();
    ui.overlay(cpui::Place::Edge(cpui::Side::Bottom))
        .children(|ui| {
            ui.column().w_fill().items_center().pb(16).children(|ui| {
                ui.row()
                    .items_center()
                    .gap(8)
                    .p(8)
                    .px(12)
                    .max_w(560)
                    .bg(theme.surface)
                    .border(1, theme.border)
                    .rounded(theme.radius_lg)
                    .shadow(8, 2, theme.shadow)
                    .children(|ui| {
                        ui.text(message.clone()).truncate();
                        if ui
                            .button("")
                            .ghost()
                            .small()
                            .icon(cpui::IconName::Close)
                            .clicked()
                        {
                            app.message = None;
                        }
                    });
            });
        });
}
