//! 工作区扫描：把一个文件夹变成侧栏树要的数据（纯逻辑，不碰 UI）。
//!
//! 规则：
//! - 只收 `.md` / `.markdown` 文件（扩展名不区分大小写）；
//! - 目录一律列出（含暂无 Markdown 的空目录）——「新建文件夹」必须立刻在树 / 宫格出现，
//!   否则动作看起来无效（Q-052 反馈）；用户接着往里新建文档即可；
//! - 跳过点开头的目录（`.git` / `.idea` 等）与 `node_modules` / `target`；
//! - **不跟随符号链接**：避免目录环与指向工作区外的分支；
//! - 排序：目录在前、文件在后，同组按名称不区分大小写。
//!
//! 读取失败（权限、路径消失）一律跳过该条目，不 panic——工作区少一个目录不该让窗口起不来。

pub(crate) mod document;
pub(crate) mod document_trail;
pub(crate) mod filter;
pub(crate) mod home;
pub(crate) mod library_overview;
pub(crate) mod links;
pub(crate) mod outline;
pub(crate) mod panes;
pub(crate) mod reading_geometry;
pub(crate) mod scroll_motion;
#[cfg(test)]
mod scroll_persist_tests;
pub(crate) mod scroll_sync;
pub(crate) mod section;
pub(crate) mod sidebar;
pub(crate) mod sidebar_row;
pub(crate) mod status_bar;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use aimio_config::{Config, RecentDocument};

/// 不进入的目录：构建产物与依赖目录，对文档阅读没有意义且体量巨大。
const IGNORED_DIRS: &[&str] = &["node_modules", "target"];

/// 单个工作区的扫描条目上限（文件 + 目录合计，Q-083）：误把整盘当工作区时
/// 停止递归，而不是把几十万条目全部驻内存。超过即置 `truncated`，树上提示。
pub const SCAN_MAX_ENTRIES: usize = 50_000;

/// 一个工作区的扫描结果：条目树 + 是否被上限截断。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanOutcome {
    pub entries: Vec<Entry>,
    pub truncated: bool,
}

/// 条目种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Directory,
    File,
}

/// 侧栏树里的一项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    /// 目录的子项；文件恒为空。
    pub children: Vec<Entry>,
}

impl Entry {
    fn directory(path: PathBuf, name: String, children: Vec<Entry>) -> Self {
        Self {
            path,
            name,
            kind: Kind::Directory,
            children,
        }
    }

    fn file(path: PathBuf, name: String) -> Self {
        Self {
            path,
            name,
            kind: Kind::File,
            children: Vec::new(),
        }
    }
}

/// 统一成平台原生分隔符（Windows 上把正斜杠换成反斜杠）。
///
/// 工作区根可能来自配置文件（正斜杠），而扫描拼出的子路径是原生分隔符；不统一的话
/// 同一路径在窗口标题里会一半正斜杠一半反斜杠。
pub fn native(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().replace('/', "\\"))
    } else {
        path.to_path_buf()
    }
}

/// 把路径变成绝对路径：已是绝对则原样返回；相对路径按进程工作目录解析。
///
/// 工作区必须存绝对路径——相对路径的语义依赖启动目录，同一个目录会因为启动方式不同
/// 解析到别处，侧栏于是出现两个同名工作区（实测：`tmp\samples` 与 `F:\...\tmp\samples` 并存）。
/// 解析不到（路径不存在）时原样返回，交给调用方按"不存在"处理。
pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return plain(path);
    }
    let Ok(resolved) = std::fs::canonicalize(path) else {
        return path.to_path_buf();
    };
    // Windows 的 `canonicalize` 会加 `\\?\` 扩展前缀，去掉它保持路径可读。
    plain(&resolved)
}

/// 去掉 Windows `canonicalize` 的 `\\?\` 扩展前缀（不做 IO），
/// 让宫格栈、侧栏树与工作区配置用同一种写法比较。
pub fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

