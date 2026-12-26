//! 路径规范化、前缀比较与工作区根匹配（纯逻辑，不碰 UI）。

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use aimio_config::Config;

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
///
/// `\\?\UNC\server\share` 还原为 `\\server\share`（审计 35·15③）：只剥 `\\?\`
/// 会得到 `UNC\...`，与手写 UNC 不再相等，前缀匹配/去重全部失配。
pub fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned(),
    };
    PathBuf::from(text)
}

/// 路径写法折叠（纯文本、保留原大小写）：去 `\\?\`（UNC 还原）、Windows 下
/// `/`→`\`、折叠 `.`/`..` 组件并去尾分隔符（与 `aimio_translate::normalized_path_text`
/// 同口径，只是不折叠大小写——映射后的相对路径要保留真实写法）。
fn folded_path(path: &Path) -> PathBuf {
    let path = plain(&native(path));
    let relative = !path.is_absolute();
    let mut folded = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(folded.components().next_back(), Some(Component::Normal(_))) {
                    folded.pop();
                } else if relative {
                    folded.push("..");
                }
            }
            other => folded.push(other.as_os_str()),
        }
    }
    folded
}

#[cfg(windows)]
fn component_eq(a: Component<'_>, b: Component<'_>) -> bool {
    a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
}

#[cfg(not(windows))]
fn component_eq(a: Component<'_>, b: Component<'_>) -> bool {
    a.as_os_str() == b.as_os_str()
}

/// 路径前缀剥离：先统一分隔符/折叠 `.`/`..`/去尾分隔符（审计 36·8），Windows 上
/// 按分量做 Unicode 大小写不敏感比较（盘符/目录写法不同也必须命中改名、移动、删除后的
/// 状态迁移）；其他平台保持大小写敏感。
pub fn strip_path_prefix(path: &Path, prefix: &Path) -> Option<PathBuf> {
    let path = folded_path(path);
    let prefix = folded_path(prefix);
    let mut rest = path.components();
    for wanted in prefix.components() {
        let got = rest.next()?;
        if !component_eq(got, wanted) {
            return None;
        }
    }
    Some(rest.as_path().to_path_buf())
}

/// 同一路径判定（统一分隔符/`.`/`..`，Windows 忽略大小写写法差异；不做 IO）。
pub fn same_path(a: &Path, b: &Path) -> bool {
    a == b || strip_path_prefix(a, b).is_some_and(|rest| rest.as_os_str().is_empty())
}

/// 路径改名 / 移动后的映射:`from` 前缀换 `to`,不命中时返回 `None`。
///
/// `path == from` 时 relative 为空,`to.join("")` 会带出尾部分隔符
/// (`b.md\`)——组件相等但字符串不同,缓存按路径字符串哈希就会分叉,
/// 所以空 relative 直接返回 `to` 本身。Windows 大小写写法差异经
/// [`strip_path_prefix`] 按分量忽略。
pub fn map_path(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    strip_path_prefix(path, from).map(|relative| {
        if relative.as_os_str().is_empty() {
            to.to_path_buf()
        } else {
            to.join(relative)
        }
    })
}

/// 配置路径的纯字符串规范化（无文件系统调用）：统一原生分隔符、去 `\\?\`，
/// 相对路径按当前工作目录补绝对路径。
fn normalize_path_text(raw: &str) -> String {
    let path = native(Path::new(raw));
    let path = if path.is_absolute() {
        path
    } else if let Ok(cwd) = std::env::current_dir() {
        native(&cwd.join(path))
    } else {
        path
    };
    folded_path(&path).to_string_lossy().into_owned()
}

fn path_dedupe_key(path: &str) -> String {
    aimio_translate::normalized_path_text(Path::new(path))
}

