//! 工作区扫描：把一个文件夹变成侧栏树要的数据（纯逻辑，不碰 UI）。
//!
//! 规则：
//! - 只收已开放内容格式（`ContentFormat::of_path`：`.md`/文本/代码配置/图片，扩展名不区分大小写）；
//! - 目录一律列出（含暂无 Markdown 的空目录）——「新建文件夹」必须立刻在树 / 宫格出现，
//!   否则动作看起来无效（Q-052 反馈）；用户接着往里新建文档即可；
//! - 跳过点开头的目录（`.git` / `.idea` 等）与 `node_modules` / `target`；
//! - **不跟随符号链接**：避免目录环与指向工作区外的分支；
//! - 排序：目录在前、文件在后，同组按名称不区分大小写。
//!
//! 读取失败（权限、路径消失）一律跳过该条目，不 panic——工作区少一个目录不该让窗口起不来。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 不进入的目录：构建产物与依赖目录，对文档阅读没有意义且体量巨大。
const IGNORED_DIRS: &[&str] = &["node_modules", "target"];

/// 单个工作区的扫描条目上限（文件 + 目录合计，Q-083）：误把整盘当工作区时
/// 停止递归，而不是把几十万条目全部驻内存。超过即置 `truncated`，树上提示。
pub const SCAN_MAX_ENTRIES: usize = 50_000;
/// 扫描递归深度上限（审计 23·4）：极深目录树可在 2MiB 后台线程栈溢出直接杀进程；
/// 超过即不再下探并置 `truncated`。
pub const SCAN_MAX_DEPTH: usize = 64;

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
    /// 修改时间（Unix 秒）；metadata 失败为 None。
    pub modified: Option<u64>,
    /// 创建时间（Unix 秒）；平台不提供时回退 modified。
    pub created: Option<u64>,
    /// 懒加载占位：目录条目尚未读取自身子项（按需加载前保留可见；加载后为 false）。
    pub unloaded: bool,
}

impl Entry {
    fn directory(
        path: PathBuf,
        name: String,
        children: Vec<Entry>,
        modified: Option<u64>,
        created: Option<u64>,
    ) -> Self {
        Self {
            path,
            name,
            kind: Kind::Directory,
            children,
            modified,
            created,
            unloaded: false,
        }
    }

    fn file(path: PathBuf, name: String, modified: Option<u64>, created: Option<u64>) -> Self {
        Self {
            path,
            name,
            kind: Kind::File,
            children: Vec::new(),
            modified,
            created,
            unloaded: false,
        }
    }
}

/// SystemTime → Unix 秒；早于 epoch 或缺失为 None。
fn unix_secs(time: Option<SystemTime>) -> Option<u64> {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

/// 扫描 `root` 的直接子项（目录递归展开）；`root` 不可读时返回空列表。
/// 条目总数到 [`SCAN_MAX_ENTRIES`] 即停止（`truncated = true`）。
pub fn scan(root: &Path) -> ScanOutcome {
    let mut budget = SCAN_MAX_ENTRIES;
    let mut truncated = false;
    let entries = read_dir(root, 0, &mut budget, &mut truncated);
    ScanOutcome { entries, truncated }
}

/// 扫描 `root` 并平铺收集其内全部可打开文件路径（WikiLink 文件表 / 文档解析用）。
pub fn collect_files(root: &Path) -> Vec<PathBuf> {
    let outcome = scan(root);
    let mut out = Vec::new();
    collect_file_paths(&outcome.entries, &mut out);
    out
}

/// 从已扫描的工作区树收集 `root` 内文件；树未缓存该根时返回 `None`。
pub fn scanned_files(scanned: &[(PathBuf, ScanOutcome)], root: &Path) -> Option<Vec<PathBuf>> {
    let (_, outcome) = scanned
        .iter()
        .find(|(entry, _)| entry == root || crate::path::same_path(entry, root))?;
    let mut out = Vec::new();
    collect_file_paths(&outcome.entries, &mut out);
    Some(out)
}

fn collect_file_paths(entries: &[Entry], out: &mut Vec<PathBuf>) {
    for entry in entries {
        match entry.kind {
            Kind::Directory => collect_file_paths(&entry.children, out),
            Kind::File => out.push(entry.path.clone()),
        }
    }
}

fn read_dir(dir: &Path, depth: usize, budget: &mut usize, truncated: &mut bool) -> Vec<Entry> {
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
        let modified = unix_secs(metadata.modified().ok());
        let created = unix_secs(metadata.created().ok()).or(modified);
        if file_type.is_dir() {
            if name.starts_with('.') || IGNORED_DIRS.contains(&name.as_str()) {
                continue;
            }
            if depth >= SCAN_MAX_DEPTH {
                *truncated = true;
                continue;
            }
            if *budget == 0 {
                *truncated = true;
                break;
            }
            // 目录本身占一条预算，再递归它的子项。
            *budget -= 1;
            // 空目录也保留：新建文件夹要立刻可见（Q-052）。
            let children = read_dir(&path, depth + 1, budget, truncated);
            entries.push(Entry::directory(path, name, children, modified, created));
        } else if file_type.is_file() && is_open_format(&path) {
            if *budget == 0 {
                *truncated = true;
                break;
            }
            *budget -= 1;
            entries.push(Entry::file(path, name, modified, created));
        } else {
            continue;
        }
    }
    sort_entries(&mut entries);
    entries
}

