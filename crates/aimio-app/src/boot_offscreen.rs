//! 离屏自检 App 装配（自 `boot.rs` 外移守 600 行门禁；审计 33·8）。
//!
//! 只服务 `examples/shot.rs` 与测试 harness：默认配置 + mock provider，
//! 不读不写真实配置。页面/后缀语法见 [`offscreen`] 文档。

use aimio_config::{Config, ProxyMode, ProxySettings, Theme, TranslationEngine};
use std::path::PathBuf;

use crate::app::App;

/// 离屏自检(`examples/shot.rs`)用的 App:默认配置 + mock provider,不读不写真实配置。
/// `page`:`empty` / `fresh` / `fresh-library` / `document` / `preview` / `settings[.分区]` /
/// `gallery` / `home` / `library-roots` / `editor`（纯源码布局）;`path` 对 document/preview/editor 是文档、对 gallery 是目录、
/// 对 home 可给最近打开样本文档。`workspace` 给侧栏准备一个工作区(离屏下同步扫描,不走后台线程;
/// `fresh` / `fresh-library` 不展开树,分别模拟启动时打开主页 / 资料库的折叠态)。`dark` 同时决定
/// cpui 主题与文档色板。
pub(crate) fn offscreen(
    page: &str,
    path: Option<PathBuf>,
    workspace: Option<PathBuf>,
    dark: bool,
) -> App {
    // 离屏与实机共用一套文案：catalog 必须先安装。
    // 自检后缀:`document+translation` 直接进入译文视图;`+translate-run` 就绪后自动开译;
    // `+both` 用对照模式(原始 + 引用译文);`+full` 用全宽正文;`+status` 显示状态栏内容。
    let (page, proxy_mode) = if let Some(page) = page.strip_suffix("+proxy-manual") {
        (page, Some(ProxyMode::Manual))
    } else if let Some(page) = page.strip_suffix("+proxy") {
        (page, Some(ProxyMode::Auto))
    } else {
        (page, None)
    };
    let (page, reading_large) = page
        .strip_suffix("+reading-large")
        .map_or((page, false), |page| (page, true));
    let (page, both) = page
        .strip_suffix("+both")
        .map_or((page, false), |page| (page, true));
    let (page, run_translate) = page
        .strip_suffix("+translate-run")
        .map_or((page, false), |page| (page, true));
    let (page, translation) = page
        .strip_suffix("+translation")
        .map_or((page, false), |page| (page, true));
    let (page, full_width) = page
        .strip_suffix("+full")
        .map_or((page, false), |page| (page, true));
    let (page, show_status) = page
        .strip_suffix("+status")
        .map_or((page, false), |page| (page, true));
    // 自检后缀 `+formats-empty`：资料库格式全不选（设置页提示 / 侧栏与宫格空态）。
    let (page, formats_empty) = page
        .strip_suffix("+formats-empty")
        .map_or((page, false), |page| (page, true));
    // 自检后缀 `+list`：文档库列表视图（Phase-16）。
    let (page, list_view) = page
        .strip_suffix("+list")
        .map_or((page, false), |page| (page, true));
    let (page, section) = page.split_once('/').unwrap_or((page, ""));
    let mut config = Config {
        theme: if dark { Theme::Dark } else { Theme::Light },
        // 离屏测试固定中文，避免随机器系统语言漂移。
        language: aimio_i18n::LocaleChoice::Fixed(aimio_i18n::Locale::ZhCn),
        // 打开文档会按 config.default_layout 重置布局,所以预览/源码页要在配置里指定。
        default_layout: match page {
            "preview" | "wysiwyg" => aimio_config::DefaultLayout::Preview,
            "editor" => aimio_config::DefaultLayout::Source,
            _ => aimio_config::DefaultLayout::Split,
        },
        body_width: if full_width {
            aimio_config::BodyWidth::Full
        } else {
            aimio_config::BodyWidth::default()
        },
        show_status_bar: show_status,
        // 分组首页/概览自检：启动策略默认主页；fresh-library 自检「启动时打开=资料库」。
        startup: if page == "fresh-library" {
            aimio_config::Startup::Library
        } else {
            aimio_config::Startup::Home
        },
        // 自检后缀 `+reading-large`：大字号/大行距，对照阅读排版偏好生效。
        reading_font_size: if reading_large {
            22
        } else {
            Config::default().reading_font_size
        },
        reading_line_height: if reading_large {
            1.9
        } else {
            Config::default().reading_line_height
        },
        // 自检时侧栏保持可见(实机默认打开文档收起侧栏)。
        opened_file_hides_sidebar: false,
        ..Config::default()
    };
    if formats_empty {
        config.display.library.formats.clear();
    }
    if list_view {
        config.gallery.view = aimio_config::GalleryView::List;
    }
    if let Some(mode) = proxy_mode {
        config.proxy = ProxySettings {
            enabled: true,
            mode,
            address: if mode == ProxyMode::Manual {
                "7890".to_owned()
            } else {
                String::new()
            },
        };
    }
    let provider = crate::boot::build_provider(true, &config, None);
    let startup = match page {
        "document" | "preview" | "editor" | "wysiwyg" => path.clone(),
        _ => None,
    };
    let mut app = App::new(startup, true, config, None, None, provider);
    // 离屏/自检不弹真实系统文件对话框；测试经公开钩子注入选择（ADR-0012）。
    app.dialogs.enable_mock();
    app.offscreen_unlock = page == "wysiwyg";
    // Q-158：离屏自检不读取真实用户缓存（测试稳定/不把个人目录带进截图）；目录视为已处理=空。
    app.catalog_loaded = true;
    // 打开文档会重置 translation_on，所以译文视图在文档就绪后再切（`App::ui` 里兑现）。
    app.translation_side_by_side = both;
    if both {
        app.offscreen_translation = Some(true);
    } else if translation {
        app.offscreen_translation = Some(false);
    }
    app.debug_translate = run_translate;
    let roots: Vec<PathBuf> = workspace
        .as_ref()
        .map(|dir| {
            dir.to_string_lossy()
                .split(';')
                .filter(|part| !part.is_empty())
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default();
    if matches!(page, "fresh" | "fresh-library") {
        // 自检：模拟真实启动（配置里已有工作区，但树全部折叠到一级分组、停在启动分组）。
        app.active_workspace = roots.first().cloned();
        app.workspaces = roots;
    } else {
        // 自检可以给多个工作区(分号分隔),验证多行布局;实机由文件对话框逐个添加。
        for root in &roots {
            crate::workspace::sidebar::add_workspace(&mut app, root.clone());
        }
    }
    if !app.workspaces.is_empty() {
        // 离屏没有后台线程的调度,直接同步扫描一次。
        app.scanned = app
            .workspaces
            .iter()
            .map(|root| (root.clone(), crate::workspace::scan(root)))
            .collect();
        app.scan_rx = None;
        app.full_scan_done = true;
    }
    match page {
        "settings" => {
            app.open_settings();
            app.settings_section = match section {
                "appearance" => crate::settings::Section::Appearance,
                "display" => crate::settings::Section::Display,
                "model" | "models" => {
                    // 截图/自检:三个真实品牌,核对 logo、卡片高度与右缘对齐(不联网)。
                    for (id, name, base, kind, count) in [
                        (
                            "deepseek",
                            "DeepSeek",
                            "https://api.deepseek.com",
                            aimio_config::ProviderKind::DeepSeek,
                            1,
                        ),
                        (
                            "minimax",
                            "minimax.cn",
                            "https://api.minimax.io/v1",
                            aimio_config::ProviderKind::Custom,
                            4,
                        ),
                        (
                            "opencode",
                            "opencode.ai",
                            "https://opencode.ai/zen/go/v1",
                            aimio_config::ProviderKind::OpenCodeGo,
                            3,
                        ),
                    ] {
                        app.config.providers.push(aimio_config::ProviderProfile {
                            id: id.to_owned(),
                            name: name.to_owned(),
                            kind,
                            base_url: base.to_owned(),
                            protocol: aimio_config::Protocol::OpenAi,
                            api_key: String::new(),
                            key_env: None,
                            enabled: Some(true),
                            models: (0..count)
                                .map(|index| {
                                    aimio_config::ModelProfile::new(format!("model-{index}"))
                                })
                                .collect(),
                        });
                    }
                    crate::settings::Section::Models
                }
                "translation" => crate::settings::Section::Translation,
                // 自检:翻译页「大模型」分支要一个可用基座(本地端点,不联网)。
                "translation-model" => {
                    app.config.providers.push(aimio_config::ProviderProfile {
                        id: "demo".to_owned(),
                        name: "本地 Ollama".to_owned(),
                        kind: aimio_config::ProviderKind::Custom,
                        base_url: "http://127.0.0.1:11434/v1".to_owned(),
                        protocol: aimio_config::Protocol::OpenAi,
                        api_key: String::new(),
                        key_env: None,
                        enabled: Some(true),
                        models: vec![
                            aimio_config::ModelProfile::new("llama3.2"),
                            aimio_config::ModelProfile::new("qwen2.5"),
                        ],
                    });
                    app.config.set_translation_model("demo", "llama3.2");
                    app.config.features.translation.engine = TranslationEngine::Model;
                    crate::settings::Section::Translation
                }
                "library" => crate::settings::Section::Library,
                "shortcuts" => crate::settings::Section::Shortcuts,
                "about" => crate::settings::Section::About,
                _ => crate::settings::Section::General,
            };
        }
        "gallery" => {
            if let Some(dir) = path {
                crate::gallery::open(&mut app, dir);
            }
        }
        "home" | "quick-open" => {
            // 自检：`--path` 给最近打开样本文档（`home`/`quick-open` 共用；`--workspace` 经添加工作区
            // 自动记最近工作区）。`quick-open` 额外打开弹层面板（空查询显示最近）。
            if let Some(doc) = path.clone()
                && doc.is_file()
            {
                app.config.recent.insert(
                    0,
                    aimio_config::RecentDocument {
                        path: doc.display().to_string(),
                        opened_at: 1,
                    },
                );
            }
            app.enter_home();
            if page == "quick-open" {
                crate::shell::quick_open::open_state(&mut app);
            }
        }
        "library-roots" => app.enter_library_roots(),
        _ => {}
    }
    app
}

/// 等全部真实后台工作（文档 / 宫格目录与根 / 文件夹摘要 / 本地图片）落地后再 settle；
/// lib 单测共用（集成测试用 `tests/common::wait_idle`）。
#[cfg(test)]
pub(crate) fn wait_idle(harness: &mut cpui_test::Harness<App>, millis: u64) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(millis);
    loop {
        harness.frame();
        if !harness.app.background_pending() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "后台工作超时: {millis}ms 仍有在途任务"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.settle();
}