/// 把配置里的路径全部规范化成绝对路径：工作区与最近文档各来一遍。
///
/// 相对路径的语义依赖启动目录，同一个目录会以不同写法在侧栏出现两次；
/// 规范化既统一写法也去重（同一目录的不同写法解析到同一个键）。
/// 解析**失败**的条目原样保留、按原字符串去重——网络盘离线、移动硬盘未挂载只是
/// 暂时的，静默删掉会让用户下次启动找不到工作区，还得重新添加一遍。
/// 列表有变化时返回 `true`，调用方据此把配置写回盘。
///
/// 本函数跑在**首帧同步路径**（审计 18·18）：UNC（`\\server\share`）在网络不可达时
/// 每次 `canonicalize` 可阻塞数秒，几十条叠加就是长时间白屏——UNC 条目跳过
/// `canonicalize`，只按字符串去重；本地路径照常规范化。
pub fn normalize_config_paths(config: &mut Config) -> bool {
    let mut changed = false;

    // 工作区：可达的规范化写法 + 按解析键去重；暂不可达 / UNC 的原样保留 + 按字符串去重。
    let mut resolved = HashSet::new();
    let mut unresolved = HashSet::new();
    let normalized: Vec<String> = config
        .workspaces
        .iter()
        .filter_map(|entry| {
            // UNC 在首帧同步路径不做系统调用（见函数注释）。
            if entry.starts_with(r"\\") {
                return unresolved.insert(entry.clone()).then(|| entry.clone());
            }
            let path = absolute(&native(Path::new(entry)));
            match std::fs::canonicalize(&path) {
                Ok(key) => resolved.insert(key).then(|| path.display().to_string()),
                Err(_) => unresolved.insert(entry.clone()).then(|| entry.clone()),
            }
        })
        .collect();
    if normalized != config.workspaces {
        config.workspaces = normalized;
        changed = true;
    }

    // `recent` 同理（列表最新在前，保留先出现的那条）；可达条目按解析键去重——
    // `F:\a.md` 与 `f:\a.md` 在 Windows 上是同一文件，不该在列表里并存两条。
    let mut resolved = HashSet::new();
    let mut unresolved = HashSet::new();
    let normalized_recent: Vec<RecentDocument> = config
        .recent
        .iter()
        .filter_map(|item| {
            if item.path.starts_with(r"\\") {
                return unresolved.insert(item.path.clone()).then(|| item.clone());
            }
            let path = absolute(&native(Path::new(&item.path)));
            match std::fs::canonicalize(&path) {
                Ok(key) => resolved.insert(key).then(|| RecentDocument {
                    path: path.display().to_string(),
                    opened_at: item.opened_at,
                }),
                Err(_) => unresolved
                    .insert(item.path.clone())
                    .then(|| RecentDocument {
                        path: item.path.clone(),
                        opened_at: item.opened_at,
                    }),
            }
        })
        .collect();
    if normalized_recent != config.recent {
        config.recent = normalized_recent;
        changed = true;
    }
    changed
}

/// 扫描 `root` 的直接子项（目录递归展开）；`root` 不可读时返回空列表。
/// 条目总数到 [`SCAN_MAX_ENTRIES`] 即停止（`truncated = true`）。
pub fn scan(root: &Path) -> ScanOutcome {
    let mut budget = SCAN_MAX_ENTRIES;
    let mut truncated = false;
    let entries = read_dir(root, &mut budget, &mut truncated);
    ScanOutcome { entries, truncated }
}

