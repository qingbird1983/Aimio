//! 翻译域纯逻辑：块切分与内容哈希键、失效判定、译文缓存、provider 抽象、对照视图与导出。
//!
//! 依赖边界（standards/01 §2）：零 UI；**网络只在本 crate**（provider 实现层）。
//!
//! 典型流程（Q-007 翻译闭环在此之上组装）：
//!
//! ```
//! use aimio_markdown::parse::Document;
//! use aimio_translate::{TranslationCache, plan, split_units};
//!
//! let doc = Document::parse("# 标题\n\n正文").unwrap();
//! let units = split_units(&doc);
//! let mut cache = TranslationCache::new();
//!
//! // 首轮：全部待译
//! let first = plan(&units, &cache);
//! assert_eq!(first.missing, vec![0, 1]);
//!
//! // 译文写回缓存后：同一文档不再重复翻译
//! for index in &first.missing {
//!     cache.insert(units[*index].key(), "译文");
//! }
//! assert!(plan(&units, &cache).missing.is_empty());
//! ```

mod cache;
mod catalog;
mod commit;
mod export;
mod free;
mod key;
mod mock;
mod openai;
mod parse;
mod plan;
mod probe;
mod projection;
mod provider;
mod session;
mod unit;
mod view;
mod window;

pub use cache::{CacheError, MAX_CACHE_ENTRIES_PER_SCOPE, TranslationCache};
pub use catalog::{
    CATALOG_URL, Catalog, CatalogError, CatalogModel, fetch as fetch_catalog,
    load_cache as load_catalog_cache, save_cache as save_catalog_cache,
    vendor_models as catalog_models_for,
};
pub use commit::OrderedCommitter;
pub use export::{
    clear_cache_directory, clear_domain_cache, clear_legacy_translation_cache, export_is_expected,
    is_source_target,
};
pub use free::{FREE_FORMAT_VERSION, FreeSource, build as build_free};
pub use key::content_key;
pub use mock::EchoProvider;
pub use openai::{
    ENV_API_KEY, ENV_BASE_URL, ENV_MODEL, OpenAiCompatible, env_overrides, is_local_endpoint,
};
pub use parse::{Parsed, parse_units};
pub use plan::{Plan, plan};
pub use probe::{
    catalog_age_days, catalog_path, fetch_models, load_catalog, refresh_catalog, test_connection,
    test_free_source, test_model,
};
pub use projection::project_translation;
pub use provider::{
    CancelToken, PROMPT_VERSION, ProviderError, SYSTEM_PROMPT, TranslationProvider,
    TranslationRequest,
};
pub use session::{
    CACHE_SAVE_INTERVAL, STREAM_REFRESH, TranslateEvent, UnitResult, should_flush_cache,
    spawn_session,
};
pub use unit::{TranslationUnit, UnitKind, split_units};
pub use view::{
    DOMAIN_FREE, DOMAIN_MODEL, LOOSE_BUCKET, TRANSLATE_LINK_PREFIX, TRANSLATE_THIS_TOKEN,
    TRANSLATION_DIR, UNTRANSLATED_TOKEN, ViewMode, cache_path, directory_cache_bucket, export_path,
    export_translation, folded_path, legacy_cache_path, load_cache, normalized_path_text,
    render_view, same_path_resolved, same_spelling, workspace_cache_bucket,
};
pub use window::{
    select_window_targets, should_pump_window, translation_targets, visible_source_blocks,
};

// 代理应用与 `aimio-update` 共用单一实现（审计 16·20）：Q-064 的代理基础设施
// 归更新通道 crate，翻译 provider 的 agent 构造复用之，消除两份人肉同步拷贝。
pub(crate) use aimio_update::apply_proxy;
