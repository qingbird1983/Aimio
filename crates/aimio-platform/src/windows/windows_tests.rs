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

#[test]
fn a_stalled_client_only_occupies_one_connection_cycle() {
    // 审计 43·12：连上后不写不关的僵死客户端只占用一个连接周期——
    // 读超时断开后监听恢复，后续消息照常送达（阻塞式实现会永久瘫痪）。
    let pipe = format!(
        r"\\.\pipe\Aimio-test-{}-stall-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let (tx, rx) = mpsc::channel();
    let listener_pipe = pipe.clone();
    std::thread::spawn(move || {
        listen_loop_with_timeouts(&listener_pipe, 1_000, 300, |message| {
            let _ = tx.send(message);
        });
    });
    std::thread::sleep(Duration::from_millis(120));
    // 僵死客户端 A：连上唯一实例，不写不关，句柄保持存活。
    let name = wide(&pipe);
    let mut stalled = std::ptr::null_mut();
    for _ in 0..SEND_ATTEMPTS {
        stalled = unsafe {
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
        if !stalled.is_null() && stalled as isize != INVALID_HANDLE_VALUE {
            break;
        }
        std::thread::sleep(SEND_RETRY);
    }
    assert!(
        !stalled.is_null() && stalled as isize != INVALID_HANDLE_VALUE,
        "stalled client occupies the pipe"
    );
    // 超过读超时：服务端断开 A 并重建管道；此后 B 正常送达。
    std::thread::sleep(Duration::from_millis(700));
    assert!(
        send_message(&pipe, r"C:\tmp\after-stall.md"),
        "listener must recover after a stalled client"
    );
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).unwrap(),
        r"C:\tmp\after-stall.md",
        "later path arrives after stall recovery"
    );
    // SAFETY: 关闭僵死客户端自己的句柄。
    unsafe {
        CloseHandle(stalled);
    }
}
