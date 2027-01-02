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
        fn CreateEventW(
            attributes: *mut c_void,
            manual_reset: i32,
            initial_state: i32,
            name: *const u16,
        ) -> Handle;
        fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
        fn CancelIoEx(handle: Handle, overlapped: *mut c_void) -> i32;
        fn GetOverlappedResult(
            handle: Handle,
            overlapped: *mut c_void,
            transferred: *mut u32,
            wait: i32,
        ) -> i32;
        fn GetCurrentProcessId() -> u32;
        fn ProcessIdToSessionId(process_id: u32, session_id: *mut u32) -> i32;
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
    const ERROR_IO_PENDING: u32 = 997;
    const ERROR_PIPE_CONNECTED: u32 = 535;
    /// 客户端在 ConnectNamedPipe 调用前已连上并关闭（探测连接竞态）：不得等待事件。
    const ERROR_NO_DATA: u32 = 232;
    const PIPE_ACCESS_INBOUND: u32 = 0x1;
    const PIPE_TYPE_BYTE: u32 = 0;
    const PIPE_READMODE_BYTE: u32 = 0;
    const PIPE_WAIT: u32 = 0;
    const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x8;
    const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
    const FILE_GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
    const INVALID_HANDLE_VALUE: isize = -1;
    const WAIT_OBJECT_0: u32 = 0;
    const PIPE_BUFFER: usize = 4096;
    const MAX_MESSAGE: usize = 128 * 1024;
    const SEND_ATTEMPTS: u32 = 20;
    const SEND_RETRY: Duration = Duration::from_millis(25);
    /// 管道名兜底形态(取不到会话 id 时使用)。
    const IPC_PIPE: &str = r"\\.\pipe\Aimio-single-instance";
    /// 僵死客户端防线（审计 43·12）：连接等待与单次读各有上限，超时断开该
    /// 客户端继续监听。正常转发是「连上→立即写→关」，远低于此。
    const CONNECT_TIMEOUT_MS: u32 = 10_000;
    const READ_TIMEOUT_MS: u32 = 10_000;

    /// Win32 `OVERLAPPED`（只用事件句柄；其余字段按内存布局占位）。
    #[repr(C)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        event: Handle,
    }

    impl Overlapped {
        fn zeroed_with(event: Handle) -> Self {
            Self {
                internal: 0,
                internal_high: 0,
                offset: 0,
                offset_high: 0,
                event,
            }
        }
    }

    /// 本进程所在会话的限定管道名：与互斥体 `Local\`（会话级）口径对齐
    /// （审计 43·13）——全局命名空间下，快速用户切换 / RDP 的第二个会话首
    /// 实例会因第一个会话管道的默认 DACL 创建同名管道失败且静默退出。
    /// 取不到会话 id 时回退旧的全局名（同会话内双方算出同名，转发不受影响）。
    fn ipc_pipe() -> String {
        let process_id = unsafe { GetCurrentProcessId() };
        let mut session = 0u32;
        let ok = unsafe { ProcessIdToSessionId(process_id, &mut session) };
        if ok != 0 {
            format!("{IPC_PIPE}-s{session}")
        } else {
            IPC_PIPE.to_owned()
        }
    }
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
            listen_loop(&ipc_pipe(), |message| {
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
        send_message(&ipc_pipe(), message)
    }

    /// 无路径第二实例请求已有实例恢复并置前窗口。
    pub fn send_focus_to_running() -> bool {
        send_message(&ipc_pipe(), FOCUS_MESSAGE)
    }

    /// 把 GUI-bridge 动作 id 转发给第一个实例（单向；空串/控制字符拒绝）。
    pub fn send_bridge_to_running(action: &str) -> bool {
        if action.is_empty() || action.chars().any(char::is_control) {
            return false;
        }
        send_message(&ipc_pipe(), &format!("{BRIDGE_PREFIX}{action}"))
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

    /// 等待一次 overlapped I/O 完成：超时返回 `None`（先取消未完成 I/O），
    /// 完成返回传输字节数（含 0 = EOF）。
    fn wait_io(handle: Handle, overlapped: &mut Overlapped, timeout_ms: u32) -> Option<u32> {
        // SAFETY: overlapped.event 是有效事件句柄。
        let wait = unsafe { WaitForSingleObject(overlapped.event, timeout_ms) };
        if wait != WAIT_OBJECT_0 {
            // SAFETY: 取消本句柄上未完成的 I/O。
            unsafe { CancelIoEx(handle, (overlapped as *mut Overlapped).cast()) };
            return None;
        }
        let mut transferred = 0u32;
        // SAFETY: overlapped 对应本句柄上一次已完成的 I/O。
        let ok = unsafe {
            GetOverlappedResult(
                handle,
                (overlapped as *mut Overlapped).cast(),
                &mut transferred,
                0,
            )
        };
        (ok != 0).then_some(transferred)
    }

    fn listen_loop(pipe: &str, on_message: impl FnMut(String)) {
        listen_loop_with_timeouts(pipe, CONNECT_TIMEOUT_MS, READ_TIMEOUT_MS, on_message)
    }

    fn listen_loop_with_timeouts(
        pipe: &str,
        connect_timeout_ms: u32,
        read_timeout_ms: u32,
        mut on_message: impl FnMut(String),
    ) {
        let name = wide(pipe);
        loop {
            // SAFETY: 名称以 NUL 结尾；字节模式、单实例、拒绝远程客户端；
            // overlapped I/O 让连接与读取都带超时（审计 43·12）。
            let handle = unsafe {
                CreateNamedPipeW(
                    name.as_ptr(),
                    PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    PIPE_BUFFER as u32,
                    PIPE_BUFFER as u32,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if handle.is_null() || handle as isize == INVALID_HANDLE_VALUE {
                // 创建失败（同名管道被占 / 系统资源）：带诊断退出。静默失败曾让
                // 多会话场景「双击没反应」且不可诊断（审计 43·13）。
                eprintln!(
                    "aimio: single-instance pipe creation failed (os error {})",
                    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
                );
                return;
            }
            // SAFETY: 手动复位、初始无信号的匿名事件。
            let event = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
            if event.is_null() || event as isize == INVALID_HANDLE_VALUE {
                // SAFETY: 关闭刚创建的管道句柄。
                unsafe {
                    CloseHandle(handle);
                }
                return;
            }
            // 等客户端连接：抢先连接返回 ERROR_PIPE_CONNECTED；客户端已连上又立即关闭时
            // 返回 ERROR_NO_DATA（或其它非 pending 错误）——此时没有在途 I/O，绝不能等
            // 事件直到 connect_timeout，否则空探测连接会让监听线程停顿 10 秒（CI flaky 根因）。
            let mut overlapped = Overlapped::zeroed_with(event);
            let pending =
                unsafe { ConnectNamedPipe(handle, (&mut overlapped as *mut Overlapped).cast()) };
            let connected = if pending != 0 {
                Some(0)
            } else {
                match unsafe { GetLastError() } {
                    ERROR_PIPE_CONNECTED => Some(0),
                    ERROR_IO_PENDING => wait_io(handle, &mut overlapped, connect_timeout_ms),
                    _ => None,
                }
            };
            if connected.is_none() {
                // SAFETY: 放弃本客户端（超时/失败），断开并重开管道继续监听。
                unsafe {
                    DisconnectNamedPipe(handle);
                    CloseHandle(handle);
                    CloseHandle(event);
                }
                continue;
            }
            let mut data = Vec::new();
            let mut buffer = [0u8; PIPE_BUFFER];
            loop {
                let mut overlapped = Overlapped::zeroed_with(event);
                let mut read = 0u32;
                // SAFETY: buffer 与长度和实际读取一致；overlapped 覆盖本次读。
                let started = unsafe {
                    ReadFile(
                        handle,
                        buffer.as_mut_ptr().cast(),
                        buffer.len() as u32,
                        &mut read,
                        (&mut overlapped as *mut Overlapped).cast(),
                    )
                };
                let transferred = if started != 0 {
                    Some(read)
                } else if unsafe { GetLastError() } == ERROR_IO_PENDING {
                    wait_io(handle, &mut overlapped, read_timeout_ms)
                } else {
                    None
                };
                match transferred {
                    // EOF（客户端写完关闭）或超时/错误：结束本连接的消息收集。
                    None | Some(0) => break,
                    Some(n) => {
                        data.extend_from_slice(&buffer[..n as usize]);
                        if data.len() >= MAX_MESSAGE {
                            break;
                        }
                    }
                }
            }
            // SAFETY: 断开并关闭本连接与事件，然后重新等下一批路径。
            unsafe {
                DisconnectNamedPipe(handle);
                CloseHandle(handle);
                CloseHandle(event);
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
    #[path = "windows_tests.rs"]
    mod tests;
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