/// 把配置里的路径全部规范化成绝对路径：工作区与最近文档各来一遍。
///
/// 相对路径的语义依赖启动目录，同一个目录会以不同写法在侧栏出现两次；
/// 规范化既统一写法也去重（同一目录的不同写法解析到同一个键）。
/// 解析**失败**的条目原样保留、按原字符串去重——网络盘离线、移动硬盘未挂载只是
/// 暂时的，静默删掉会让用户下次启动找不到工作区，还得重新添加一遍。
/// 列表有变化时返回 `true`，调用方据此把配置写回盘。
///
/// 本函数跑在**首帧同步路径**（审计 18·18 / 23·6）：不做 `canonicalize`，
/// 映射网络盘（`Z:\...`）、UNC（`\\server\share` / `//server/share`）与普通本地
/// 盘一样只做纯字符串规范化与大小写折叠去重，避免离线网络盘阻塞首帧。
/// 逐条规范化路径并去重（保留先出现条目）；调用方比较新旧列表决定是否写回。
fn dedupe_paths<T: Clone>(
    items: &[T],
    path_of: impl Fn(&T) -> String,
    set_path: impl Fn(&mut T, String),
) -> Vec<T> {
    let mut seen = HashSet::new();
    items
        .iter()
        .filter_map(|item| {
            let path = normalize_path_text(&path_of(item));
            if !seen.insert(path_dedupe_key(&path)) {
                return None;
            }
            let mut item = item.clone();
            set_path(&mut item, path);
            Some(item)
        })
        .collect()
}

pub fn normalize_config_paths(config: &mut Config) -> bool {
    let mut changed = false;
    let normalized = dedupe_paths(
        &config.workspaces,
        |entry| entry.clone(),
        |entry, path| *entry = path,
    );
    if normalized != config.workspaces {
        config.workspaces = normalized;
        changed = true;
    }

    // `recent` 同理（列表最新在前，保留先出现的那条）；可达条目按解析键去重——
    // `F:\a.md` 与 `f:\a.md` 在 Windows 上是同一文件，不该在列表里并存两条。
    let normalized = dedupe_paths(
        &config.recent,
        |item| item.path.clone(),
        |item, path| item.path = path,
    );
    if normalized != config.recent {
        config.recent = normalized;
        changed = true;
    }

    // `recent_workspaces` 同款规范化（Phase-17）：路径文本统一 + 按解析键去重，保留先出现条目。
    let normalized = dedupe_paths(
        &config.recent_workspaces,
        |item| item.path.clone(),
        |item, path| item.path = path,
    );
    if normalized != config.recent_workspaces {
        config.recent_workspaces = normalized;
        changed = true;
    }
    changed
}

/// 路径所属的工作区根：最长前缀匹配（嵌套工作区时取最深的那个）。
pub fn workspace_root_for(path: &Path, workspaces: &[PathBuf]) -> Option<PathBuf> {
    // 两侧都规范化:配置里可能是相对路径("."),调用方的路径可能已是绝对路径。
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    workspaces
        .iter()
        .map(|root| root.canonicalize().unwrap_or_else(|_| root.clone()))
        .filter(|root| strip_path_prefix(&path, root).is_some())
        .max_by_key(|root| root.as_os_str().len())
}

/// `path` 是否等于 `root` 或位于其目录子树内（按规范组件与目录边界判断，不做 IO）。
pub fn path_starts_with(path: &Path, root: &Path) -> bool {
    strip_path_prefix(path, root).is_some()
}

/// `path` 相对 `root` 的路径（按归一后的规范组件配对；不在 `root` 下返回 `None`）。
pub fn relative_under(path: &Path, root: &Path) -> Option<PathBuf> {
    strip_path_prefix(path, root)
}

