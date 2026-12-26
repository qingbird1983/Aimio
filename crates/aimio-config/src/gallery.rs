//! 宫格 / 列表视图与排序设置（Phase-16）：视图模式、全局排序、每目录覆盖。
//!
//! 缺字段按默认补齐、未知枚举值回退默认；不改 FORMAT_VERSION。

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::lenient::lenient_enum;

/// 文档库显示方式（全局记忆）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GalleryView {
    #[default]
    Grid,
    List,
}

lenient_enum!(GalleryView {
    "grid" => GalleryView::Grid,
    "list" => GalleryView::List,
});

/// 排序字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GallerySortField {
    #[default]
    Title,
    Created,
    Modified,
    Accessed,
}

lenient_enum!(GallerySortField {
    "title" => GallerySortField::Title,
    "created" => GallerySortField::Created,
    "modified" => GallerySortField::Modified,
    "accessed" => GallerySortField::Accessed,
});

/// 排序方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GallerySortOrder {
    #[default]
    Asc,
    Desc,
}

lenient_enum!(GallerySortOrder {
    "asc" => GallerySortOrder::Asc,
    "desc" => GallerySortOrder::Desc,
});

/// 完整排序规则（全局或某目录覆盖）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GallerySort {
    pub field: GallerySortField,
    pub order: GallerySortOrder,
    pub folders_first: bool,
}

impl Default for GallerySort {
    fn default() -> Self {
        Self {
            field: GallerySortField::Title,
            order: GallerySortOrder::Asc,
            folders_first: true,
        }
    }
}

/// 文档库视图与排序设置。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GallerySettings {
    /// 全局显示方式（宫格 / 列表）。
    pub view: GalleryView,
    /// 全局排序（无目录覆盖时生效）。
    pub sort: GallerySort,
    /// 每目录覆盖：归一化目录路径 → 排序规则；存在即「仅此文件夹」。
    pub folder_sorts: BTreeMap<String, GallerySort>,
    /// 目录最近访问（进入目录时记录；归一化目录路径 → Unix 秒）。
    pub folder_accessed: BTreeMap<String, u64>,
}

/// 目录覆盖 key：去 `\\?\` 前缀（`\\?\UNC\` 还原为 `\\` UNC 形式，审计 35·15③）
/// + 反斜杠统一 + ASCII 小写（零依赖纯函数）。
///
/// 限制：大小写折叠会把大小写仅不同的两个真实目录折叠成同一 key——Windows 客户端
/// 连大小写敏感远端共享（Samba/ext4）时，`Docs/` 与 `docs/` 的排序覆盖与访问时间会
/// 互相串写；NTFS/映射盘主场景不受影响。纯函数无法获知远端大小写语义，仅登记不处理。
pub fn folder_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned(),
    };
    text.replace('/', "\\").to_ascii_lowercase()
}

impl GallerySettings {
    /// 某目录生效的排序与是否处于「仅此文件夹」覆盖。
    pub fn sort_for(&self, dir: &Path) -> (GallerySort, bool) {
        let key = folder_key(dir);
        match self.folder_sorts.get(&key) {
            Some(sort) => (*sort, true),
            None => (self.sort, false),
        }
    }

    pub fn set_sort_global(&mut self, sort: GallerySort) {
        self.sort = sort;
    }

    pub fn set_sort_folder(&mut self, dir: &Path, sort: GallerySort) {
        self.folder_sorts.insert(folder_key(dir), sort);
    }

    pub fn clear_folder_sort(&mut self, dir: &Path) {
        self.folder_sorts.remove(&folder_key(dir));
    }

    /// 目录最近访问时间（Unix 秒）；未进入过为 None。
    pub fn accessed_at(&self, dir: &Path) -> Option<u64> {
        self.folder_accessed.get(&folder_key(dir)).copied()
    }

    pub fn set_accessed_at(&mut self, dir: &Path, secs: u64) {
        self.folder_accessed.insert(folder_key(dir), secs);
        // 封顶：丢弃过期记录；仍超上限时只留最近访问的 N 条。
        self.folder_accessed
            .retain(|_, at| secs.saturating_sub(*at) <= FOLDER_ACCESSED_MAX_AGE_SECS);
        if self.folder_accessed.len() > FOLDER_ACCESSED_MAX_ENTRIES {
            let mut by_time: Vec<(String, u64)> = self
                .folder_accessed
                .iter()
                .map(|(key, at)| (key.clone(), *at))
                .collect();
            by_time.sort_by_key(|a| std::cmp::Reverse(a.1));
            self.folder_accessed = by_time
                .into_iter()
                .take(FOLDER_ACCESSED_MAX_ENTRIES)
                .collect();
        }
    }
}

