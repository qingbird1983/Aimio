//! 顶栏翻译组:进度(翻译中才显示)+ 重试失败段(有失败时)+ 翻译开关。
//!
//! 更多菜单里的「译文 / 对照」只切换呈现方式;顶栏这个按钮负责进入 / 退出翻译与中断。

use aimio_i18n::t;
use cpui::IconName;

use crate::app::{App, Layout};

/// 进度:只有翻译中才渲染;有流式字符时带字符数,否则只报 done/total(原版口径)。
pub(crate) fn progress(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.running
        && let Some((done, total)) = app.progress
    {
        let streamed = app.streamed.load(std::sync::atomic::Ordering::Relaxed);
        let text = if streamed > 0 {
            t!(
                "commands-translate-progress-streaming",
                done = done,
                total = total,
                chars = streamed
            )
            .to_string()
        } else {
            t!("commands-translate-progress", done = done, total = total).to_string()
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
    let label = t!("commands-retry-failed");
    let frozen = app.layout == Layout::Source || app.is_editing_page();
    if ui
        .button(label)
        .small()
        .outline()
        .disabled(frozen)
        .clicked()
    {
        app.retry_failed(ui);
    }
}

/// 翻译开关:未开启进入译文并翻译当前窗口;已开启回原文;运行中改为中断。
///
/// 源码布局没有译文区域:非运行中淡显冻结(运行中保留中断入口,避免切到源码后无法取消)。
pub(crate) fn toggle_button(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let (icon, hint) = if app.running {
        (IconName::Stop, t!("menu-cancel-translate"))
    } else if app.translation_on {
        (IconName::Undo, t!("menu-translation-off"))
    } else {
        (IconName::Globe, t!("menu-translate-all"))
    };
    let enabled = (app.layout != Layout::Source && !app.is_editing_page()) || app.running;
    // 三个状态都是同一个切换动作(快捷键 Ctrl+T):tooltip 统一附上键位。
    let hint = crate::shell::shortcuts::tooltip(&app.config, "translate", hint);
    if crate::ui::components::toolbar_button(ui, icon, hint, enabled).clicked() {
        app.toggle_translation(ui);
    }
}

#[cfg(test)]
mod tests {
    use crate::app::Layout;
    use cpui::Shortcut;
    use cpui_test::{Harness, Role, Setup};

    fn open_layout(tag: &str, page: &str) -> Harness<crate::app::App> {
        let root = std::env::temp_dir().join(format!(
            "aimio-translate-group-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("doc.md");
        std::fs::write(&file, "# Title\n\nBody paragraph.\n").unwrap();
        let mut harness = Harness::with(
            Setup::new().size(1300, 820),
            crate::boot::offscreen(page, Some(file), Some(root), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.config_file = None;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !harness.app.units_ready {
            assert!(
                std::time::Instant::now() < deadline,
                "document parse timeout"
            );
            harness.frame();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        harness.settle();
        harness
    }

    /// 源码布局无译文区：顶栏翻译按钮淡显冻结，Ctrl+T / 译文模式快捷键一致无效。
    #[test]
    fn source_layout_freezes_translate_button_and_shortcuts() {
        let mut harness = open_layout("source", "editor");
        assert_eq!(harness.app.layout, Layout::Source);
        let hint = crate::shell::shortcuts::tooltip(
            &harness.app.config,
            "translate",
            aimio_i18n::tr("menu-translate-all"),
        );
        harness.click(Role::Button, hint.as_str());
        harness.settle();
        assert!(
            !harness.app.translation_on && !harness.app.running,
            "frozen translate button must not start translation in source layout"
        );

        harness.shortcut(Shortcut::command('t'));
        harness.settle();
        assert!(
            !harness.app.translation_on && !harness.app.running,
            "Ctrl+T must not start translation in source layout"
        );

        harness.app.translation_on = true;
        harness.app.translation_side_by_side = false;
        harness.shortcut(Shortcut::command('1').shift());
        harness.settle();
        assert!(
            harness.app.translation_on,
            "translation mode shortcut must be ignored in source layout"
        );
    }

    /// 预览布局译文区有效：同一按钮保持可点并进入译文。
    #[test]
    fn preview_layout_keeps_translate_button_active() {
        let mut harness = open_layout("preview", "preview");
        let hint = crate::shell::shortcuts::tooltip(
            &harness.app.config,
            "translate",
            aimio_i18n::tr("menu-translate-all"),
        );
        harness.click(Role::Button, hint.as_str());
        harness.settle();
        assert!(
            harness.app.translation_on,
            "translate button must stay active in preview layout"
        );
        harness.app.cancel_translation();
    }
}
