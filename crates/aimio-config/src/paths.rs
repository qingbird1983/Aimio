//! 配置目录定位与 recent 去重键：两条平台分支的路径规则都在这一个模块。

use std::path::PathBuf;

use crate::atomic;

/// 配置目录名（Windows 用 `Aimio`，其余平台用小写 `aimio`）。
const APP_DIR: &str = "Aimio";

/// 配置文件名。
const FILE_NAME: &str = "config.json";

/// 配置目录解析核心（纯函数，便于单测两条分支的对照行为；不读环境变量）。
///
/// Windows：`<appdata>\Aimio`；其余平台：`<xdg>/aimio`（缺失或**空值**时退
/// `<home>/.config/aimio`）。两条分支对空值的行为一致：视同缺失，绝不产生相对路径。
pub(crate) fn config_dir_from(
    windows: bool,
    appdata: Option<std::ffi::OsString>,
    xdg_config_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if windows {
        appdata
            .filter(|value| !value.is_empty())
            .map(|base| PathBuf::from(base).join(APP_DIR))
    } else if let Some(base) = xdg_config_home.filter(|value| !value.is_empty()) {
        Some(PathBuf::from(base).join("aimio"))
    } else {
        home.map(|home| PathBuf::from(home).join(".config").join("aimio"))
    }
}

/// 配置目录：Windows 为 `%APPDATA%\Aimio`，其余平台为 `$XDG_CONFIG_HOME/aimio`
/// 或 `~/.config/aimio`。环境变量缺失或为**空值**时返回 `None`（调用方退回内置默认值），
/// 空值不产生相对路径（发现 18a）。
pub fn config_dir() -> Option<PathBuf> {
    config_dir_from(
        cfg!(windows),
        std::env::var_os("APPDATA"),
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

/// 默认配置文件路径。
pub fn default_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(FILE_NAME))
}

/// 确保配置目录存在，并顺带清掉崩溃残留的原子写临时文件（发现 20d）。
///
/// 只在应用启动路径调一次：目录已存在时也照扫（残留正来自上次会话），
/// 但不能挂进 [`crate::Config::save`]——每次写盘附带一次目录遍历得不偿失。
/// 配置目录不可用时返回 `None`；`create_dir_all` 失败时目录路径仍原样返回
/// （清扫失败一律忽略，后续写盘会再报真正的 IO 错误）。
pub fn ensure_config_dir() -> Option<PathBuf> {
    let dir = config_dir()?;
    if std::fs::create_dir_all(&dir).is_ok() {
        atomic::sweep_temp_files(&dir);
    }
    Some(dir)
}

/// 译文缓存目录（配置目录下的 `cache/`）；配置目录不可用时返回 `None`。
pub fn cache_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("cache"))
}

/// 应用持久数据目录（配置目录下的 `data/`）：放目录树快照等可重建但需跨启动保留的业务数据。
pub fn data_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("data"))
}

/// 工作区目录树快照目录（`data/workspaces/`，Phase-21）。
pub fn workspaces_data_dir() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("workspaces"))
}

/// recent 去重键（纯函数，便于单测两条平台分支）：Windows 路径大小写与斜杠写法
/// 不敏感，按「小写 + 正斜杠」归一；其余平台原样比较（发现 18c）。
pub(crate) fn recent_key(path: &str, windows: bool) -> String {
    if windows {
        path.to_lowercase().replace('\\', "/")
    } else {
        path.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_dir_branches_agree_on_empty_and_missing_env() {
        // 发现 18a：两条分支对「环境变量为空」的行为必须一致——视同缺失，绝不产生相对路径。
        // 盘符避开 C:：值只做拼接不触盘，非 C: 形态同样有效，且不命中
        // check-secrets 的个人路径模式（审计 43·15 扫描面覆盖 rs）。
        let appdata = std::ffi::OsString::from(r"Q:\Users\u\AppData\Roaming");
        let home = std::ffi::OsString::from(r"/home/u");

        // Windows 分支：缺失 / 空值 → None；有值 → 基址 + Aimio。
        assert_eq!(config_dir_from(true, None, None, None), None);
        assert_eq!(
            config_dir_from(true, Some(std::ffi::OsString::new()), None, None),
            None
        );
        assert_eq!(
            config_dir_from(true, Some(appdata.clone()), None, None),
            Some(PathBuf::from(&appdata).join(APP_DIR))
        );

        // XDG 分支：缺失 / 空值 → 退 HOME；HOME 也没有才 None（行为对照基准）。
        assert_eq!(
            config_dir_from(
                false,
                None,
                Some(std::ffi::OsString::new()),
                Some(home.clone())
            ),
            Some(PathBuf::from(&home).join(".config").join("aimio"))
        );
        assert_eq!(
            config_dir_from(false, None, None, Some(home)),
            Some(PathBuf::from("/home/u/.config/aimio"))
        );
        assert_eq!(config_dir_from(false, None, None, None), None);
    }
}
