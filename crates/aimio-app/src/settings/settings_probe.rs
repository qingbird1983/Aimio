//! 设置页后台探测:测试连接 / 服务端模型列表 / models.dev 目录更新。
//!
//! 网络只在后台线程(禁 tokio);结果走 mpsc,`ui.waker()` 唤醒,每帧收割。

use std::time::Instant;

use aimio_i18n::Text;
use aimio_translate::{OpenAiCompatible, TranslationProvider};

use crate::app::App;

/// 编辑草稿的探测目标名(与已存基座 id 区分)。
pub(crate) const DRAFT: &str = "draft";

pub(crate) enum ProbeEvent {
    /// 服务端模型列表(编辑对话框左侧列表;仅草稿使用)。
    Models {
        target: String,
        result: Result<Vec<String>, String>,
    },
    /// 测试连接:成功给模型数与耗时,失败给文案(写进通知行)。
    Test {
        target: String,
        result: Result<(usize, u128), String>,
    },
    /// models.dev 目录更新(后台已写缓存)。
    Catalog(Result<aimio_translate::Catalog, String>),
    /// 免费源测试:一句短翻译的结果(成功给译文,失败给原因)。
    Free(Result<String, String>),
}

/// 目录缓存文件:`{cache_dir}/models-dev.json`(清除译文缓存时保留)。
pub(crate) fn catalog_path() -> Option<std::path::PathBuf> {
    aimio_config::cache_dir().map(|dir| dir.join("models-dev.json"))
}

/// 目录距今的天数(无时间戳时 None)。
pub(crate) fn catalog_age_days(catalog: &aimio_translate::Catalog) -> Option<u64> {
    let fetched = catalog.fetched_at?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(now.saturating_sub(fetched) / 86_400)
}

/// 起一个后台探测线程并登记结果通道(旧的在途结果由 target 校验丢弃)。
pub(crate) fn spawn(
    app: &mut App,
    ui: &mut cpui::Ui<'_>,
    work: impl FnOnce() -> ProbeEvent + Send + 'static,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    app.probe_rx = Some(rx);
    let waker = ui.waker();
    std::thread::spawn(move || {
        let event = work();
        let _ = tx.send(event);
        waker.wake();
    });
}

/// 拉取服务端模型列表(编辑对话框「拉取模型」)。
pub(crate) fn fetch_models(
    app: &mut App,
    ui: &mut cpui::Ui<'_>,
    target: &str,
    base_url: String,
    api_key: String,
) {
    let target = target.to_owned();
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    spawn(app, ui, move || {
        let provider =
            OpenAiCompatible::new(base_url, api_key, "test").with_proxy(proxy.as_deref());
        ProbeEvent::Models {
            target,
            result: provider
                .list_models()
                .map_err(|error| error.message(aimio_i18n::Locale::ZhCn)),
        }
    });
}

/// 测试连接(服务行菜单 / 编辑对话框);结果只写通知行。
pub(crate) fn test_connection(
    app: &mut App,
    ui: &mut cpui::Ui<'_>,
    target: &str,
    base_url: String,
    api_key: String,
) {
    let target = target.to_owned();
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    spawn(app, ui, move || {
        let provider =
            OpenAiCompatible::new(base_url, api_key, "test").with_proxy(proxy.as_deref());
        let started = Instant::now();
        ProbeEvent::Test {
            target,
            result: provider
                .list_models()
                .map(|models| (models.len(), started.elapsed().as_millis()))
                .map_err(|error| error.message(aimio_i18n::Locale::ZhCn)),
        }
    });
}

/// 更新 models.dev 目录(模型页底部按钮)。
pub(crate) fn refresh_catalog(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.catalog_loading {
        return;
    }
    app.catalog_loading = true;
    app.catalog_error = None;
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    let path = catalog_path();
    spawn(app, ui, move || {
        match aimio_translate::fetch_catalog(proxy.as_deref()) {
            Ok((catalog, raw, _)) => {
                if let Some(path) = &path {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = aimio_translate::save_catalog_cache(path, &catalog, &raw);
                }
                ProbeEvent::Catalog(Ok(catalog))
            }
            Err(error) => ProbeEvent::Catalog(Err(error.to_string())),
        }
    });
}

/// 测试免费源(翻译页):发一句短翻译,结果写通知行(不写译文缓存)。
pub(crate) fn test_free_source(
    app: &mut App,
    ui: &mut cpui::Ui<'_>,
    source: aimio_translate::FreeSource,
) {
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    let locale = app.locale;
    spawn(app, ui, move || {
        let provider = aimio_translate::build_free(source, proxy.as_deref());
        let request = aimio_translate::TranslationRequest::to_chinese("Hello, world.");
        let cancel = aimio_translate::CancelToken::new();
        ProbeEvent::Free(
            provider
                .translate(&request, &cancel, &mut |_| {})
                .map(|text| text.trim().to_owned())
                .map_err(|error| error.message(locale)),
        )
    });
}

