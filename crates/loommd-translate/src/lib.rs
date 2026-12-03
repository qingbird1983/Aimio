//! 翻译域纯逻辑：块切分与内容哈希键、失效判定、译文缓存。
//!
//! 依赖边界（standards/01 §2）：零 UI；网络只在本 crate 的 provider 层（Q-007 引入）。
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
mod key;
mod plan;
mod unit;

pub use cache::{CacheError, TranslationCache};
pub use key::content_key;
pub use plan::{Plan, plan};
pub use unit::{TranslationUnit, UnitKind, split_units};
