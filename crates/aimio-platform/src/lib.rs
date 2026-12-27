//! 平台无头能力（零 UI；ADR-0016 P4）：单实例互斥、命名管道 IPC 与文件路径转发。
//!
//! 不依赖 `cpui`/`aimio-app`：唤醒 UI 线程经注入的唤醒端口（App 适配 `ui.waker()`）；
//! 系统消息框等界面提示由 App 适配。

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::sync::{
        Mutex,
        mpsc::{self, Receiver},
    };
    use std::time::Duration;

    type Handle = *mut c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(attributes: *mut c_void, initial_owner: i32, name: *const u16) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetLastError() -> u32;
        fn SetLastError(error: u32);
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
    const IPC_PIPE: &str = r"\\.\pipe\Aimio-single-instance";
    /// 无路径重新启动（双击桌面图标）：只请求已有实例把窗口恢复到前面。
    /// 控制字符开头，Windows 路径不可能以它开头。
    const FOCUS_MESSAGE: &str = "\u{1}focus";
    /// GUI-bridge 消息前缀（Q-206）：`\u{1}bridge:<action-id>`；与路径同样用控制字符隔开。
    const BRIDGE_PREFIX: &str = "\u{1}bridge:";

    /// 单实例互斥句柄：Drop 时关闭；获取失败时返回空句柄，应用照常运行（不拦用户）。
    pub struct Guard(Handle);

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

    pub enum Launch {
        First(Guard),
        AlreadyRunning,
    }

    pub fn acquire() -> Launch {
        acquire_named("Local\\Aimio-single-instance")
    }

    fn acquire_named(name: &str) -> Launch {
        let name: Vec<u16> = std::ffi::OsStr::new(name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: 名称非空、无初始所有者、以 NUL 结尾；失败返回空句柄。
        let handle = unsafe {
            SetLastError(0);
            CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr())
        };
        if handle.is_null() {
            return Launch::First(Guard(handle));
        }
        // SAFETY: 紧接 CreateMutexW 读取错误码，区分「新建」与「已存在」。
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: 这里不使用该句柄，先关闭再报告。
            unsafe {
                CloseHandle(handle);
            }
            return Launch::AlreadyRunning;
        }
        Launch::First(Guard(handle))
    }

    enum IncomingMessage {
        Path(PathBuf),
        Focus,
        Bridge(String),
    }

    /// 本实例启动以来收到的外部请求（非阻塞取出）。
    #[derive(Debug, Default)]
    pub struct Incoming {
        pub paths: Vec<PathBuf>,
        /// 第二个无路径实例启动（如双击桌面图标）请求把已有窗口恢复到前面。
        pub focus: bool,
        /// GUI-bridge 动作 id（`aimio.exe --bridge <id>` 转发；白名单由 App 校验）。
        pub bridge: Vec<String>,
    }

    static INCOMING: Mutex<Option<Receiver<IncomingMessage>>> = Mutex::new(None);
    static INCOMING_WAKE: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn classify(message: String) -> IncomingMessage {
        if message == FOCUS_MESSAGE {
            IncomingMessage::Focus
        } else if let Some(action) = message.strip_prefix(BRIDGE_PREFIX) {
            IncomingMessage::Bridge(action.to_owned())
        } else {
            IncomingMessage::Path(PathBuf::from(message))
        }
    }

    /// 本实例启动时的接收钩子：后台线程监听命名管道，收到的路径转给 UI 线程。
    pub fn start_incoming() {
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
                let _ = tx.send(classify(message));
                if let Ok(slot) = INCOMING_WAKE.lock()
                    && let Some(waker) = slot.as_ref()
                {
                    waker();
                }
            });
        });
    }

    /// 登记唤醒端口（仅首次生效；后续重复登记忽略）。
    pub fn set_waker(waker: Box<dyn Fn() + Send>) {
        if let Ok(mut slot) = INCOMING_WAKE.lock()
            && slot.is_none()
        {
            *slot = Some(waker);
        }
    }

    /// 是否已登记唤醒端口。
    pub fn waker_registered() -> bool {
        INCOMING_WAKE
            .lock()
            .map(|slot| slot.is_some())
            .unwrap_or(false)
    }

    /// 取走当前待处理的外部请求（非阻塞）。
    pub fn take_incoming() -> Incoming {
        let mut incoming = Incoming::default();
        let Ok(mut slot) = INCOMING.lock() else {
            return incoming;
        };
        let Some(rx) = slot.as_mut() else {
            return incoming;
        };
        while let Ok(message) = rx.try_recv() {
            match message {
                IncomingMessage::Path(path) => incoming.paths.push(path),
                IncomingMessage::Focus => incoming.focus = true,
                IncomingMessage::Bridge(action) if !action.is_empty() => {
                    incoming.bridge.push(action)
                }
                IncomingMessage::Bridge(_) => {}
            }
        }
        incoming
    }

    /// 第二实例把文件路径/文件夹路径发给第一个实例（管道尚未就绪时重试）。
    pub fn send_to_running(message: &str) -> bool {
        send_message(IPC_PIPE, message)
    }

    /// 无路径第二实例请求已有实例恢复并置前窗口。
    pub fn send_focus_to_running() -> bool {
        send_message(IPC_PIPE, FOCUS_MESSAGE)
    }

    /// 把 GUI-bridge 动作 id 转发给第一个实例（单向；空串/控制字符拒绝）。
    pub fn send_bridge_to_running(action: &str) -> bool {
        if action.is_empty() || action.chars().any(char::is_control) {
            return false;
        }
        send_message(IPC_PIPE, &format!("{BRIDGE_PREFIX}{action}"))
    }

    fn send_message(pipe: &str, message: &str) -> bool {
        let bytes = message.as_bytes();
        if bytes.len() > MAX_MESSAGE {
            return false;
        }
        let name = wide(pipe);
        for attempt in 0..SEND_ATTEMPTS {
            // SAFETY: 名称以 NUL 结尾；仅在有效时写入并立即关闭。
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
                // SAFETY: buffer 在调用期间有效，长度为写入管道。
                let ok = unsafe {
                    WriteFile(
                        handle,
                        bytes.as_ptr().cast(),
                        bytes.len() as u32,
                        &mut written,
                        std::ptr::null_mut(),
                    )
                };
                // SAFETY: 关闭本次打开的本句柄，通知对端读取完成。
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
            // SAFETY: 名称以 NUL 结尾；字节模式、单实例、拒绝远程客户端。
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
            // SAFETY: 阻塞式 I/O：等客户端连接；客户端提前断开时读失败也可继续。
            unsafe {
                ConnectNamedPipe(handle, std::ptr::null_mut());
            }
            let mut data = Vec::new();
            let mut buffer = [0u8; PIPE_BUFFER];
            loop {
                let mut read = 0u32;
                // SAFETY: buffer 与长度和实际读取一致。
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
            // SAFETY: 断开并关闭本连接，然后重新等下一批路径。
            unsafe {
                DisconnectNamedPipe(handle);
                CloseHandle(handle);
            }
            // 空连接/坏消息只是坏客户端；在第二实例退出并重新运行之前，监听线程不能退出，
            // 否则本次会话剩下的文件转发全部失效（审计 20·6）。
            match String::from_utf8(data) {
                Ok(message) if message.is_empty() => {}
                Ok(message) => on_message(message),
                Err(_) => {}
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_focus_message_is_distinguished_from_file_paths() {
            assert!(matches!(
                classify(FOCUS_MESSAGE.to_owned()),
                IncomingMessage::Focus
            ));
            assert!(matches!(
                classify(r"C:\tmp\笔记.md".to_owned()),
                IncomingMessage::Path(path) if path.as_path() == std::path::Path::new(r"C:\tmp\笔记.md")
            ));
            assert!(matches!(
                classify(format!("{BRIDGE_PREFIX}toggle-sidebar")),
                IncomingMessage::Bridge(action) if action == "toggle-sidebar"
            ));
            assert!(!send_bridge_to_running(""));
            assert!(!send_bridge_to_running("toggle-sidebar\n"));
        }

        #[test]
        fn a_second_acquire_reports_already_running() {
            let name = format!("Local\\Aimio-test-{}", std::process::id());
            let first = acquire_named(&name);
            assert!(matches!(&first, Launch::First(_)));
            assert!(matches!(acquire_named(&name), Launch::AlreadyRunning));
        }

        #[test]
        fn a_path_sent_over_the_pipe_reaches_the_listener_and_survives_empty_connections() {
            let pipe = format!(r"\\.\pipe\Aimio-test-{}-ipc", std::process::id());
            let (tx, rx) = mpsc::channel();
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

            // 一次连上管道却不写数据就关闭的坏客户端，监听线程必须继续服务。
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

            let bridge = format!("{BRIDGE_PREFIX}toggle-sidebar");
            assert!(send_message(&pipe, &bridge), "bridge message sends");
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(2)).unwrap(),
                bridge,
                "bridge message arrives intact"
            );
        }
    }
}

#[cfg(not(windows))]
mod windows {
    use std::path::PathBuf;

    #[derive(Debug, Default)]
    pub struct Incoming {
        pub paths: Vec<PathBuf>,
        pub focus: bool,
        pub bridge: Vec<String>,
    }

    pub struct Guard;

    pub enum Launch {
        First(Guard),
        AlreadyRunning,
    }

    pub fn acquire() -> Launch {
        Launch::First(Guard)
    }

    pub fn start_incoming() {}

    pub fn set_waker(_waker: Box<dyn Fn() + Send>) {}

    pub fn waker_registered() -> bool {
        true
    }

    pub fn take_incoming() -> Incoming {
        Incoming::default()
    }

    pub fn send_to_running(_message: &str) -> bool {
        false
    }

    pub fn send_focus_to_running() -> bool {
        false
    }

    pub fn send_bridge_to_running(_action: &str) -> bool {
        false
    }
}

pub use windows::{
    Guard, Incoming, Launch, acquire, send_bridge_to_running, send_focus_to_running,
    send_to_running, set_waker, start_incoming, take_incoming, waker_registered,
};