/// 测试翻译模型(翻译页):给当前模型发一句短文本,按它的回复确认连通
/// (与模型页的模型列表探测不同,这里走一次真实翻译请求)。
pub(crate) fn test_model(
    app: &mut App,
    ui: &mut cpui::Ui<'_>,
    base_url: String,
    api_key: String,
    model: String,
    disable_reasoning: bool,
) {
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    let locale = app.locale;
    spawn(app, ui, move || {
        let provider = OpenAiCompatible::new(base_url, api_key, model)
            .with_proxy(proxy.as_deref())
            .disable_reasoning(disable_reasoning);
        let request = aimio_translate::TranslationRequest::to_chinese("Hello, world.");
        let cancel = aimio_translate::CancelToken::new();
        ProbeEvent::Free(
            provider
                .translate(&request, &cancel, &mut |_| {})
                .map(|text| text.trim().to_owned())
                .map_err(|error| error.message(locale)),
        )
    });
}

/// 每帧收割探测结果。
pub(crate) fn poll(app: &mut App) {
    let Some(rx) = app.probe_rx.as_ref() else {
        return;
    };
    let mut events = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(event) => events.push(event),
            Err(std::sync::mpsc::TryRecvError::Empty) => break,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                // 探测线程 panic:结果永不到达,编辑对话框的「测试中/拉取中」不能永挂;
                // 模型页「更新目录」按钮同理,一并解禁(发现 16a)。
                if let Some(edit) = app.settings_edit.as_mut() {
                    edit.busy = None;
                }
                app.catalog_loading = false;
                app.probe_rx = None;
                break;
            }
        }
    }
    for event in events {
        match event {
            ProbeEvent::Models { target, result } => {
                if target != DRAFT || app.settings_edit.is_none() {
                    continue;
                }
                let (fetched, failure) = match result {
                    Ok(ids) => (Some(ids), None),
                    Err(error) => (None, Some(error)),
                };
                let mut empty = false;
                if let Some(edit) = app.settings_edit.as_mut() {
                    edit.busy = None;
                    if let Some(ids) = fetched {
                        merged_available(edit, ids);
                        empty = edit.available.is_empty();
                    }
                }
                let locale = app.locale;
                if let Some(error) = failure {
                    app.message = Some(aimio_i18n::fill(
                        aimio_i18n::tr(locale, Text::FetchModelsFailed),
                        &[("error", &error)],
                    ));
                } else if empty {
                    app.message = Some(aimio_i18n::tr(locale, Text::FetchModelsEmpty).to_owned());
                }
            }
            ProbeEvent::Test { target, result } => {
                if let Some(edit) = app.settings_edit.as_mut()
                    && target == DRAFT
                {
                    edit.busy = None;
                }
                let locale = app.locale;
                app.message = Some(match result {
                    Ok((count, ms)) => aimio_i18n::fill(
                        aimio_i18n::tr(locale, Text::TestConnectionOk),
                        &[("count", &count.to_string()), ("ms", &ms.to_string())],
                    ),
                    Err(error) => aimio_i18n::fill(
                        aimio_i18n::tr(locale, Text::TestConnectionFailed),
                        &[("error", &error)],
                    ),
                });
            }
            ProbeEvent::Free(result) => {
                let locale = app.locale;
                app.message = Some(match result {
                    Ok(text) => aimio_i18n::fill(
                        aimio_i18n::tr(locale, Text::TestFreeOk),
                        &[("text", &text)],
                    ),
                    Err(error) => aimio_i18n::fill(
                        aimio_i18n::tr(locale, Text::TestConnectionFailed),
                        &[("error", &error)],
                    ),
                });
            }
            ProbeEvent::Catalog(result) => {
                app.catalog_loading = false;
                match result {
                    Ok(catalog) => {
                        app.catalog = catalog;
                        app.catalog_error = None;
                    }
                    Err(error) => app.catalog_error = Some(error),
                }
            }
        }
    }
}

/// 拉取结果并入左侧可选列表:目录 ∪ 拉取 ∪ 已添加,去重保序。
fn merged_available(edit: &mut crate::settings::settings_editor::ProviderEdit, ids: Vec<String>) {
    let mut next: Vec<String> = Vec::with_capacity(edit.available.len() + ids.len());
    for id in edit.available.iter().chain(ids.iter()) {
        if !next.contains(id) {
            next.push(id.clone());
        }
    }
    for model in &edit.models {
        if !next.contains(&model.id) {
            next.push(model.id.clone());
        }
    }
    edit.available = next;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dead_probe_thread_releases_the_edit_dialog_busy() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        let mut edit = crate::settings::settings_editor::ProviderEdit::open(None, &app);
        edit.busy = Some(crate::settings::settings_editor::Busy::Test);
        app.settings_edit = Some(edit);
        // 探测线程 panic:sender 消失,结果事件永不到达。
        let (tx, rx) = std::sync::mpsc::channel::<ProbeEvent>();
        app.probe_rx = Some(rx);
        drop(tx);

        poll(&mut app);

        assert!(app.probe_rx.is_none(), "dead channel must be released");
        assert!(
            app.settings_edit.as_ref().expect("edit").busy.is_none(),
            "the edit dialog must not stay busy forever"
        );
    }

    #[test]
    fn a_dead_probe_thread_releases_the_catalog_loading() {
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.catalog_loading = true;
        // 探测线程 panic:sender 消失,目录结果事件永不到达(16a)。
        let (tx, rx) = std::sync::mpsc::channel::<ProbeEvent>();
        app.probe_rx = Some(rx);
        drop(tx);

        poll(&mut app);

        assert!(app.probe_rx.is_none(), "dead channel must be released");
        assert!(
            !app.catalog_loading,
            "the catalog refresh button must not stay disabled forever"
        );
    }
}