/// 归一口径下最长前缀匹配所属工作区根（返回调用方传入的原根路径；不做 IO）。
///
/// 与 [`workspace_root_for`] 的区别：不做 `canonicalize`，供首帧/侧栏缓存等
/// 不能触发文件系统 IO 的路径使用。
pub fn workspace_root_for_normalized(path: &Path, workspaces: &[PathBuf]) -> Option<PathBuf> {
    workspaces
        .iter()
        .filter(|root| path_starts_with(path, root))
        .max_by_key(|root| aimio_translate::normalized_path_text(root).len())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_config::{RecentDocument, RecentWorkspace};

    #[cfg(windows)]
    #[test]
    fn plain_restores_unc_form_after_canonicalize_prefix() {
        // 审计 35·15③:canonicalize 把 UNC 写成 `\\?\UNC\server\share`,只剥 `\\?\`
        // 会得到 `UNC\...`,与手写 UNC 不再相等,前缀匹配/去重全部失配。
        assert_eq!(
            plain(Path::new(r"\\?\UNC\server\share\docs")),
            PathBuf::from(r"\\server\share\docs")
        );
        assert_eq!(plain(Path::new(r"\\?\C:\Docs")), PathBuf::from(r"C:\Docs"));
        assert_eq!(plain(Path::new(r"C:\Docs")), PathBuf::from(r"C:\Docs"));
    }

    #[cfg(windows)]
    #[test]
    fn normalization_folds_dot_segments_separators_and_respects_boundaries() {
        let root = Path::new(r"C:\Docs\Ws");
        let mixed = Path::new(r"c:/docs/ws/sub/../Doc/a.md");
        assert!(path_starts_with(mixed, root));
        assert!(same_path(mixed, Path::new(r"C:\Docs\Ws\Doc\a.md")));
        assert_eq!(
            relative_under(mixed, root),
            Some(PathBuf::from("Doc").join("a.md"))
        );
        assert!(
            !path_starts_with(Path::new(r"C:\Docs\Ws2\a.md"), root),
            "sibling prefix must not match"
        );
        assert_eq!(
            workspace_root_for_normalized(mixed, &[root.to_path_buf()]),
            Some(root.to_path_buf())
        );
        assert_eq!(relative_under(root, root), Some(PathBuf::new()));
        assert!(
            path_starts_with(Path::new(r"c:\docs\a.md"), Path::new(r"C:\")),
            "drive root prefix matches subpaths"
        );
        assert!(!path_starts_with(Path::new("."), Path::new("..")));
    }

    #[test]
    fn strip_and_same_path_fold_dotdot_relative_components() {
        assert_eq!(
            strip_path_prefix(Path::new("docs/sub/../a.md"), Path::new("docs/")),
            Some(PathBuf::from("a.md"))
        );
        assert!(same_path(
            Path::new("docs/sub/../a.md"),
            Path::new("docs/a.md")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn path_helpers_fold_separators_dots_and_case() {
        assert!(same_path(
            Path::new(r"E:\Docs\Sub\..\Note.MD"),
            Path::new("e:/docs/note.md")
        ));
        assert_eq!(
            strip_path_prefix(Path::new("E:/Docs/Sub/../note.md"), Path::new(r"e:\docs")),
            Some(PathBuf::from("note.md"))
        );
        assert_eq!(
            strip_path_prefix(Path::new(r"E:\Docs\A.md"), Path::new(r"e:\docs\")),
            Some(PathBuf::from("A.md"))
        );
        assert!(
            strip_path_prefix(Path::new(r"E:\Docs2\a.md"), Path::new(r"E:\Docs")).is_none(),
            "prefix match must respect component boundaries"
        );
        assert_eq!(
            map_path(
                Path::new(r"E:\Docs\A.md"),
                Path::new(r"e:\docs"),
                Path::new(r"F:\Moved")
            ),
            Some(PathBuf::from(r"F:\Moved\A.md"))
        );
        assert_eq!(
            workspace_root_for(
                Path::new("e:/docs/sub/../note.md"),
                &[PathBuf::from(r"E:\Docs2"), PathBuf::from(r"E:\Docs")]
            ),
            Some(PathBuf::from(r"E:\Docs"))
        );
        assert_eq!(
            workspace_root_for(
                Path::new(r"E:\Docs\Sub\note.md"),
                &[PathBuf::from(r"E:\Docs"), PathBuf::from(r"e:\docs\sub")]
            ),
            Some(PathBuf::from(r"e:\docs\sub")),
            "longest matching workspace root wins"
        );
    }

    #[cfg(windows)]
    #[test]
    fn normalize_config_paths_is_pure_and_folds_network_spellings() {
        let mut config = Config {
            workspaces: vec![
                r"\\server\share\docs".into(),
                r"//SERVER/share/docs".into(),
                r"Z:\Offline\docs".into(),
                r"z:\offline\DOCS".into(),
            ],
            recent: vec![
                RecentDocument {
                    path: r"\\server\share\a.md".into(),
                    opened_at: 2,
                },
                RecentDocument {
                    path: r"//server/share/A.md".into(),
                    opened_at: 1,
                },
            ],
            recent_workspaces: vec![
                RecentWorkspace {
                    path: r"//server/share/docs".into(),
                    opened_at: 3,
                },
                RecentWorkspace {
                    path: r"\\server\share\docs".into(),
                    opened_at: 1,
                },
            ],
            ..Config::default()
        };
        assert!(normalize_config_paths(&mut config));
        assert_eq!(
            config.workspaces,
            vec![r"\\server\share\docs", r"Z:\Offline\docs"]
        );
        assert_eq!(config.recent.len(), 1);
        assert_eq!(config.recent[0].opened_at, 2);
        assert_eq!(config.recent_workspaces.len(), 1);
        assert_eq!(config.recent_workspaces[0].opened_at, 3);
        assert!(
            !normalize_config_paths(&mut config),
            "normalization must be idempotent"
        );
    }
}