/// 路径是否为已开放内容格式（Phase-28：单一真源在 `aimio_config::ContentFormat`）。
pub fn is_open_format(path: &Path) -> bool {
    aimio_config::ContentFormat::of_path(path).is_some()
}

pub fn is_markdown(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| markdown_stem(name).len() < name.len())
}

/// 去掉 `.md` / `.markdown` 扩展名（不区分 ASCII 大小写）；其他名字原样返回。
pub fn markdown_stem(name: &str) -> &str {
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
pub(crate) fn sort_entries(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        let directory = |kind: Kind| matches!(kind, Kind::Directory);
        directory(b.kind)
            .cmp(&directory(a.kind))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
}

/// 工作区根的显示名(侧栏树根行与宫格面包屑第一级共用,发现 20b 合一两处拷贝):
/// 取最后一段;无文件名(如盘符根 `C:\`)时退回完整路径。
pub fn root_label(root: &Path) -> String {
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
        let entries = read_dir(&dir, 0, &mut budget, &mut truncated);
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
    fn non_open_format_files_do_not_consume_the_budget() {
        let dir = scratch("mixed");
        for index in 0..3 {
            std::fs::write(dir.join(format!("note{index}.md")), "# hi").expect("seed md");
            std::fs::write(dir.join(format!("asset{index}.bin")), "").expect("seed bin");
        }
        let mut budget = 3;
        let mut truncated = false;
        let entries = read_dir(&dir, 0, &mut budget, &mut truncated);
        assert_eq!(
            entries.len(),
            3,
            "only open-format entries count against the budget"
        );
        assert_eq!(budget, 0);
        assert!(!truncated, "exactly filling the budget is not truncation");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn open_formats_are_collected_and_unsupported_files_skipped() {
        let dir = scratch("formats");
        for name in [
            "a.md",
            "notes.txt",
            "main.rs",
            "cover.png",
            "clip.mp3",
            "image.bmp",
        ] {
            std::fs::write(dir.join(name), "x").expect("seed");
        }
        let outcome = scan(&dir);
        let names: Vec<&str> = outcome
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, ["a.md", "cover.png", "main.rs", "notes.txt"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn deep_directory_tree_stops_at_depth_limit() {
        let dir = scratch("deep");
        let mut deep = dir.clone();
        for _ in 0..(SCAN_MAX_DEPTH + 10) {
            deep.push("d");
            std::fs::create_dir(&deep).expect("nested dir");
        }
        let outcome = scan(&dir);
        assert!(
            outcome.truncated,
            "depth cutoff must mark the scan truncated"
        );
        let mut node = &outcome.entries[..];
        let mut depth = 0;
        while let Some(child) = node.iter().find(|entry| entry.kind == Kind::Directory) {
            depth += 1;
            node = &child.children;
        }
        assert_eq!(depth, SCAN_MAX_DEPTH, "scan recursion must stop at the cap");
        std::fs::remove_dir_all(&dir).ok();
    }
}
