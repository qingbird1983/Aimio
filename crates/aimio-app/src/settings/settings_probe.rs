//! 设置页后台探测:测试连接 / 服务端模型列表 / models.dev 目录更新。
//!
//! 网络只在后台线程(禁 tokio);结果走 mpsc,`ui.waker()` 唤醒,每帧收割。

use aimio_i18n::t;
use std::time::Instant;

use aimio_translate::{OpenAiCompatible, TranslationProvider};

use crate::app::{App, MainView};
use crate::settings::Section;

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
    spawn_on(app, ui, Slot::Probe, work);
}

/// 结果通道落点(审计 18·9):目录更新与普通探测分流,互不覆盖。
pub(crate) enum Slot {
    Probe,
    Catalog,
}

fn spawn_on(
    app: &mut App,
    ui: &mut cpui::Ui<'_>,
    slot: Slot,
    work: impl FnOnce() -> ProbeEvent + Send + 'static,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    match slot {
        Slot::Probe => app.probe_rx = Some(rx),
        Slot::Catalog => app.catalog_rx = Some(rx),
    }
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
                .map_err(|error| crate::i18n::provider_error(&error)),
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
                .map_err(|error| crate::i18n::provider_error(&error)),
        }
    });
}

/// 目录缓存是否处于使用现场（设置 → 模型页）；离开即释放（Q-158 懒加载）。
fn catalog_active(app: &App) -> bool {
    app.main_view == MainView::Settings && app.settings_section == Section::Models
}

/// 进入设置「模型」页时首次后台加载本地目录缓存（Q-158）；不阻塞 UI 帧。
pub(crate) fn ensure_catalog_loaded(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.catalog_loaded || app.catalog_loading {
        return;
    }
    app.catalog_loading = true;
    app.catalog_error = None;
    let path = catalog_path();
    spawn_on(app, ui, Slot::Catalog, move || {
        let catalog = path
            .map(|path| aimio_translate::load_catalog_cache(&path))
            .unwrap_or_default();
        ProbeEvent::Catalog(Ok(catalog))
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
    // 独立通道(审计 18·9):更新目录期间点「测试连接」不再覆盖本探测——
    // 旧实现里目录结果会发进已被接管的通道,静默失败且按钮错误禁用。
    spawn_on(
        app,
        ui,
        Slot::Catalog,
        move || match aimio_translate::fetch_catalog(proxy.as_deref()) {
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
        },
    );
}

/// 测试免费源(翻译页):发一句短翻译,结果写通知行(不写译文缓存)。
pub(crate) fn test_free_source(
    app: &mut App,
    ui: &mut cpui::Ui<'_>,
    source: aimio_translate::FreeSource,
) {
    let proxy = crate::settings::settings_proxy::effective_proxy(app);
    spawn(app, ui, move || {
        let provider = aimio_translate::build_free(source, proxy.as_deref());
        let request = aimio_translate::TranslationRequest::to_chinese("Hello, world.");
        let cancel = aimio_translate::CancelToken::new();
        ProbeEvent::Free(
            provider
                .translate(&request, &cancel, &mut |_| {})
                .map(|text| text.trim().to_owned())
                .map_err(|error| crate::i18n::provider_error(&error)),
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
                .map_err(|error| crate::i18n::provider_error(&error)),
        )
    });
}

/// 每帧收割探测结果(probe 与 catalog 两条通道分开收割,互不复位,审计 18·9)。
pub(crate) fn poll(app: &mut App) {
    // Q-158：离开设置「模型」页即释放模型目录常驻内存。
    if app.catalog_loaded && !catalog_active(app) {
        app.catalog = aimio_translate::Catalog::default();
        app.catalog_loaded = false;
    }
    if let Some(rx) = app.catalog_rx.as_ref() {
        let mut events = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(event) => events.push(event),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // 目录线程 panic:`catalog_loading` 只由本通道解禁(发现 16a)。
                    app.catalog_loading = false;
                    app.catalog_rx = None;
                    break;
                }
            }
        }
        for event in events {
            handle(app, event);
        }
    }
    let Some(rx) = app.probe_rx.as_ref() else {
        return;
    };
    let mut events = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(event) => events.push(event),
            Err(std::sync::mpsc::TryRecvError::Empty) => break,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                // 探测线程 panic:结果永不到达,编辑对话框的「测试中/拉取中」不能永挂
                // (发现 16a;目录状态归 catalog 通道管)。
                if let Some(edit) = app.settings_edit.as_mut() {
                    edit.busy = None;
                }
                app.probe_rx = None;
                break;
            }
        }
    }
    for event in events {
        handle(app, event);
    }
}

