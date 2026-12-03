//! 译文缓存：按内容键存取译文，JSON 落盘。

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// 落盘格式版本；读到别的版本直接拒绝加载，避免误读旧格式。
const FORMAT_VERSION: u32 = 1;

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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranslationCache {
    entries: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    entries: BTreeMap<String, String>,
}

impl TranslationCache {
    /// 空缓存。
    pub fn new() -> Self {
        Self::default()
    }

    /// 取译文；未命中返回 `None`。
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// 写入（或覆盖）一条译文。
    pub fn insert(&mut self, key: impl Into<String>, translation: impl Into<String>) {
        self.entries.insert(key.into(), translation.into());
    }

    /// 条目数。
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
        })
    }

    /// 写入文件（覆盖）。
    pub fn save(&self, path: &Path) -> Result<(), CacheError> {
        let file = CacheFile {
            version: FORMAT_VERSION,
            entries: self.entries.clone(),
        };
        std::fs::write(path, serde_json::to_string(&file)?)?;
        Ok(())
    }
}
