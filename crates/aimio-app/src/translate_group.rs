//! 顶栏翻译:进度文字(翻译中才显示)+「更多」菜单里的重试 / 翻译开关 / 导出。
//!
//! 原版把翻译动作收在「更多」面板里;顶栏只留进度,避免一排文字按钮挤占标题栏。

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::App;

/// 进度:只有翻译中才渲染(流式字符合计在 streamed 里)。
pub(crate) fn progress(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.running
        && let Some((done, total)) = app.progress
    {
        let streamed = app.streamed.load(std::sync::atomic::Ordering::Relaxed);
        ui.text(aimio_i18n::fill(
            aimio_i18n::tr(app.locale, Text::TranslateProgressStreaming),
            &[
                ("done", &done.to_string()),
                ("total", &total.to_string()),
                ("chars", &streamed.to_string()),
            ],
        ))
        .muted();
    }
}

/// 「更多」菜单项:重试失败段 / 翻译开关 / 导出译文。
pub(crate) fn menu_items(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if !app.failures.is_empty()
        && !app.running
        && ui
            .menu_item(app.tr(Text::RetryFailed))
            .icon(IconName::RotateCcw)
            .clicked()
    {
        app.retry_failed(ui);
        ui.close_popover();
    }

    let (icon, label) = if app.running {
        (IconName::Stop, app.tr(Text::CancelTranslate))
    } else if app.translation_on {
        (IconName::Undo, app.tr(Text::TranslationOff))
    } else {
        (IconName::Globe, app.tr(Text::TranslateAll))
    };
    if ui.menu_item(label).icon(icon).clicked() {
        app.toggle_translation(ui);
        ui.close_popover();
    }

    if app.document_path.is_some()
        && ui
            .menu_item(app.tr(Text::ExportTranslation))
            .icon(IconName::Download)
            .clicked()
    {
        app.export();
        ui.close_popover();
    }
}
