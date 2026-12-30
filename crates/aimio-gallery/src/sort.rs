//! 宫格 / 列表共用排序规则与列表时间显示格式（Phase-16；零 UI）。
//!
//! 排序对宫格卡片与列表行同时生效：`entries_from_listing`（懒加载管线）经 `sort_entries` 排序。
//! 默认 `标题 + 升序 + 文件夹优先`，与 Phase-16 之前的宫格顺序一致。

use std::cmp::Ordering;
use std::path::Path;

use aimio_config::{GallerySettings, GallerySort};
use aimio_i18n::Locale;
use aimio_workspace::Kind;

use crate::index::{GalleryEntry, ListRow, display_name};

/// 配置排序 → 共用排序规则（Phase-18 从 app `gallery/data.rs` 迁入）。
pub fn to_sort_spec(sort: GallerySort) -> SortSpec {
    SortSpec {
        field: match sort.field {
            aimio_config::GallerySortField::Title => SortField::Title,
            aimio_config::GallerySortField::Created => SortField::Created,
            aimio_config::GallerySortField::Modified => SortField::Modified,
            aimio_config::GallerySortField::Accessed => SortField::Accessed,
        },
        order: match sort.order {
            aimio_config::GallerySortOrder::Asc => SortOrder::Asc,
            aimio_config::GallerySortOrder::Desc => SortOrder::Desc,
        },
        folders_first: sort.folders_first,
    }
}

/// 当前目录生效的排序（每目录覆盖优先，否则全局；`current_dir` 为空 = 无目录上下文）。
pub fn effective_sort(
    current_dir: Option<&Path>,
    settings: &GallerySettings,
) -> (GallerySort, bool) {
    match current_dir {
        Some(dir) => settings.sort_for(dir),
        None => (settings.sort, false),
    }
}

/// 排序字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    Title,
    Created,
    Modified,
    Accessed,
}

/// 排序方向（只翻转同组内的字段比较；文件夹优先与空时间值不随之翻转）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Asc,
    Desc,
}

/// 排序规则（全局或某目录覆盖的完整规则）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortSpec {
    pub field: SortField,
    pub order: SortOrder,
    pub folders_first: bool,
}

impl Default for SortSpec {
    fn default() -> Self {
        Self {
            field: SortField::Title,
            order: SortOrder::Asc,
            folders_first: true,
        }
    }
}

/// 应用内最近打开时间查询（App 从 `config.recent` 构造；未命中 = None）。
pub type RecentLookup<'a> = &'a dyn Fn(&Path) -> Option<u64>;

/// 按排序规则原地重排条目（宫格与列表共用）。
///
/// 排序键统一用**显示名**（Markdown 去 `.md`、其它格式保留全名、目录原名；审计 45：
/// 此前宫格按含扩展原名排序而列表按显示名排序，`note.md` / `note-1.md` 顺序不一致）。
pub(crate) fn sort_entries(entries: &mut [GalleryEntry], sort: SortSpec) {
    // 预计算显示名与小写显示名，避免比较阶段反复分配（千项目录切目录时排序一次）。
    let mut keyed: Vec<(String, String, GalleryEntry)> = entries
        .iter()
        .map(|entry| {
            let name = display_name(entry);
            let lower = name.to_lowercase();
            (name, lower, entry.clone())
        })
        .collect();
    keyed.sort_by(|(na, la, a), (nb, lb, b)| compare(a, na, la, b, nb, lb, sort));
    for (slot, (_, _, entry)) in entries.iter_mut().zip(keyed) {
        *slot = entry;
    }
}

/// 两两比较（与 [`sort_entries`] 同一规则）：目录前纸的单遍最小值扫描用。
pub(crate) fn compare_two(a: &GalleryEntry, b: &GalleryEntry, sort: SortSpec) -> Ordering {
    let (na, nb) = (display_name(a), display_name(b));
    let (la, lb) = (na.to_lowercase(), nb.to_lowercase());
    compare(a, &na, &la, b, &nb, &lb, sort)
}

fn compare(
    a: &GalleryEntry,
    na: &str,
    la: &str,
    b: &GalleryEntry,
    nb: &str,
    lb: &str,
    sort: SortSpec,
) -> Ordering {
    compare_fields(
        SortFields {
            name: na,
            lower: la,
            dir: is_dir(a),
            created: a.created,
            modified: a.modified,
            accessed: a.accessed,
        },
        SortFields {
            name: nb,
            lower: lb,
            dir: is_dir(b),
            created: b.created,
            modified: b.modified,
            accessed: b.accessed,
        },
        sort,
    )
}

