//! 译文缓存：按内容键存取译文，JSON 落盘。

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// 落盘格式版本；读到别的版本直接拒绝加载，避免误读旧格式。
const FORMAT_VERSION: u32 = 1;

/// 每个 scope 默认保留的条目上限。当前文档正在用的键不受此限。
pub const MAX_CACHE_ENTRIES_PER_SCOPE: usize = 1000;

/// 作用域分隔符：真实键 = `{scope}\u{1}{key}`。`\u{1}` 不出现在哈希键（hex）里，不会歧义。
const SCOPE_SEPARATOR: char = '\u{1}';

/// 缓存读写失败。
#[derive(Debug)]
pub enum CacheError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Version { found: u32, expected: u32 },
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CacheError::Io(error) => write!(f, "cache io error: {error}"),
            CacheError::Json(error) => write!(f, "cache json error: {error}"),
            CacheError::Version { found, expected } => {
                write!(f, "cache format version {found}, expected {expected}")
            }
        }
    }
}

impl std::error::Error for CacheError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CacheError::Io(error) => Some(error),
            CacheError::Json(error) => Some(error),
            CacheError::Version { .. } => None,
        }
    }
}

impl From<std::io::Error> for CacheError {
    fn from(error: std::io::Error) -> Self {
        CacheError::Io(error)
    }
}

impl From<serde_json::Error> for CacheError {
    fn from(error: serde_json::Error) -> Self {
        CacheError::Json(error)
    }
}

/// 译文缓存：内容键 → 译文。
///
/// 键由 `content_key` 生成，值是译文文本（保留 Markdown 标记）。用 `BTreeMap` 让落盘内容
/// 按键排序，重复保存不产生无意义 diff。
///
/// 缓存带**作用域**（模型名 + 提示词版本，见 [`TranslationCache::set_scope`]）：
/// 同一段原文在不同模型下的译文分别存取，换模型后旧译文不再冒充新模型的产物；
/// 旧作用域的条目保留在文件里，换回来仍命中（省 token）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranslationCache {
    entries: BTreeMap<String, String>,
    scope: String,
    /// 只读回退作用域：旧版本的缓存键（如迁移前的 `{provider}/{model}/prompt-v{N}`）。
    /// 只参与 `get`，新译文永远写当前 `scope`。
    fallback_scopes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    entries: BTreeMap<String, String>,
}

impl TranslationCache {
    /// 空缓存（空作用域：键原样使用，兼容无作用域的旧文件）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置作用域（如 `deepseek-flash` + 提示词版本）。之后的每次存取都用
    /// `{scope}{分隔}{key}` 作为真实键；作用域不同互不命中。
    pub fn set_scope(&mut self, scope: impl Into<String>) {
        self.scope = scope.into();
    }

    /// 设置只读回退作用域（兼容迁移前的旧缓存）。命中回退条目时不搬移、不覆盖；
    /// 新译文仍写主作用域，因此切走后旧条目不会被改写。
    pub fn set_fallback_scopes(&mut self, scopes: impl IntoIterator<Item = String>) {
        self.fallback_scopes = scopes.into_iter().collect();
    }

    /// 单个回退作用域的便捷入口（旧调用点与测试用）。
    pub fn set_fallback_scope(&mut self, scope: Option<String>) {
        self.set_fallback_scopes(scope);
    }

    /// 指定作用域下的真实键。
    fn scoped_in(scope: &str, key: &str) -> String {
        if scope.is_empty() {
            key.to_owned()
        } else {
            format!("{scope}{SCOPE_SEPARATOR}{key}")
        }
    }

    /// 作用域化的真实键。
    fn scoped(&self, key: &str) -> String {
        Self::scoped_in(&self.scope, key)
    }

    /// 取译文；先查当前作用域，再依次查只读回退作用域；未命中返回 `None`。
    pub fn get(&self, key: &str) -> Option<&str> {
        if let Some(value) = self.entries.get(&self.scoped(key)) {
            return Some(value);
        }
        for scope in &self.fallback_scopes {
            if let Some(value) = self.entries.get(&Self::scoped_in(scope, key)) {
                return Some(value);
            }
        }
        None
    }

    /// 写入（或覆盖）一条译文。
    pub fn insert(&mut self, key: impl Into<String>, translation: impl Into<String>) {
        let key = key.into();
        let scoped = self.scoped(&key);
        self.entries.insert(scoped, translation.into());
    }