fn read_dir(dir: &Path, budget: &mut usize, truncated: &mut bool) -> Vec<Entry> {
    let Ok(reader) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in reader.flatten() {
        let path = item.path();
        let Some(name) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        // symlink_metadata：不跟随链接，环与工作区外的分支都进不来。
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if name.starts_with('.') || IGNORED_DIRS.contains(&name.as_str()) {
                continue;
            }
            if *budget == 0 {
                *truncated = true;
                break;
            }
            // 目录本身占一条预算，再递归它的子项。
            *budget -= 1;
            // 空目录也保留：新建文件夹要立刻可见（Q-052）。
            let children = read_dir(&path, budget, truncated);
            entries.push(Entry::directory(path, name, children));
        } else if file_type.is_file() && is_markdown(&path) {
            if *budget == 0 {
                *truncated = true;
                break;
            }
            *budget -= 1;
            entries.push(Entry::file(path, name));
        } else {
            continue;
        }
    }
    sort(&mut entries);
    entries
}

pub(crate) fn is_markdown(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| markdown_stem(name).len() < name.len())
}

/// 去掉 `.md` / `.markdown` 扩展名（不区分 ASCII 大小写）；其他名字原样返回。
pub(crate) fn markdown_stem(name: &str) -> &str {
    for suffix in [".markdown", ".md"] {
        if name.len() > suffix.len()
            && name.is_char_boundary(name.len() - suffix.len())
            && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
        {
            return &name[..name.len() - suffix.len()];
        }
    }
    name
}

/// 目录在前、文件在后；同组按名称不区分大小写，再按原名保证确定。
fn sort(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        let directory = |kind: Kind| matches!(kind, Kind::Directory);
        directory(b.kind)
            .cmp(&directory(a.kind))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
}

/// 路径所属的工作区根：最长前缀匹配（嵌套工作区时取最深的那个）。
pub fn workspace_root_for(path: &Path, workspaces: &[PathBuf]) -> Option<PathBuf> {
    // 两侧都规范化:配置里可能是相对路径("."),调用方的路径可能已是绝对路径。
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    workspaces
        .iter()
        .map(|root| root.canonicalize().unwrap_or_else(|_| root.clone()))
        .filter(|root| path.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
}

/// 工作区根的显示名(侧栏树根行与宫格面包屑第一级共用,发现 20b 合一两处拷贝):
/// 取最后一段;无文件名(如盘符根 `C:\`)时退回完整路径。
pub(crate) fn root_label(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aimio-scan-{}-{name}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn markdown_names_handle_case_and_long_extension() {
        assert_eq!(markdown_stem("Notes.MD"), "Notes");
        assert_eq!(markdown_stem("guide.markdown"), "guide");
        assert!(is_markdown(Path::new("dir/guide.MARKDOWN")));
        assert!(is_markdown(Path::new("a.md")));
        assert!(!is_markdown(Path::new("a.txt")));
        assert!(!is_markdown(Path::new("md")));
    }

    #[test]
    fn budget_stops_the_scan_and_reports_truncation() {
        let dir = scratch("budget");
        for index in 0..5 {
            std::fs::write(dir.join(format!("note{index}.md")), "# hi").expect("seed");
        }
        let mut budget = 3;
        let mut truncated = false;
        let entries = read_dir(&dir, &mut budget, &mut truncated);
        assert_eq!(entries.len(), 3, "budget must cap the collected entries");
        assert_eq!(budget, 0);
        assert!(truncated, "a skipped entry must set the truncated flag");

        // 正常目录在完整上限下不触发截断。
        let outcome = scan(&dir);
        assert_eq!(outcome.entries.len(), 5);
        assert!(!outcome.truncated);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn non_markdown_files_do_not_consume_the_budget() {
        let dir = scratch("mixed");
        for index in 0..3 {
            std::fs::write(dir.join(format!("note{index}.md")), "# hi").expect("seed md");
            std::fs::write(dir.join(format!("asset{index}.png")), "").expect("seed png");
        }
        let mut budget = 3;
        let mut truncated = false;
        let entries = read_dir(&dir, &mut budget, &mut truncated);
        assert_eq!(
            entries.len(),
            3,
            "only .md entries count against the budget"
        );
        assert_eq!(budget, 0);
        assert!(!truncated, "exactly filling the budget is not truncation");
        std::fs::remove_dir_all(&dir).ok();
    }
}
