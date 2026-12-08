//! 设置 › 关于页（Q-063 自 `settings_pages.rs` 迁出）：版本 / 许可证 / 调试开关，
//! 并挂「应用更新」卡片（开关 / 手动检查 / 下载进度 / 一键安装，Q-062 + Q-063）。

use aimio_i18n::{Locale, Text, fill, tr};
use gpui_kit::component::h_flex;
use gpui_kit::component::{
    FocusableExt as _,
    button::{Button, ButtonVariants as _},
    progress::Progress,
    switch::Switch,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, IntoElement as _, ParentElement as _, SharedString, Styled as _, div, px,
};

use crate::app::App;
use crate::settings_pages::divider;
use crate::settings_widgets::{card, page_title, setting_row, subtle};
use crate::update::{UpdateState, format_bytes};

impl App {
    pub(crate) fn about_page(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        let subtle_color = subtle(cx);
        let row = |title: Text, value: SharedString| {
            h_flex()
                .w_full()
                .min_h(px(52.))
                .px(px(18.))
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(crate::typography::text())
                        .font_weight(crate::typography::ROW_WEIGHT)
                        .child(tr(locale, title)),
                )
                .child(
                    div()
                        .text_size(crate::typography::text())
                        .text_color(subtle_color)
                        .child(value),
                )
        };
        // 调试开关（性能 HUD）放这里：日常不可见，属于开发者信息。
        let fps = h_flex()
            .w_full()
            .min_h(px(52.))
            .px(px(18.))
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(crate::typography::text())
                    .font_weight(crate::typography::ROW_WEIGHT)
                    .child(tr(locale, Text::SettingsFpsHud)),
            )
            .child(
                Switch::new("settings-fps")
                    .checked(self.mirror.show_fps.get())
                    .focus_ring(false)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.set_show_fps(*checked, cx);
                    })),
            );
        v_flex()
            .w_full()
            .gap_2()
            .child(page_title(tr(locale, Text::SettingsAbout), cx))
            .child(
                card(cx)
                    .child(row(
                        Text::SettingsAboutVersion,
                        env!("CARGO_PKG_VERSION").into(),
                    ))
                    .child(divider(cx))
                    .child(row(
                        Text::SettingsAboutLicense,
                        tr(locale, Text::SettingsAboutLicenseValue).into(),
                    ))
                    .child(divider(cx))
                    .child(fps),
            )
            .child(self.update_card(locale, cx))
            .into_any_element()
    }
}

impl App {
    /// 关于页「应用更新」卡片：自动检查开关 + 检查/下载/安装行内状态。
    pub(crate) fn update_card(&self, locale: Locale, cx: &Context<Self>) -> AnyElement {
        let status_color = subtle(cx);
        // 状态行：左侧结果文案，右侧动作按钮 / 进度。
        let (status, action): (SharedString, Option<AnyElement>) = match &self.update {
            UpdateState::Idle => (
                tr(locale, Text::SettingsUpdateNeverChecked).into(),
                Some(update_check_button(locale, cx).into_any_element()),
            ),
            UpdateState::Checking => (tr(locale, Text::SettingsUpdateChecking).into(), None),
            UpdateState::UpToDate => (
                tr(locale, Text::SettingsUpdateUpToDate).into(),
                Some(update_check_button(locale, cx).into_any_element()),
            ),
            UpdateState::Available(release) => (
                fill(
                    tr(locale, Text::SettingsUpdateAvailable),
                    &[("version", &release.version)],
                )
                .into(),
                Some(
                    Button::new("about-update-download")
                        .primary()
                        .label(fill(
                            tr(locale, Text::SettingsUpdateDownloadBtn),
                            &[("version", &release.version)],
                        ))
                        .on_click(cx.listener(|this, _, _, cx| this.start_update_download(cx)))
                        .into_any_element(),
                ),
            ),
            UpdateState::Downloading { received, total } => (
                fill(
                    tr(locale, Text::SettingsUpdateDownloading),
                    &[
                        ("received", &format_bytes(*received)),
                        ("total", &format_bytes(*total)),
                    ],
                )
                .into(),
                Some(
                    Progress::new("about-update-progress")
                        .value(if *total > 0 {
                            *received as f32 / *total as f32 * 100.
                        } else {
                            0.
                        })
                        .w(px(160.))
                        .into_any_element(),
                ),
            ),
            UpdateState::Downloaded { size, .. } => (
                fill(
                    tr(locale, Text::SettingsUpdateInstallReady),
                    &[("size", &format_bytes(*size))],
                )
                .into(),
                Some(
                    Button::new("about-update-install")
                        .primary()
                        .label(tr(locale, Text::SettingsUpdateInstallBtn))
                        .on_click(cx.listener(|this, _, _, cx| this.install_update(cx)))
                        .into_any_element(),
                ),
            ),
            UpdateState::Installing => (tr(locale, Text::SettingsUpdateInstalling).into(), None),
            UpdateState::Failed(reason) => (
                fill(
                    tr(locale, Text::SettingsUpdateFailed),
                    &[("reason", reason)],
                )
                .into(),
                Some(update_check_button(locale, cx).into_any_element()),
            ),
        };

        card(cx)
            .child(setting_row(
                "settings-update-auto",
                tr(locale, Text::SettingsUpdateAutoCheck),
                tr(locale, Text::SettingsUpdateAutoCheckDesc),
                Switch::new("settings-update-auto-check")
                    .checked(self.config.updates.auto_check)
                    .focus_ring(false)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.set_update_auto_check(*checked, cx);
                    }))
                    .into_any_element(),
                cx,
            ))
            .child(divider(cx))
            .child(
                h_flex()
                    .w_full()
                    .min_h(px(52.))
                    .px(px(18.))
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(crate::typography::text())
                            .text_color(status_color)
                            .child(status),
                    )
                    .children(action),
            )
            .into_any_element()
    }
}

/// 「检查更新」按钮（Idle / UpToDate / Failed 三种状态共用）；
/// 用 listener 绑定 `App::check_for_update`（渲染期借用安全，P-010 口径）。
fn update_check_button(locale: Locale, cx: &Context<App>) -> Button {
    Button::new("about-update-check")
        .label(tr(locale, Text::SettingsUpdateCheck))
        .on_click(cx.listener(|this, _, _, cx| this.check_for_update(cx)))
}