    /// 按 scope 裁剪：每个 scope 最多 `max_per_scope` 条；`keep_keys` 对应的条目
    /// （当前文档正在用的）无论多少都保留。不同 scope 互不挤占。
    ///
    /// 只约束历史残留，不约束正在显示的译文——所以当前文档超过上限时也不会被删。
    pub fn prune(&mut self, keep_keys: &[String], max_per_scope: usize) {
        if self.entries.len() <= max_per_scope {
            return;
        }
        let keep: HashSet<String> = keep_keys.iter().map(|key| self.scoped(key)).collect();
        let mut grouped: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for (scoped, value) in std::mem::take(&mut self.entries) {
            let scope = scoped
                .split_once(SCOPE_SEPARATOR)
                .map(|(scope, _)| scope.to_owned())
                .unwrap_or_default();
            grouped.entry(scope).or_default().push((scoped, value));
        }
        for entries in grouped.into_values() {
            let keep_count = entries.iter().filter(|(key, _)| keep.contains(key)).count();
            let mut allowed_others = max_per_scope.max(keep_count) - keep_count;
            for (key, value) in entries {
                if keep.contains(&key) {
                    self.entries.insert(key, value);
                } else if allowed_others > 0 {
                    allowed_others -= 1;
                    self.entries.insert(key, value);
                }
            }
        }
    }

    /// 条目数（所有作用域合计）。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 从文件加载缓存；文件不存在视为空缓存（首次翻译还没有缓存文件）。
    pub fn load(path: &Path) -> Result<Self, CacheError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(CacheError::Io(error)),
        };
        let file: CacheFile = serde_json::from_str(&text)?;
        if file.version != FORMAT_VERSION {
            return Err(CacheError::Version {
                found: file.version,
                expected: FORMAT_VERSION,
            });
        }
        Ok(Self {
            entries: file.entries,
            scope: String::new(),
            fallback_scopes: Vec::new(),
        })
    }

    /// 写入文件（覆盖）。落盘走原子写：写一半崩溃不留半截缓存文件。
    pub fn save(&self, path: &Path) -> Result<(), CacheError> {
        // 缓存目录可能还没建（首次翻译）；顺手创建，否则原子写会因父目录不存在失败。
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = CacheFile {
            version: FORMAT_VERSION,
            entries: self.entries.clone(),
        };
        write_atomic(path, serde_json::to_string(&file)?.as_bytes())?;
        Ok(())
    }
}

fn temp_path_for(path: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let mut name = OsString::from(".");
    match path.file_name() {
        Some(file) => name.push(file),
        None => name.push("aimio"),
    }
    name.push(format!(".{}.{seq}.aimio-tmp", std::process::id()));
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(name),
        _ => PathBuf::from(name),
    }
}