/// 单个探测事件的落地。
fn handle(app: &mut App, event: ProbeEvent) {
    match event {
        ProbeEvent::Models { target, result } => {
            if target != DRAFT || app.settings_edit.is_none() {
                return;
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
            if let Some(error) = failure {
                app.message =
                    Some(t!("settings-fetch-models-failed", error = error.to_string()).to_string());
            } else if empty {
                app.message = Some(t!("settings-fetch-models-empty").to_string());
            }
        }
        ProbeEvent::Test { target, result } => {
            if let Some(edit) = app.settings_edit.as_mut()
                && target == DRAFT
            {
                edit.busy = None;
            }
            app.message = Some(match result {
                Ok((count, ms)) => {
                    t!("settings-test-connection-ok", count = count, ms = ms as u64).to_string()
                }
                Err(error) => {
                    t!("settings-test-connection-failed", error = error.to_string()).to_string()
                }
            });
        }
        ProbeEvent::Free(result) => {
            app.message = Some(match result {
                Ok(text) => t!("settings-test-free-ok", text = text).to_string(),
                Err(error) => {
                    t!("settings-test-connection-failed", error = error.to_string()).to_string()
                }
            });
        }
        ProbeEvent::Catalog(result) => {
            app.catalog_loading = false;
            match result {
                Ok(catalog) => {
                    app.catalog = catalog;
                    app.catalog_loaded = true;
                    app.catalog_error = None;
                }
                Err(error) => app.catalog_error = Some(error),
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

    fn sample_catalog() -> aimio_translate::Catalog {
        aimio_translate::Catalog {
            models: vec![aimio_translate::CatalogModel {
                vendor_key: "demo".to_owned(),
                vendor_name: "Demo".to_owned(),
                base_url: None,
                id: "demo-1".to_owned(),
                name: Some("Demo 1".to_owned()),
                context_window: Some(4096),
                max_output: Some(1024),
                reasoning: Vec::new(),
                attachment: false,
                input_modalities: vec!["text".to_owned()],
            }],
            vendor_count: 1,
            fetched_at: None,
        }
    }

    #[test]
    fn catalog_is_lazy_and_released_after_leaving_models_section() {
        // 启动：不读模型目录（Q-158）。
        let mut app = crate::app::App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        assert!(!app.catalog_loaded, "startup must not load the catalog");
        assert!(app.catalog.is_empty());

        // 不在模型页时即使结果落地也会在下一帧释放。
        handle(&mut app, ProbeEvent::Catalog(Ok(sample_catalog())));
        poll(&mut app);
        assert!(!app.catalog_loaded);
        assert!(app.catalog.is_empty());

        // 在设置→模型页：加载结果保留。
        app.main_view = MainView::Settings;
        app.settings_section = Section::Models;
        handle(&mut app, ProbeEvent::Catalog(Ok(sample_catalog())));
        poll(&mut app);
        assert!(app.catalog_loaded);
        assert_eq!(app.catalog.len(), 1);

        // 切到其它设置分区：立即释放（不在「设置→模型」使用现场）。
        app.settings_section = Section::General;
        poll(&mut app);
        assert!(!app.catalog_loaded);
        assert!(app.catalog.is_empty());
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
        // 目录线程 panic:sender 消失,结果事件永不到达(16a)。目录状态只归
        // catalog_rx 复位(审计 18·9:probe 分支不再越权复位)。
        let (tx, rx) = std::sync::mpsc::channel::<ProbeEvent>();
        app.catalog_rx = Some(rx);
        drop(tx);

        poll(&mut app);

        assert!(app.catalog_rx.is_none(), "dead channel must be released");
        assert!(
            !app.catalog_loading,
            "the catalog refresh button must not stay disabled forever"
        );
    }
}