/// 目录访问记录保留窗口（秒，约半年）。
const FOLDER_ACCESSED_MAX_AGE_SECS: u64 = 180 * 24 * 60 * 60;
/// 目录访问记录条数上限。
const FOLDER_ACCESSED_MAX_ENTRIES: usize = 200;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_override_wins_and_follow_global_clears_it() {
        let dir = Path::new(r"\\?\F:\Docs\Notes");
        let mut settings = GallerySettings::default();
        let (sort, overridden) = settings.sort_for(dir);
        assert_eq!(sort, GallerySort::default());
        assert!(!overridden);

        let custom = GallerySort {
            field: GallerySortField::Modified,
            order: GallerySortOrder::Desc,
            folders_first: false,
        };
        settings.set_sort_folder(dir, custom);
        assert_eq!(settings.sort_for(dir), (custom, true));
        assert_eq!(
            settings.sort_for(Path::new(r"f:/docs/notes")),
            (custom, true),
            "key is normalized across prefix, slash and case"
        );
        assert_eq!(
            settings.sort_for(Path::new(r"F:\Docs\Other")),
            (GallerySort::default(), false)
        );

        settings.clear_folder_sort(dir);
        assert_eq!(settings.sort_for(dir), (GallerySort::default(), false));
    }

    #[test]
    fn unknown_values_fall_back_to_defaults() {
        let settings: GallerySettings = serde_json::from_str(
            r#"{"view":"tiles","sort":{"field":"size","order":"sideways","folders_first":false}}"#,
        )
        .expect("lenient settings");
        assert_eq!(settings.view, GalleryView::Grid);
        assert_eq!(settings.sort.field, GallerySortField::Title);
        assert_eq!(settings.sort.order, GallerySortOrder::Asc);
        assert!(!settings.sort.folders_first);
    }

    #[test]
    fn folder_accessed_prunes_stale_and_caps_entries() {
        let mut settings = GallerySettings::default();
        let now = 1_800_000_000;
        settings.set_accessed_at(
            Path::new(r"F:\Docs\stale"),
            now - FOLDER_ACCESSED_MAX_AGE_SECS - 1,
        );
        settings.set_accessed_at(Path::new(r"F:\Docs\fresh"), now);
        assert!(
            settings.accessed_at(Path::new(r"F:\Docs\stale")).is_none(),
            "stale access records are pruned"
        );
        assert_eq!(settings.accessed_at(Path::new(r"F:\Docs\fresh")), Some(now));
        for index in 0..(FOLDER_ACCESSED_MAX_ENTRIES + 20) {
            settings.set_accessed_at(Path::new(&format!(r"F:\Docs\{index}")), now + index as u64);
        }
        assert_eq!(settings.folder_accessed.len(), FOLDER_ACCESSED_MAX_ENTRIES);
        assert!(
            settings.accessed_at(Path::new(r"F:\Docs\fresh")).is_none(),
            "oldest entries are evicted beyond the cap"
        );
        assert!(
            settings
                .accessed_at(Path::new(&format!(
                    r"F:\Docs\{}",
                    FOLDER_ACCESSED_MAX_ENTRIES + 19
                )))
                .is_some()
        );
    }

    #[test]
    fn config_round_trips_gallery_settings() {
        let dir = std::env::temp_dir().join(format!(
            "aimio-config-gallery-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("config.json");
        let mut config = crate::Config::default();
        config.gallery.view = GalleryView::List;
        config.gallery.set_sort_global(GallerySort {
            field: GallerySortField::Modified,
            order: GallerySortOrder::Desc,
            folders_first: false,
        });
        let folder_sort = GallerySort {
            field: GallerySortField::Accessed,
            order: GallerySortOrder::Asc,
            folders_first: true,
        };
        config
            .gallery
            .set_sort_folder(Path::new(r"F:\Docs\Sub"), folder_sort);
        config
            .gallery
            .set_accessed_at(Path::new(r"F:\Docs\Sub"), 1_700_000_000);
        config.save(&path).expect("save");
        let loaded = crate::Config::load(&path).expect("load");
        assert_eq!(loaded.gallery, config.gallery);
        assert_eq!(
            loaded.gallery.accessed_at(Path::new(r"f:/docs/sub")),
            Some(1_700_000_000)
        );
        assert_eq!(
            loaded.gallery.sort_for(Path::new(r"f:/docs/sub")),
            (folder_sort, true)
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