/// 原子写：先写同目录唯一临时文件（fsync 落盘）再改名覆盖目标。
///
/// 供译文缓存与模型目录缓存共用；唯一临时名避免多窗口并发保存时互相截断。
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    let tmp = temp_path_for(path);
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        use std::io::Write as _;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "aimio-cache-{}-{name}-{nanos}.json",
            std::process::id()
        ))
    }

    #[test]
    fn round_trips_entries() {
        let path = temp_path("roundtrip");
        let mut cache = TranslationCache::new();
        cache.insert("aaa", "第一段译文");
        cache.save(&path).expect("save");

        let loaded = TranslationCache::load(&path).expect("load");
        assert_eq!(loaded.get("aaa"), Some("第一段译文"));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn save_leaves_no_temporary_behind() {
        // 独立子目录：系统临时目录里并行测试（models.dev 目录缓存等）也会写 `.aimio-tmp`，
        // 扫描整层会把别人的文件当成本测试的残留。
        let dir = std::env::temp_dir().join(format!("aimio-cache-tmp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("cache.json");
        let mut cache = TranslationCache::new();
        cache.insert("k", "v");
        cache.save(&path).expect("save");

        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".aimio-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn scopes_do_not_hit_each_others_entries() {
        let mut cache = TranslationCache::new();
        cache.set_scope("model-a\u{1}1");
        cache.insert("k", "A 的译文");
        assert_eq!(cache.get("k"), Some("A 的译文"));

        // 换模型：同一段原文的键不再命中——旧译文不能冒充新模型的产物。
        cache.set_scope("model-b\u{1}1");
        assert_eq!(cache.get("k"), None);
        cache.insert("k", "B 的译文");

        // 换回来：旧作用域的条目仍在，命中不重译。
        cache.set_scope("model-a\u{1}1");
        assert_eq!(cache.get("k"), Some("A 的译文"));
    }

    #[test]
    fn prune_limits_each_scope_independently() {
        let mut cache = TranslationCache::new();
        for scope in ["a", "b"] {
            cache.set_scope(scope);
            for index in 0..15 {
                cache.insert(format!("k{index}"), format!("v{index}"));
            }
        }
        cache.prune(&[], 10);
        assert_eq!(cache.len(), 20);
        cache.set_scope("a");
        assert_eq!(cache.get("k0"), Some("v0"));
        cache.set_scope("b");
        assert_eq!(cache.get("k0"), Some("v0"));
    }

    #[test]
    fn prune_keeps_in_use_keys_beyond_the_limit() {
        let mut cache = TranslationCache::new();
        let mut keep = Vec::new();
        for index in 0..15 {
            let key = format!("k{index:02}");
            cache.insert(key.clone(), format!("v{index}"));
            if index >= 13 {
                keep.push(key);
            }
        }
        cache.prune(&keep, 10);
        assert_eq!(cache.len(), 10);
        assert!(keep.iter().all(|key| cache.get(key).is_some()));
    }

    #[test]
    fn prune_keeps_every_in_use_key_even_over_the_limit() {
        let mut cache = TranslationCache::new();
        let mut keep = Vec::new();
        for index in 0..15 {
            let key = format!("k{index:02}");
            cache.insert(key.clone(), format!("v{index}"));
            keep.push(key);
        }
        cache.prune(&keep, 10);
        assert_eq!(cache.len(), 15);
    }

    #[test]
    fn empty_scope_keeps_keys_verbatim() {
        let mut cache = TranslationCache::new();
        cache.insert("k", "v");
        assert_eq!(cache.entries.get("k").map(String::as_str), Some("v"));
    }

    #[test]
    fn fallback_scope_reads_old_entries_without_writing_them() {
        let mut cache = TranslationCache::new();
        cache.set_scope("deepseek-flash/prompt-v1");
        cache.insert("k", "旧译文");

        // 升级到带 provider 的新作用域：旧键仍命中。
        cache.set_scope("deepseek/deepseek-flash/prompt-v1");
        cache.set_fallback_scope(Some("deepseek-flash/prompt-v1".to_owned()));
        assert_eq!(cache.get("k"), Some("旧译文"));

        // 新译文写主作用域；主作用域优先，不被旧值盖住。
        cache.insert("k2", "新译文");
        assert_eq!(cache.get("k2"), Some("新译文"));
        assert!(
            cache
                .entries
                .contains_key("deepseek/deepseek-flash/prompt-v1\u{1}k2")
        );

        cache.insert("k", "新译文");
        assert_eq!(cache.get("k"), Some("新译文"));
        assert_eq!(
            cache.entries.get("deepseek-flash/prompt-v1\u{1}k"),
            Some(&"旧译文".to_owned())
        );
    }

    #[test]
    fn without_a_fallback_scope_old_entries_stay_hidden() {
        let mut cache = TranslationCache::new();
        cache.set_scope("deepseek-flash/prompt-v1");
        cache.insert("k", "旧译文");

        cache.set_scope("deepseek-2/deepseek-flash/prompt-v1");
        assert_eq!(cache.get("k"), None);
    }

    #[test]
    fn missing_file_loads_as_empty() {
        let cache = TranslationCache::load(Path::new("definitely-not-here-8f3a.json"));
        assert!(cache.expect("empty").is_empty());
    }

    #[test]
    fn rejects_other_format_versions() {
        let path = temp_path("version");
        std::fs::write(&path, r#"{"version":99,"entries":{}}"#).expect("seed");
        let error = TranslationCache::load(&path).expect_err("version mismatch");
        assert!(matches!(
            error,
            CacheError::Version {
                found: 99,
                expected: 1
            }
        ));
        std::fs::remove_file(&path).ok();
    }
}
