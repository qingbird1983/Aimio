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

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use aimio_config::{Config, RecentDocument};

/// 不进入的目录：构建产物与依赖目录，对文档阅读没有意义且体量巨大。
const IGNORED_DIRS: &[&str] = &["node_modules", "target"];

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
        return path.to_path_buf();
    }
    let Ok(resolved) = std::fs::canonicalize(path) else {
        return path.to_path_buf();
    };
    // Windows 的 `canonicalize` 会加 `\\?\` 扩展前缀，去掉它保持路径可读。
    let text = resolved.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

/// 把配置里的路径全部规范化成绝对路径：工作区与最近文档各来一遍。
///
/// 相对路径的语义依赖启动目录，同一个目录会以不同写法在侧栏出现两次；
/// 规范化既统一写法也去重（同一目录的不同写法解析到同一个键）。
/// 解析**失败**的条目原样保留、按原字符串去重——网络盘离线、移动硬盘未挂载只是
/// 暂时的，静默删掉会让用户下次启动找不到工作区，还得重新添加一遍。
/// 列表有变化时返回 `true`，调用方据此把配置写回盘。
pub fn normalize_config_paths(config: &mut Config) -> bool {
    let mut changed = false;

    // 工作区：可达的规范化写法 + 按解析键去重；暂不可达的原样保留 + 按字符串去重。
    let mut resolved = HashSet::new();
    let mut unresolved = HashSet::new();
    let normalized: Vec<String> = config
        .workspaces
        .iter()
        .filter_map(|entry| {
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
pub fn scan(root: &Path) -> Vec<Entry> {
    read_dir(root)
}

fn read_dir(dir: &Path) -> Vec<Entry> {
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
            // 空目录也保留：新建文件夹要立刻可见（Q-052）。
            let children = read_dir(&path);
            entries.push(Entry::directory(path, name, children));
        } else if file_type.is_file() && is_markdown(&path) {
            entries.push(Entry::file(path, name));
        }
    }
    sort(&mut entries);
    entries
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        })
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
    workspaces
        .iter()
        .filter(|root| path.starts_with(root.as_path()))
        .max_by_key(|root| root.as_os_str().len())
        .cloned()
}

/// 侧栏树里当前可见的行数（行高固定，动画目标高度可以精确算出来）。
///
/// 收起过渡中的目录（`collapsing`）的子行**仍计入**：父容器的高度目标此刻还没变小，
/// 子行要留在树里把高度过渡播完——只按 `expanded` 数会把它们瞬间裁掉，
/// 收起动效就只剩「工作区根」这一层还成立。
pub(crate) fn visible_rows(
    entries: &[Entry],
    expanded: &HashSet<PathBuf>,
    collapsing: &HashSet<PathBuf>,
) -> usize {
    entries
        .iter()
        .map(|entry| match entry.kind {
            Kind::Directory
                if expanded.contains(&entry.path) || collapsing.contains(&entry.path) =>
            {
                1 + visible_rows(&entry.children, expanded, collapsing)
            }
            _ => 1,
        })
        .sum()
}

#[cfg(test)]
mod row_visibility_tests {
    use super::*;

