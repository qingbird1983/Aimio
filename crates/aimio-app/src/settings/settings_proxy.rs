//! 设置 › 通用 › 网络代理:启用 / 模式 / 自动检测(结果可见 + 重新检测) /
//! 手动地址(校验提示) / 测试连通性(经当前代理发一次真实探测请求)。
//!
//! 后台探测(自动识别、连通测试)走独立线程 + mpsc,结果每帧在 [`poll`] 收割。

use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread;

use aimio_config::{ProxyAddressError, ProxyMode, normalize_proxy_address};
use aimio_i18n::{Text, fill, tr};
use aimio_update::{DetectedProxy, ProxySource};
use cpui::Ui;

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::{card, group_label, row_divider, setting_row};
use crate::ui::tokens::{SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SETTINGS_ROW_PAD_Y, SPACE_4};

/// 手动地址输入的落盘防抖(秒):无变化满此时长才写盘 + 重建引擎
/// (与侧栏拖宽同款模式;每字符一次原子写 + 重建不可接受)。
const ADDRESS_SAVE_DEBOUNCE: f64 = 0.3;

/// 防抖是否期满:有挂起的变化且距最近一次变化已满 [`ADDRESS_SAVE_DEBOUNCE`]。
fn address_save_due(changed_at: Option<f64>, now: f64) -> bool {
    changed_at.is_some_and(|at| now - at > ADDRESS_SAVE_DEBOUNCE)
}

/// 代理设置的后台状态(放在 App 上跨帧存活)。
#[derive(Default)]
pub(crate) struct ProxyUi {
    /// 自动检测到的本地代理(未检测过或没找到为 None)。
    detected: Option<DetectedProxy>,
    detecting: bool,
    /// 是否已经发起过自动检测(区分「还没检测」与「检测了但没找到」)。
    detected_once: bool,
    testing: bool,
    /// 最近一次连通测试结果:Ok(所用代理 URL) / Err(原因)。
    test_result: Option<Result<String, String>>,
    /// 手动地址最近一次变化时刻(elapsed 秒);防抖期满由 `poll` 统一落盘。
    address_changed_at: Option<f64>,
    detect_rx: Option<Receiver<Option<DetectedProxy>>>,
    test_rx: Option<Receiver<Result<String, String>>>,
}

impl ProxyUi {
    /// 自动检测到的代理 URL(自动模式生效时用)。
    pub(crate) fn detected_url(&self) -> Option<&str> {
        self.detected.as_ref().map(|item| item.url.as_str())
    }
}

/// 当前生效的代理 URL:未启用返回 None;自动取检测结果,手动取规范化地址。
pub(crate) fn effective_proxy(app: &App) -> Option<String> {
    crate::boot::static_proxy_from_config(&app.config.proxy, app.proxy_ui.detected_url())
}

/// 每帧:收割检测 / 测试结果;自动模式首次启用(或切到自动)时发起一次后台检测。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    let mut changed = false;
    {
        let state = &mut app.proxy_ui;
        if let Some(rx) = state.detect_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    state.detected = result;
                    state.detecting = false;
                    changed = true;
                }
                Err(TryRecvError::Empty) => state.detect_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    state.detecting = false;
                    changed = true;
                }
            }
        }
        if let Some(rx) = state.test_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    state.testing = false;
                    state.test_result = Some(result);
                }
                Err(TryRecvError::Empty) => state.test_rx = Some(rx),
                Err(TryRecvError::Disconnected) => state.testing = false,
            }
        }
    }
    if changed {
        // 自动模式的可用代理变了:按当前代理重建翻译引擎。
        app.refresh_translation_engine();
    }
    // 手动地址输入的防抖落盘:`poll` 每帧都跑(不依赖设置页活着),改完地址
    // 300ms 无变化即写盘 + 重建;切页 / 关设置页也不会丢挂起的落盘
    // (关窗另有 handle_close_request 的 save_config 兜底)。
    if address_save_due(app.proxy_ui.address_changed_at, ui.elapsed().as_secs_f64()) {
        app.proxy_ui.address_changed_at = None;
        save_config(app);
    }
    let proxy = &app.config.proxy;
    let auto_pending = proxy.enabled
        && proxy.mode == ProxyMode::Auto
        && !app.proxy_ui.detected_once
        && !app.proxy_ui.detecting;
    if auto_pending {
        start_detect(app, ui);
    }
}

