# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**双击桌面图标唤出已有窗口（不再弹已在运行提示）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- Phase-18、Phase-8 已验收；「设置改为独立窗口」已从 backlog 移除（`f7405b6`）。
- 修复链（均已所有者验收通过）：`650a92e`（最小化后双击文档恢复窗口）→ `d272cfc`（关窗后退出，不残留占锁后台进程）→
  `2743344`（双击桌面图标唤出已有窗口，不再弹「已在运行」提示框）。最新安装版：`dist\aimio-md-0.1.0-setup.exe`
  （7,312,123 B，2026-12-23 16:17，0.1.0 未升）。
- **本轮修复：已打开文档时双击桌面图标，只弹「Aimio-MD 已在运行」提示框，不唤出已有窗口**。
  - 方案：无参数第二实例经命名管道发专用聚焦请求（`aimio_platform::send_focus_to_running`；
    控制字符开头标记，与文件路径区分）；已有实例在 `App::update` 的 `poll_incoming` 取到
    `Incoming { paths, focus }`，有路径或 focus 时调 `focus_window(Window::MAIN)` 恢复并置前
    （最小化也恢复），第二实例静默 `Ok(())` 退出；仅管道不可达才回退 `notify_running` 提示框。
  - 平台 `take_incoming` 返回 `Incoming { paths, focus }`；平台单测 `a_focus_message_is_distinguished_from_file_paths`；
    结构守卫断言 boot 走 `send_focus_to_running()`。
  - 实机自动验证（临时独立互斥/管道名 + 隔离 APPDATA，debug exe）：正常/最小化后无参数重启动均静默退出
    且主窗口置前（最小化恢复）；最小化后双击 b.md 仍打开并恢复；关窗正常退出。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked` 全通过；`check-size`、`check-secrets` 通过。
- 本轮改动均已本地提交（未推送）；最新安装版 `dist\aimio-md-0.1.0-setup.exe`（7,312,123 B，16:17）已重建，所有者验收通过。

## 下一步

- 后续按 roadmap §3 backlog 排期；Phase-19 顺延（需所有者明确安排）。

## 风险 / 待留意

- incoming 处理必须在 `App::update`，不可挪回 `App::ui` 或启动恢复——最小化窗口不会跑 ui 帧。
- 自定义 `cpui::App::update` 必须保留默认语义（无窗口 → `app.quit()`），否则关窗后进程残留占单实例锁。
- 管道协议含 `FOCUS_MESSAGE` 标记；Windows 路径不可能以该控制字符开头。
- 根 `aimio-md/` 目录名与已删除的 `crates/aimio-md` 不同，勿混淆。
