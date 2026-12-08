//! 启动安装器完成静默升级（Q-062，ADR-0012）。
//!
//! Inno Setup 编译出的 setup.exe 自带 `requireAdministrator` manifest，
//! 直接 CreateProcess 即触发 UAC；应用随后自行退出，安装器覆盖升级后
//! 按 `/RESTARTAPPLICATIONS` 重启 Aimio。

use std::path::Path;

use crate::UpdateError;

/// 静默升级参数：无界面、不弹安装器消息框、完成后重启应用、不额外提示重启。
const SILENT_ARGS: [&str; 4] = [
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/RESTARTAPPLICATIONS",
    "/NORESTART",
];

/// 启动静默升级安装器；进程 detached，不等待安装完成（调用方随后退出应用）。
#[cfg(windows)]
pub fn run_installer(setup_path: &Path) -> Result<(), UpdateError> {
    use std::os::windows::process::CommandExt;

    if !setup_path.is_file() {
        return Err(UpdateError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("installer not found: {}", setup_path.display()),
        )));
    }
    // CREATE_NO_WINDOW：不闪控制台；CREATE_NEW_PROCESS_GROUP / DETACHED 不必要——
    // spawn 返回的 Child 被 drop 不会终止子进程，应用退出后安装器继续运行。
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new(setup_path)
        .args(SILENT_ARGS)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(UpdateError::Io)?;
    Ok(())
}

/// 非 Windows 平台暂无安装包通道（Backlog：macOS/Linux 打包）。
#[cfg(not(windows))]
pub fn run_installer(_setup_path: &Path) -> Result<(), UpdateError> {
    Err(UpdateError::UnsupportedPlatform)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn missing_installer_is_reported() {
        let missing = PathBuf::from("Z:/aimio/definitely-not-here-setup.exe");
        assert!(matches!(run_installer(&missing), Err(UpdateError::Io(_))));
    }
}
