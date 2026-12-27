# aimio-platform

平台无头能力（Phase-15 / ADR-0016 P4）：零 UI、零 cpui、零 `aimio-app`、零外部依赖。
内部平台分支私有，对外只经 `lib.rs` 重导出的公开入口调用。

## 入口

| 入口 | 职责 |
|---|---|
| `acquire()` / `Launch` / `Guard` | 单实例互斥（`CreateMutexW`，`ERROR_ALREADY_EXISTS` 判定第二实例）；`Guard` 退出时自动关闭句柄，获取失败时应用照常运行 |
| `send_to_running(message)` / `send_focus_to_running()` | 第二实例把文件/文件夹路径（或「已运行，恢复窗口」请求）写入命名管道（管道未就绪时重试；空连接/坏消息不终止监听线程） |
| `send_bridge_to_running(action)` | GUI-bridge 动作 id 转发（`\u{1}bridge:<id>` 前缀，空串/控制字符拒绝；Q-206 单向转发，白名单由 App 校验） |
| `start_incoming()` | 第一实例启动后台监听线程，收路径/聚焦/bridge 请求并经注入的唤醒端口通知 UI |
| `set_waker(waker)` / `waker_registered()` | 注入/查询唤醒回调（App 用 `AppControl::waker()` 适配；仅首次生效，避免本 crate 依赖 cpui） |
| `take_incoming()` | 非阻塞取走待处理请求（`Incoming { paths, focus, bridge }`） |

非 Windows 平台提供同签名桩（`acquire` 直接返回 `First`，转发为空操作）。

## 留在 `aimio-app` 的部分

`MessageBoxW` 系统提示（`single_instance::message_box`/`notify_running`）、把转发路径落到工作区/文档
（`poll_incoming` 中的 `workspace::absolute/native`、`sidebar::add_workspace`、`open_external_file`）与
进程入口编排（`boot.rs`）。

## 依赖

仅 `std` 与 Windows `kernel32` FFI；不依赖 `cpui`/`aimio-app`（`tests/dependency_guard.rs` 守卫）。

## 测试

```bash
cargo test -p aimio-platform
```

Windows 下含互斥判定与命名管道转发/坏客户端存活测试；`tests/dependency_guard.rs` 守卫零 UI 边界。

详见 `docs/design/specs/phase-15/00-backend-remaining.md`、`docs/design/plans/phase-15-backend-remaining.md`、ADR-0016、03 清单。
