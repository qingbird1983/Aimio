//! 单实例保护：Windows 命名互斥（进程退出自动释放，崩溃不会留下假锁）。

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    type Handle = *mut c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(attributes: *mut c_void, initial_owner: i32, name: *const u16) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetLastError() -> u32;
        fn SetLastError(error: u32);
        fn MessageBoxW(
            window: *mut c_void,
            text: *const u16,
            caption: *const u16,
            flags: u32,
        ) -> i32;
    }

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const MB_OK: u32 = 0;
    const MB_ICONINFORMATION: u32 = 0x40;
    const MB_ICONWARNING: u32 = 0x30;

    /// 互斥体句柄：Drop 时关闭；创建失败时允许应用继续运行，不把用户挡在门外。
    pub(crate) struct Guard(Handle);

    impl Drop for Guard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: 句柄由 CreateMutexW 返回，CloseHandle 只关闭一次。
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    pub(crate) enum Launch {
        First(Guard),
        AlreadyRunning,
    }

    pub(crate) fn acquire() -> Launch {
        acquire_named("Local\\Aimio-MD-single-instance")
    }

    fn acquire_named(name: &str) -> Launch {
        let name: Vec<u16> = std::ffi::OsStr::new(name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: 空属性、无初始持有者、名字以 NUL 结尾；失败返回空句柄。
        let handle = unsafe {
            SetLastError(0);
            CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr())
        };
        if handle.is_null() {
            return Launch::First(Guard(handle));
        }
        // SAFETY: 紧接 CreateMutexW 读取错误码，用于区分「新建」与「已存在」。
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: 这里不再使用该句柄，先关闭再报告。
            unsafe {
                CloseHandle(handle);
            }
            return Launch::AlreadyRunning;
        }
        Launch::First(Guard(handle))
    }

    pub(crate) fn notify_running() {
        message_box("Aimio-MD 已在运行，请使用已打开的窗口。", false);
    }

    /// 阻塞式系统消息框：窗口销毁后没有 UI 可提示的写盘失败用它兜底
    /// (关窗前译文缓存落盘失败，审计 18·备忘)。
    pub(crate) fn message_box(text: &str, warning: bool) {
        let text: Vec<u16> = std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let caption: Vec<u16> = std::ffi::OsStr::new("Aimio-MD")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: 两个字符串都以 NUL 结尾；阻塞到用户点确定。
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_OK
                    | if warning {
                        MB_ICONWARNING
                    } else {
                        MB_ICONINFORMATION
                    },
            );
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_second_acquire_reports_already_running() {
            let name = format!("Local\\Aimio-MD-test-{}", std::process::id());
            let first = acquire_named(&name);
            assert!(matches!(&first, Launch::First(_)));
            assert!(matches!(acquire_named(&name), Launch::AlreadyRunning));
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub(crate) struct Guard;

    pub(crate) enum Launch {
        First(Guard),
        AlreadyRunning,
    }

    pub(crate) fn acquire() -> Launch {
        Launch::First(Guard)
    }

    pub(crate) fn notify_running() {}

    pub(crate) fn message_box(_text: &str, _warning: bool) {}
}

pub(crate) use platform::{Launch, acquire, message_box, notify_running};