    fn file(path: &str) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: path.to_owned(),
            kind: Kind::File,
            children: Vec::new(),
        }
    }

    fn dir(path: &str, children: Vec<Entry>) -> Entry {
        Entry {
            path: PathBuf::from(path),
            name: path.to_owned(),
            kind: Kind::Directory,
            children,
        }
    }

    #[test]
    fn counts_only_expanded_subtrees() {
        let tree = [dir(
            "ws",
            vec![dir("docs", vec![file("docs/a.md")]), file("b.md")],
        )];
        let expanded: HashSet<PathBuf> = HashSet::new();

        assert_eq!(visible_rows(&tree, &expanded, &HashSet::new()), 1);
    }

    #[test]
    fn expanded_directory_counts_its_subtree() {
        let tree = [dir(
            "ws",
            vec![dir("docs", vec![file("docs/a.md")]), file("b.md")],
        )];
        let mut expanded = HashSet::new();
        expanded.insert(PathBuf::from("ws"));

        // ws 展开：ws + docs + b.md = 3（docs 还没展开，它的子行不算）。
        assert_eq!(visible_rows(&tree, &expanded, &HashSet::new()), 3);
    }

    #[test]
    fn collapsing_directory_keeps_its_rows_until_the_transition_ends() {
        let tree = [dir(
            "ws",
            vec![dir("docs", vec![file("docs/a.md")]), file("b.md")],
        )];
        let mut expanded = HashSet::new();
        expanded.insert(PathBuf::from("ws"));
        // 收起 docs：`expanded` 里已经移除，但 200ms 过渡期间子行仍要占高度——
        // 否则父容器高度目标立刻变小，过渡中的子行被瞬间裁掉（收起动效失效）。
        let mut collapsing = HashSet::new();
        collapsing.insert(PathBuf::from("docs"));

        assert_eq!(visible_rows(&tree, &expanded, &collapsing), 4);
    }

    #[test]
    fn collapsed_directory_after_transition_drops_its_rows() {
        let tree = [dir(
            "ws",
            vec![dir("docs", vec![file("docs/a.md")]), file("b.md")],
        )];
        let mut expanded = HashSet::new();
        expanded.insert(PathBuf::from("ws"));
        // 过渡结束：collapsing 清空，高度落到收起后的目标。
        assert_eq!(visible_rows(&tree, &expanded, &HashSet::new()), 3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// 自清理的临时目录：测试结束即删，不留残留。
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system time")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "aimio-workspace-{}-{name}-{nanos}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }

        fn file(&self, relative: &str) {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
            fs::write(path, "# heading").expect("write file");
        }

        fn dir(&self, relative: &str) {
            fs::create_dir_all(self.0.join(relative)).expect("create dir");
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    #[test]
    fn directories_come_before_files_sorted_case_insensitively() {
        let temp = TempDir::new("order");
        temp.file("beta.md");
        temp.file("Alpha.md");
        temp.file("docs/intro.md");

        let entries = scan(&temp.0);

        assert_eq!(names(&entries), ["docs", "Alpha.md", "beta.md"]);
        assert_eq!(entries[0].kind, Kind::Directory);
        assert_eq!(entries[1].kind, Kind::File);
    }

    #[test]
    fn only_markdown_files_are_kept() {
        let temp = TempDir::new("markdown-only");
        temp.file("a.md");
        temp.file("b.MARKDOWN");
        temp.file("c.txt");
        temp.file("d.rs");

        assert_eq!(names(&scan(&temp.0)), ["a.md", "b.MARKDOWN"]);
    }

    #[test]
    fn hidden_and_ignored_directories_are_skipped() {
        let temp = TempDir::new("ignored");
        temp.file("keep.md");
        temp.file(".git/config.md");
        temp.file("target/build.md");
        temp.file("node_modules/pkg/readme.md");

        assert_eq!(names(&scan(&temp.0)), ["keep.md"]);
    }

    #[test]
    fn empty_directories_stay_visible_for_new_folders() {
        let temp = TempDir::new("empty");
        temp.file("top.md");
        temp.dir("images");
        temp.dir("nested/deeper");
        temp.file("assets/logo.txt");

        // 空目录保留（Q-052）：「新建文件夹」必须立刻出现在树 / 宫格里；
        // 纯非 Markdown 的目录（assets/logo.txt）同样保留目录行。
        assert_eq!(
            names(&scan(&temp.0)),
            ["assets", "images", "nested", "top.md"]
        );
        assert_eq!(
            names(entries_children(&scan(&temp.0), "nested")),
            ["deeper"]
        );
    }

    fn entries_children<'a>(entries: &'a [Entry], name: &str) -> &'a [Entry] {
        entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.children.as_slice())
            .unwrap_or(&[])
    }

    #[test]
    fn nested_children_are_reachable() {
        let temp = TempDir::new("nested");
        temp.file("docs/guide/install.md");
        temp.file("docs/guide/usage.md");
        temp.file("docs/index.md");

        let entries = scan(&temp.0);

        assert_eq!(names(&entries), ["docs"]);
        let docs = &entries[0];
        assert_eq!(names(&docs.children), ["guide", "index.md"]);
        assert_eq!(
            names(&docs.children[0].children),
            ["install.md", "usage.md"]
        );
        assert_eq!(docs.children[0].children[0].kind, Kind::File);
    }

    #[test]
    fn symlinks_are_not_followed() {
        let temp = TempDir::new("symlink");
        temp.file("real/note.md");
        // Windows 上建符号链接需要额外权限；建不出来就不验证这一条。
        if std::os::windows::fs::symlink_dir(temp.0.join("real"), temp.0.join("link")).is_err() {
            return;
        }

        let entries = scan(&temp.0);

        assert_eq!(names(&entries), ["real"]);
    }

    #[test]
    fn unreadable_root_yields_no_entries() {
        let temp = TempDir::new("missing");
        let missing = temp.0.join("does-not-exist");

        assert!(scan(&missing).is_empty());
    }

    #[test]
    fn empty_root_yields_no_entries() {
        let temp = TempDir::new("empty-root");

        assert!(scan(&temp.0).is_empty());
    }

    #[test]
    fn native_uses_the_platform_separator() {
        let normalized = native(Path::new("a/b/c.md"));

        if cfg!(windows) {
            assert_eq!(normalized, PathBuf::from(r"a\b\c.md"));
        } else {
            assert_eq!(normalized, PathBuf::from("a/b/c.md"));
        }
    }

    #[test]
    fn absolute_keeps_absolute_paths_and_resolves_relative_ones() {
        let cwd = std::env::current_dir().expect("测试需要工作目录");
        let absolute_in_cwd = cwd.join("Cargo.toml");
        assert_eq!(absolute(&absolute_in_cwd), absolute_in_cwd);

        // 相对路径解析到当前工作目录下，且不带 Windows 的 `\\?\` 扩展前缀。
        let resolved = absolute(Path::new("Cargo.toml"));
        assert!(resolved.is_absolute(), "{resolved:?}");
        assert!(resolved.ends_with("Cargo.toml"), "{resolved:?}");
        assert!(
            !resolved.to_string_lossy().starts_with(r"\\?\"),
            "{resolved:?}"
        );
    }

    #[test]
    fn absolute_returns_missing_paths_unchanged() {
        let missing = Path::new("definitely-not-here-9f3a.md");
        assert_eq!(absolute(missing), missing.to_path_buf());
    }

    #[test]
    fn normalize_keeps_unreachable_workspaces_instead_of_dropping_them() {
        let temp = TempDir::new("normalize");
        temp.dir("real");
        let missing = "definitely-offline-9f3a";

        let mut config = Config {
            workspaces: vec![
                temp.0.join("real").display().to_string(),
                missing.to_owned(),
            ],
            ..Config::default()
        };

        normalize_config_paths(&mut config);
        // 可达的保留；不可达的（网络盘离线等）也保留——静默删掉会让用户重找目录。
        assert_eq!(config.workspaces.len(), 2, "{:?}", config.workspaces);
        assert!(
            config.workspaces.iter().any(|entry| entry.contains("real")),
            "{:?}",
            config.workspaces
        );
        assert!(config.workspaces.contains(&missing.to_owned()));

        // 第二遍：已收敛，不再有变化。
        assert!(!normalize_config_paths(&mut config));
    }

    #[test]
    fn normalize_deduplicates_workspaces_by_resolution() {
        let temp = TempDir::new("dedupe");
        temp.dir("real");
        let real = temp.0.join("real").display().to_string();

        let mut config = Config {
            workspaces: vec![real.clone(), real.clone()],
            ..Config::default()
        };
        normalize_config_paths(&mut config);
        assert_eq!(config.workspaces, vec![real]);
    }

    #[test]
    fn normalize_keeps_unreachable_recent_entries() {
        let missing = "definitely-offline-9f3a\\doc.md";

        let mut config = Config {
            recent: vec![RecentDocument {
                path: missing.to_owned(),
                opened_at: 1,
            }],
            ..Config::default()
        };

        normalize_config_paths(&mut config);
        assert_eq!(config.recent.len(), 1, "{:?}", config.recent);
        assert_eq!(config.recent[0].path, missing);
    }

    #[test]
    fn normalize_deduplicates_recent_by_resolution() {
        let temp = TempDir::new("recent-dedupe");
        temp.file("doc.md");
        let real = temp.0.join("doc.md");
        let upper = real.display().to_string().to_uppercase();
        let lower = real.display().to_string().to_lowercase();

        let mut config = Config {
            recent: vec![
                RecentDocument {
                    path: upper,
                    opened_at: 2,
                },
                RecentDocument {
                    path: lower,
                    opened_at: 1,
                },
            ],
            ..Config::default()
        };

        normalize_config_paths(&mut config);

        // Windows 路径大小写不敏感：两条指同一文件，保留最新的那条。
        // （其他平台上两条算不同文件，都保留。）
        let expected = if cfg!(windows) { 1 } else { 2 };
        assert_eq!(config.recent.len(), expected, "{:?}", config.recent);
    }
}