struct SortFields<'a> {
    name: &'a str,
    lower: &'a str,
    dir: bool,
    created: Option<u64>,
    modified: Option<u64>,
    accessed: Option<u64>,
}

fn compare_fields(a: SortFields<'_>, b: SortFields<'_>, sort: SortSpec) -> Ordering {
    if sort.folders_first {
        let dirs = b.dir.cmp(&a.dir);
        if dirs != Ordering::Equal {
            return dirs;
        }
    }
    let primary = match sort.field {
        SortField::Title => match sort.order {
            SortOrder::Asc => a.lower.cmp(b.lower),
            SortOrder::Desc => b.lower.cmp(a.lower),
        },
        SortField::Created => time_cmp(a.created, b.created, sort.order),
        SortField::Modified => time_cmp(a.modified, b.modified, sort.order),
        SortField::Accessed => time_cmp(a.accessed, b.accessed, sort.order),
    };
    // 名称 tiebreak 保证确定性（与方向无关）。
    primary
        .then_with(|| a.lower.cmp(b.lower))
        .then_with(|| a.name.cmp(b.name))
}

fn is_dir(entry: &GalleryEntry) -> bool {
    matches!(entry.kind, Kind::Directory)
}

/// 列表行排序（与宫格条目同一比较规则：文件夹优先、空时间恒末尾、名称 tiebreak）。
pub(crate) fn sort_list_rows(rows: &mut [ListRow], sort: SortSpec) {
    let mut keyed: Vec<(String, ListRow)> = rows
        .iter()
        .map(|row| (row.name.to_lowercase(), row.clone()))
        .collect();
    keyed.sort_by(|(ka, a), (kb, b)| {
        compare_fields(
            SortFields {
                name: &a.name,
                lower: ka,
                dir: a.dir,
                created: a.created,
                modified: a.modified,
                accessed: a.accessed,
            },
            SortFields {
                name: &b.name,
                lower: kb,
                dir: b.dir,
                created: b.created,
                modified: b.modified,
                accessed: b.accessed,
            },
            sort,
        )
    });
    for (slot, (_, row)) in rows.iter_mut().zip(keyed) {
        *slot = row;
    }
}

/// 时间比较：空值恒在组内末尾，不随方向翻转。
fn time_cmp(a: Option<u64>, b: Option<u64>, order: SortOrder) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => match order {
            SortOrder::Asc => x.cmp(&y),
            SortOrder::Desc => y.cmp(&x),
        },
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// 本地时间分解值（年/月/日/时/分；时区换算由 App 平台层完成）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
}

