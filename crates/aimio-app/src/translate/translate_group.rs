//! 顶栏翻译组:进度(翻译中才显示)+ 重试失败段(有失败时)+ 翻译开关。
//!
//! 更多菜单里的「译文 / 对照」只切换呈现方式;顶栏这个按钮负责进入 / 退出翻译与中断。

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::App;

/// 进度:只有翻译中才渲染;有流式字符时带字符数,否则只报 done/total(原版口径)。
pub(crate) fn progress(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.running
        && let Some((done, total)) = app.progress
    {
        let streamed = app.streamed.load(std::sync::atomic::Ordering::Relaxed);
        let text = if streamed > 0 {
            aimio_i18n::fill(
                aimio_i18n::tr(app.locale, Text::TranslateProgressStreaming),
                &[
                    ("done", &done.to_string()),
                    ("total", &total.to_string()),
                    ("chars", &streamed.to_string()),
                ],
            )
        } else {
            aimio_i18n::fill(
                aimio_i18n::tr(app.locale, Text::TranslateProgress),
                &[("done", &done.to_string()), ("total", &total.to_string())],
            )
        };
        ui.text(text).muted();
    }
}

/// 重试失败段(只有存在失败段且没在跑时出现;原版顶栏口径)。
///
/// 原版是图标 + tooltip;这里用文字按钮,失败后顶栏能一眼看到「重试失败段」。
pub(crate) fn retry_button(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.failures.is_empty() || app.running {
        return;
    }
    let label = app.tr(Text::RetryFailed);
    if ui.button(label).small().outline().clicked() {
        app.retry_failed(ui);
    }
}

/// 翻译开关:未开启进入译文并翻译当前窗口;已开启回原文;运行中改为中断。
pub(crate) fn toggle_button(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let (icon, hint) = if app.running {
        (IconName::Stop, app.tr(Text::CancelTranslate))
    } else if app.translation_on {
        (IconName::Undo, app.tr(Text::TranslationOff))
    } else {
        (IconName::Globe, app.tr(Text::TranslateAll))
    };
    // 三个状态都是同一个切换动作(快捷键 Ctrl+T):tooltip 统一附上键位。
    let hint = crate::shell::shortcuts::tooltip(&app.config, "translate", hint);
    if crate::ui::components::toolbar_button(ui, icon, hint).clicked() {
        app.toggle_translation(ui);
    }
}
