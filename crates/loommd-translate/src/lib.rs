//! 翻译域纯逻辑：块切分与内容哈希键、失效判定、译文缓存、provider 抽象、对照视图与导出。
//!
//! 依赖边界（standards/01 §2）：零 UI；**网络只在本 crate**（provider 实现层）。
//!
//! 典型流程（Q-007 翻译闭环在此之上组装）：
//!
//! ```
//! use loommd_md::Document;
//! use loommd_translate::{TranslationCache, plan, split_units};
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
mod free;
mod key;
mod mock;
mod openai;
mod plan;
mod provider;
mod unit;
mod view;

pub use cache::{CacheError, MAX_CACHE_ENTRIES_PER_SCOPE, TranslationCache};
pub use catalog::{
    CATALOG_STALE_SECS, CATALOG_URL, Catalog, CatalogError, CatalogModel, fetch as fetch_catalog,
    find_model as find_catalog_model, load_cache as load_catalog_cache,
    save_cache as save_catalog_cache, vendor_models as catalog_models_for,
};
pub use free::{FREE_FORMAT_VERSION, FreeSource, Prepared, Segment, build as build_free, prepare};
pub use key::content_key;
pub use mock::EchoProvider;
pub use openai::{ENV_API_KEY, ENV_BASE_URL, ENV_MODEL, OpenAiCompatible, env_overrides};
pub use plan::{Plan, plan};
pub use provider::{
    CancelToken, PROMPT_VERSION, ProviderError, SYSTEM_PROMPT, TranslationProvider,
    TranslationRequest,
};
pub use unit::{TranslationUnit, UnitKind, split_units};
pub use view::{
    HeadingAnchor, TRANSLATE_LINK_PREFIX, ViewMode, cache_path, export_path, export_translation,
    legacy_cache_path, load_cache, render_blocks, render_view, render_view_anchored,
};