/// 后台识别本机代理(系统设置 → 环境变量 → 常见本地端口)。
fn start_detect(app: &mut App, ui: &mut Ui<'_>) {
    if app.proxy_ui.detecting {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    app.proxy_ui.detect_rx = Some(rx);
    app.proxy_ui.detecting = true;
    app.proxy_ui.detected_once = true;
    let waker = ui.waker();
    thread::spawn(move || {
        let _ = tx.send(aimio_update::detect_local_proxy());
        waker.wake();
    });
}

/// 后台经当前代理发一次 204 探针请求,结果写进测试状态。
fn start_test(app: &mut App, ui: &mut Ui<'_>) {
    if app.proxy_ui.testing {
        return;
    }
    let Some(url) = effective_proxy(app) else {
        return;
    };
    let (tx, rx) = std::sync::mpsc::channel();
    app.proxy_ui.test_rx = Some(rx);
    app.proxy_ui.testing = true;
    app.proxy_ui.test_result = None;
    let waker = ui.waker();
    thread::spawn(move || {
        let result = aimio_update::test_proxy(&url).map(|()| url.clone());
        let _ = tx.send(result);
        waker.wake();
    });
}

/// 代理分组(调用方给 group_label 之后)。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let locale = app.locale;
    group_label(ui, tr(locale, Text::SettingsGroupProxy));
    card(ui, |ui| {
        setting_row(
            ui,
            tr(locale, Text::SettingsProxyEnabled),
            tr(locale, Text::SettingsProxyEnabledDesc),
            |ui| {
                let mut enabled = app.config.proxy.enabled;
                ui.switch(&mut enabled, "");
                if enabled != app.config.proxy.enabled {
                    app.config.proxy.enabled = enabled;
                    if !enabled {
                        app.proxy_ui.testing = false;
                        app.proxy_ui.test_result = None;
                    }
                    save_config(app);
                }
            },
        );
        if !app.config.proxy.enabled {
            return;
        }
        row_divider(ui);
        setting_row(
            ui,
            tr(locale, Text::SettingsProxyMode),
            tr(locale, Text::SettingsProxyModeDesc),
            |ui| {
                let mut mode = app.config.proxy.mode;
                ui.segmented(&mut mode).children(|group| {
                    group.item(ProxyMode::Auto, tr(locale, Text::SettingsProxyAuto));
                    group.item(ProxyMode::Manual, tr(locale, Text::SettingsProxyManual));
                });
                if mode != app.config.proxy.mode {
                    app.config.proxy.mode = mode;
                    app.proxy_ui.test_result = None;
                    save_config(app);
                }
            },
        );
        row_divider(ui);
        match app.config.proxy.mode {
            ProxyMode::Auto => auto_row(app, ui),
            ProxyMode::Manual => manual_row(app, ui),
        }
        row_divider(ui);
        test_row(app, ui);
    });
}

/// 自动模式行:检测中 / 已识别(URL + 来源) / 未找到 + 右侧「重新检测」。
fn auto_row(app: &mut App, ui: &mut Ui<'_>) {
    let locale = app.locale;
    let detecting = app.proxy_ui.detecting;
    let status = if detecting || !app.proxy_ui.detected_once {
        tr(locale, Text::SettingsProxyDetecting).to_owned()
    } else if let Some(detected) = &app.proxy_ui.detected {
        let source = tr(
            locale,
            match detected.source {
                ProxySource::System => Text::SettingsProxySourceSystem,
                ProxySource::Env => Text::SettingsProxySourceEnv,
                ProxySource::LocalPort => Text::SettingsProxySourceLocalPort,
            },
        );
        fill(
            tr(locale, Text::SettingsProxyDetected),
            &[("url", &detected.url), ("source", source)],
        )
    } else {
        tr(locale, Text::SettingsProxyNotFound).to_owned()
    };
    let redetect = tr(locale, Text::SettingsProxyRedetect);
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let mut again = false;
    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_4)
        .px(SETTINGS_ROW_PAD_X)
        .py(SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.text(status)
                .text_size(small)
                .text_color(muted)
                .truncate();
            ui.spacer();
            if ui.button(redetect).outline().disabled(detecting).clicked() {
                again = true;
            }
        });
    if again {
        start_detect(app, ui);
    }
}