/// 列表时间列显示文本：当年 `M月D日 HH:MM`，跨年带年份；英文用短月份；空值 `—`。
pub fn format_time(time: Option<LocalTime>, current_year: u16, locale: Locale) -> String {
    let Some(t) = time else {
        return "—".to_owned();
    };
    match locale {
        Locale::ZhCn => {
            if t.year == current_year {
                format!("{}月{}日 {:02}:{:02}", t.month, t.day, t.hour, t.minute)
            } else {
                format!(
                    "{}年{}月{}日 {:02}:{:02}",
                    t.year, t.month, t.day, t.hour, t.minute
                )
            }
        }
        Locale::EnUs => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let month = MONTHS
                .get(usize::from(t.month).saturating_sub(1))
                .copied()
                .unwrap_or("?");
            if t.year == current_year {
                format!("{month} {} {:02}:{:02}", t.day, t.hour, t.minute)
            } else {
                format!(
                    "{month} {}, {} {:02}:{:02}",
                    t.day, t.year, t.hour, t.minute
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::FolderDoc;
    use std::path::PathBuf;

    fn entry(name: &str, dir: bool, created: Option<u64>, modified: Option<u64>) -> GalleryEntry {
        GalleryEntry {
            path: PathBuf::from(name),
            name: name.to_owned(),
            kind: if dir { Kind::Directory } else { Kind::File },
            child_count: 0,
            front: None::<FolderDoc>,
            layers: 0,
            modified,
            created,
            accessed: None,
            summary_loaded: true,
        }
    }

    fn names(entries: &[GalleryEntry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    #[test]
    fn default_sort_matches_legacy_directory_first_then_case_insensitive_name() {
        let mut items = vec![
            entry("b.md", false, None, None),
            entry("A.md", false, None, None),
            entry("sub", true, None, None),
        ];
        sort_entries(&mut items, SortSpec::default());
        assert_eq!(names(&items), vec!["sub", "A.md", "b.md"]);
    }

    #[test]
    fn desc_reverses_within_folder_group_only() {
        let mut items = vec![
            entry("a.md", false, None, None),
            entry("b.md", false, None, None),
            entry("sub", true, None, None),
        ];
        let sort = SortSpec {
            order: SortOrder::Desc,
            ..SortSpec::default()
        };
        sort_entries(&mut items, sort);
        assert_eq!(names(&items), vec!["sub", "b.md", "a.md"]);
    }

    #[test]
    fn folders_first_off_mixes_entries_by_name() {
        let mut items = vec![
            entry("z", true, None, None),
            entry("a.md", false, None, None),
        ];
        let sort = SortSpec {
            folders_first: false,
            ..SortSpec::default()
        };
        sort_entries(&mut items, sort);
        assert_eq!(names(&items), vec!["a.md", "z"]);
    }

    #[test]
    fn gallery_and_list_share_display_name_sort_key() {
        // 审计 45 附录：note.md / note-1.md 在宫格与列表里顺序一致（都按显示名，去 .md）。
        let mut items = vec![
            entry("note-1.md", false, None, None),
            entry("note.md", false, None, None),
        ];
        sort_entries(&mut items, SortSpec::default());
        assert_eq!(names(&items), vec!["note.md", "note-1.md"]);

        let mut rows = crate::index::list_rows(&items);
        sort_list_rows(&mut rows, SortSpec::default());
        let row_names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(row_names, vec!["note", "note-1"]);
        assert_eq!(
            items.iter().map(display_name).collect::<Vec<_>>(),
            row_names
        );
    }

    #[test]
    fn missing_time_always_sorts_last_in_both_directions() {
        for order in [SortOrder::Asc, SortOrder::Desc] {
            let mut items = vec![
                entry("none.md", false, None, None),
                entry("old.md", false, None, Some(10)),
                entry("new.md", false, None, Some(20)),
            ];
            sort_entries(
                &mut items,
                SortSpec {
                    field: SortField::Modified,
                    order,
                    folders_first: true,
                },
            );
            assert_eq!(items.last().unwrap().name, "none.md", "{order:?}");
            let expected = if order == SortOrder::Asc {
                vec!["old.md", "new.md", "none.md"]
            } else {
                vec!["new.md", "old.md", "none.md"]
            };
            assert_eq!(names(&items), expected);
        }
    }

    #[test]
    fn format_time_covers_same_year_cross_year_empty_and_english() {
        let t = LocalTime {
            year: 2026,
            month: 12,
            day: 9,
            hour: 15,
            minute: 34,
        };
        assert_eq!(format_time(Some(t), 2026, Locale::ZhCn), "12月9日 15:34");
        assert_eq!(
            format_time(Some(t), 2027, Locale::ZhCn),
            "2026年12月9日 15:34"
        );
        assert_eq!(format_time(Some(t), 2026, Locale::EnUs), "Dec 9 15:34");
        assert_eq!(format_time(None, 2026, Locale::ZhCn), "—");
        assert_eq!(format_time(None, 2026, Locale::EnUs), "—");
    }

    #[test]
    fn config_sort_maps_and_directory_override_wins() {
        let mut settings = GallerySettings::default();
        let sort = GallerySort {
            field: aimio_config::GallerySortField::Modified,
            order: aimio_config::GallerySortOrder::Desc,
            folders_first: false,
        };
        settings.set_sort_folder(Path::new(r"F:\Docs"), sort);
        let (effective, scoped) = effective_sort(Some(Path::new(r"F:\Docs")), &settings);
        assert!(scoped);
        assert_eq!(effective, sort);
        assert_eq!(
            to_sort_spec(effective),
            SortSpec {
                field: SortField::Modified,
                order: SortOrder::Desc,
                folders_first: false,
            }
        );
        let (global, scoped) = effective_sort(Some(Path::new(r"F:\Other")), &settings);
        assert!(!scoped);
        assert_eq!(global, settings.sort);
        let (no_dir, scoped) = effective_sort(None, &settings);
        assert!(!scoped);
        assert_eq!(no_dir, settings.sort);
    }
}
