//! 单实例保护：Windows 命名互斥（进程退出自动释放，崩溃不会留下假锁）；
//! 第二个实例把文件关联/命令行路径经命名管道转交给已运行实例。

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::sync::{
        Mutex,
        mpsc::{self, Receiver},
    };
    use std::time::Duration;

    use cpui::Waker;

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
        fn CreateNamedPipeW(
            name: *const u16,
            open_mode: u32,
            pipe_mode: u32,
            max_instances: u32,
            out_buffer_size: u32,
            in_buffer_size: u32,
            default_timeout: u32,
            attributes: *mut c_void,
        ) -> Handle;
        fn ConnectNamedPipe(handle: Handle, overlapped: *mut c_void) -> i32;
        fn DisconnectNamedPipe(handle: Handle) -> i32;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            attributes: *mut c_void,
            creation: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
        fn ReadFile(
            handle: Handle,
            buffer: *mut c_void,
            to_read: u32,
            read: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn WriteFile(
            handle: Handle,
            buffer: *const c_void,
            to_write: u32,
            written: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
    }

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const MB_OK: u32 = 0;
    const MB_ICONINFORMATION: u32 = 0x40;
    const MB_ICONWARNING: u32 = 0x30;

    const PIPE_ACCESS_INBOUND: u32 = 0x1;
    const PIPE_TYPE_BYTE: u32 = 0;
    const PIPE_READMODE_BYTE: u32 = 0;
    const PIPE_WAIT: u32 = 0;
    const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x8;
    const FILE_GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
    const INVALID_HANDLE_VALUE: isize = -1;
    const PIPE_BUFFER: usize = 4096;
    const MAX_MESSAGE: usize = 128 * 1024;
    const SEND_ATTEMPTS: u32 = 20;
    const SEND_RETRY: Duration = Duration::from_millis(25);
    const IPC_PIPE: &str = r"\\.\pipe\Aimio-MD-single-instance";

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

    static INCOMING: Mutex<Option<Receiver<PathBuf>>> = Mutex::new(None);
    static INCOMING_WAKE: Mutex<Option<Waker>> = Mutex::new(None);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// 主实例启动时的接收管线：监听命名管道，后台线程收到路径后唤醒 UI。
    pub(crate) fn start_incoming() {
        let Ok(mut slot) = INCOMING.lock() else {
            return;
        };
        if slot.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        *slot = Some(rx);
        std::thread::spawn(move || {
            listen_loop(IPC_PIPE, |message| {
                let _ = tx.send(PathBuf::from(message));
                if let Ok(slot) = INCOMING_WAKE.lock()
                    && let Some(waker) = slot.as_ref()
                {
                    waker.wake();
                }
            });
        });
    }

    /// 第二个实例：把路径交给主实例；主实例尚未建好管道时短暂重试。
    pub(crate) fn send_to_running(message: &str) -> bool {
        send_message(IPC_PIPE, message)
    }

    fn send_message(pipe: &str, message: &str) -> bool {
        let bytes = message.as_bytes();
        if bytes.len() > MAX_MESSAGE {
            return false;
        }
        let name = wide(pipe);
        for attempt in 0..SEND_ATTEMPTS {
            // SAFETY: 名字以 NUL 结尾；句柄只在有效时写入并立即关闭。
            let handle = unsafe {
                CreateFileW(
                    name.as_ptr(),
                    FILE_GENERIC_WRITE,
                    0,
                    std::ptr::null_mut(),
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    std::ptr::null_mut(),
                )
            };
            if !handle.is_null() && handle as isize != INVALID_HANDLE_VALUE {
                let mut written = 0u32;
                // SAFETY: buffer 在调用期间有效，句柄为可写管道。
                let ok = unsafe {
                    WriteFile(
                        handle,
                        bytes.as_ptr().cast(),
                        bytes.len() as u32,
                        &mut written,
                        std::ptr::null_mut(),
                    )
                };
                // SAFETY: 立即关闭本地打开的句柄，通知服务端读取结束。
                unsafe {
                    CloseHandle(handle);
                }
                if ok != 0 && written as usize == bytes.len() {
                    return true;
                }
            }
            if attempt + 1 < SEND_ATTEMPTS {
                std::thread::sleep(SEND_RETRY);
            }
        }
        false
    }

    fn listen_loop(pipe: &str, mut on_message: impl FnMut(String)) {
        let name = wide(pipe);
        loop {
            // SAFETY: 名字以 NUL 结尾；单实例字节模式入站管道，拒绝远程客户端。
            let handle = unsafe {
                CreateNamedPipeW(
                    name.as_ptr(),
                    PIPE_ACCESS_INBOUND,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    PIPE_BUFFER as u32,
                    PIPE_BUFFER as u32,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if handle.is_null() || handle as isize == INVALID_HANDLE_VALUE {
                return;
            }
            // SAFETY: 无重叠 I/O，阻塞到客户端连接；客户端抢先连接时返回失败但仍可读。
            unsafe {
                ConnectNamedPipe(handle, std::ptr::null_mut());
            }
            let mut data = Vec::new();
            let mut buffer = [0u8; PIPE_BUFFER];
            loop {
                let mut read = 0u32;
                // SAFETY: buffer 可写且长度与实际容量一致。
                let ok = unsafe {
                    ReadFile(
                        handle,
                        buffer.as_mut_ptr().cast(),
                        buffer.len() as u32,
                        &mut read,
                        std::ptr::null_mut(),
                    )
                };
                if ok == 0 || read == 0 {
                    break;
                }
                data.extend_from_slice(&buffer[..read as usize]);
                if data.len() >= MAX_MESSAGE {
                    break;
                }
            }
            // SAFETY: 断开并关闭本次连接，随后重建实例等待下一条路径。
            unsafe {
                DisconnectNamedPipe(handle);
                CloseHandle(handle);
            }
            // 空连接/空消息只是坏客户端（如第二实例连上后崩在写之前）：继续监听，
            // 不能退出线程，否则本次会话剩余的文件转交全部失效（审计 20·6）。
            match String::from_utf8(data) {
                Ok(message) if message.is_empty() => {}
                Ok(message) => on_message(message),
                Err(_) => {}
            }
        }
    }

    /// 每帧收割转交来的路径：外部文件按外部语义打开，文件夹加入资料库。
    pub(crate) fn poll_incoming(app: &mut crate::app::App, ui: &mut cpui::Ui<'_>) {
        let paths: Vec<PathBuf> = {
            let Ok(mut slot) = INCOMING.lock() else {
                return;
            };
            let Some(rx) = slot.as_mut() else {
                return;
            };
            if let Ok(mut wake) = INCOMING_WAKE.lock()
                && wake.is_none()
            {
                *wake = Some(ui.waker());
            }
            let mut paths = Vec::new();
            while let Ok(path) = rx.try_recv() {
                paths.push(path);
            }
            paths
        };
        for path in paths {
            let path = crate::workspace::absolute(&crate::workspace::native(&path));
            if path.is_dir() {
                crate::workspace::sidebar::add_workspace(app, path);
            } else if path.is_file() {
                app.open_external_file(path);
            }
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

        #[test]
        fn a_path_sent_over_the_pipe_reaches_the_listener_and_survives_empty_connections() {
            let pipe = format!(r"\\.\pipe\Aimio-MD-test-{}-ipc", std::process::id());
            let (tx, rx) = mpsc::channel();
            // 监听线程常驻（管道循环），测试进程退出时随之结束；进程内唯一管道名。
            let listener_pipe = pipe.clone();
            std::thread::spawn(move || {
                listen_loop(&listener_pipe, |message| {
                    let _ = tx.send(message);
                });
            });
            let path = r"C:\tmp\笔记.md";
            assert!(send_message(&pipe, path), "listener must be reachable");
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(2)).unwrap(),
                path,
                "transferred path arrives intact"
            );

            // 一个连上管道却不写数据就关闭的坏客户端：监听线程必须继续工作。
            let name = wide(&pipe);
            let mut raw = std::ptr::null_mut();
            for _ in 0..SEND_ATTEMPTS {
                raw = unsafe {
                    CreateFileW(
                        name.as_ptr(),
                        FILE_GENERIC_WRITE,
                        0,
                        std::ptr::null_mut(),
                        OPEN_EXISTING,
                        FILE_ATTRIBUTE_NORMAL,
                        std::ptr::null_mut(),
                    )
                };
                if !raw.is_null() && raw as isize != INVALID_HANDLE_VALUE {
                    break;
                }
                std::thread::sleep(SEND_RETRY);
            }
            assert!(
                !raw.is_null() && raw as isize != INVALID_HANDLE_VALUE,
                "raw probe connection"
            );
            unsafe {
                CloseHandle(raw);
            }

            let second = r"C:\tmp\after-empty.md";
            assert!(
                send_message(&pipe, second),
                "listener must stay alive after an empty connection"
            );
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(2)).unwrap(),
                second,
                "a later path still arrives"
            );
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

    pub(crate) fn start_incoming() {}

    pub(crate) fn send_to_running(_message: &str) -> bool {
        false
    }

    pub(crate) fn poll_incoming(_app: &mut crate::app::App, _ui: &mut cpui::Ui<'_>) {}
}

pub(crate) use platform::{
    Launch, acquire, message_box, notify_running, poll_incoming, send_to_running, start_incoming,
};