/// 手动模式行:标签 + 实时校验提示(有效地址 / 空 / 无效红字) + 输入框。
fn manual_row(app: &mut App, ui: &mut Ui<'_>) {
    let locale = app.locale;
    let label = tr(locale, Text::SettingsProxyAddress);
    let placeholder = tr(locale, Text::SettingsProxyAddressPlaceholder);
    let (hint, bad) = match normalize_proxy_address(&app.config.proxy.address) {
        Ok(url) => (
            fill(
                tr(locale, Text::SettingsProxyAddressResolved),
                &[("url", &url)],
            ),
            false,
        ),
        Err(ProxyAddressError::Empty) => (
            tr(locale, Text::SettingsProxyAddressEmpty).to_owned(),
            false,
        ),
        Err(ProxyAddressError::Invalid) => (
            tr(locale, Text::SettingsProxyAddressInvalid).to_owned(),
            true,
        ),
    };
    let size = ui.theme().font_size;
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let danger = ui.theme().danger;
    let mut changed = false;
    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_4)
        .px(SETTINGS_ROW_PAD_X)
        .py(SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.column().w_fill().gap(3.).children(|ui| {
                ui.text(label).text_size(size);
                ui.text(hint.clone())
                    .text_size(small)
                    .text_color(if bad { danger } else { muted })
                    .truncate();
            });
            if ui
                .text_input(&mut app.config.proxy.address)
                .focus_ring(false)
                .placeholder(placeholder)
                .w(260)
                .changed()
            {
                changed = true;
            }
        });
    if changed {
        // 地址改了:旧的连通测试结果作废;写盘与引擎重建走 300ms 防抖
        // (校验提示直接读即时值,不受防抖影响)。
        app.proxy_ui.test_result = None;
        app.proxy_ui.address_changed_at = Some(ui.elapsed().as_secs_f64());
    }
}

/// 测试连通性行:右侧状态(测试中… / 连通正常(url) / 连接失败原因) + 「测试」按钮。
fn test_row(app: &mut App, ui: &mut Ui<'_>) {
    let locale = app.locale;
    let label = tr(locale, Text::SettingsProxyTest);
    let button = tr(locale, Text::SettingsProxyTestButton);
    let testing = app.proxy_ui.testing;
    let status = if testing {
        Some((
            tr(locale, Text::SettingsProxyTesting).to_owned(),
            false,
            String::new(),
        ))
    } else {
        match &app.proxy_ui.test_result {
            Some(Ok(url)) => Some((
                fill(tr(locale, Text::SettingsProxyTestOk), &[("url", url)]),
                false,
                String::new(),
            )),
            Some(Err(error)) => {
                let text = fill(
                    tr(locale, Text::SettingsProxyTestFailed),
                    &[("error", error)],
                );
                Some((text.clone(), true, text))
            }
            None => None,
        }
    };
    let can_test = effective_proxy(app).is_some();
    let size = ui.theme().font_size;
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let danger = ui.theme().danger;
    let mut run = false;
    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_4)
        .px(SETTINGS_ROW_PAD_X)
        .py(SETTINGS_ROW_PAD_Y)
        .children(|ui| {
            ui.text(label).text_size(size);
            ui.spacer();
            if let Some((text, bad, tip)) = status {
                let element = ui
                    .text(text.clone())
                    .text_size(small)
                    .text_color(if bad { danger } else { muted })
                    .truncate();
                if !tip.is_empty() {
                    element.tooltip(tip);
                }
            }
            if ui
                .button(button)
                .outline()
                .disabled(!can_test || testing)
                .clicked()
            {
                run = true;
            }
        });
    if run {
        start_test(app, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::{ADDRESS_SAVE_DEBOUNCE, address_save_due};

    #[test]
    fn address_save_waits_for_the_debounce_window() {
        let now = 100.0;
        // 变化后窗口期内不落盘,期满才落。
        assert!(!address_save_due(Some(now), now));
        assert!(!address_save_due(
            Some(now),
            now + ADDRESS_SAVE_DEBOUNCE - 0.05
        ));
        assert!(address_save_due(
            Some(now),
            now + ADDRESS_SAVE_DEBOUNCE + 0.05
        ));
        // 没有挂起的变化永不触发。
        assert!(!address_save_due(None, now + 999.0));
    }
}
