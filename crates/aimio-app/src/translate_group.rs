//! 顶栏翻译分组:进度文字(翻译中才渲染)+ 重试失败段(有失败且空闲才出现)+
//! 翻译开关 + 导出译文。与原版 translate_group.rs 同职责、同显隐规则。

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::App;

/// 顶栏翻译分组(放在布局分段与窗口控制之间)。
pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    // 进度:只有翻译中才渲染(原版口径;流式字符合计在 streamed 里)。
    if app.running
        && let Some((done, total)) = app.progress
    {
        let streamed = app.streamed.load(std::sync::atomic::Ordering::Relaxed);
        ui.text(format_args!(
            "{}",
            aimio_i18n::fill(
                aimio_i18n::tr(app.locale, Text::TranslateProgressStreaming),
                &[
                    ("done", &done.to_string()),
                    ("total", &total.to_string()),
                    ("chars", &streamed.to_string()),
                ],
            )
        ))
        .muted();
    }

    // 重试失败段:有失败且空闲才出现(不满足条件不生成,原版口径)。
    if !app.failures.is_empty()
        && !app.running
        && ui
            .button(app.tr(Text::RetryFailed))
            .small()
            .icon(IconName::RotateCcw)
            .clicked()
    {
        app.retry_failed(ui);
    }

    // 翻译开关:运行中=停止;已开启=回原文;未开启=进入译文。Source 布局冻结(原版口径)。
    let (icon, label) = if app.running {
        (IconName::Stop, app.tr(Text::CancelTranslate))
    } else if app.translation_on {
        (IconName::Undo, app.tr(Text::TranslationOff))
    } else {
        (IconName::Globe, app.tr(Text::TranslateAll))
    };
    if ui.button(label).small().icon(icon).clicked() {
        app.toggle_translation(ui);
    }

    // 导出译文:已加载文档才可用(覆盖确认走确认对话框)。
    if app.document_path.is_some()
        && ui
            .button("")
            .small()
            .ghost()
            .tooltip(app.tr(Text::ExportTranslation))
            .icon(IconName::Download)
            .clicked()
    {
        app.export();
    }
}
