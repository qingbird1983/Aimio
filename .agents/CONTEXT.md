# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**最小化后双击打开另一份 .md 窗口不弹出修复** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Phase-18 已完成并所有者验收通过（2026-12-23）**：安装包 `dist/aimio-md-0.1.0-setup.exe`（0.1.0 未升）；
  详见 CHANGELOG 与 `docs/design/specs/phase-18/report.md`。
- 上一轮（`a6fcf3b`/`5c9c164`）：主页→设置→返回内容下移一跳已修复并验收，安装版已重建。
- 本地提交 `e4a2e45`：迁移期门面 crate 退役删除（`aimio-markdown::{parse,document}` 唯一入口）。
- **本轮修复：应用已开文档、最小化后双击另一份 .md，窗口不自动弹出**。
  - 根因：Windows 上窗口最小化时 cpui 不再执行 `App::ui`（`View::frame` 直接返回，`cpui` 文档 `is_window_minimized` 亦注明）；外部打开路径原在 `boot::apply_startup`（ui 帧内）经 `poll_incoming` 收取，waker 唤醒后只跑 `App::update`，路径滞留管道队列、窗口无动作。
  - 修复：`single_instance::poll_incoming` 改挂 `App::update`（最小化时仍随 waker 运行），签名改用 `AppControl` 注册 waker；收到路径并交给工作区/文档后调 `control.focus_window(cpui::Window::MAIN)`（恢复最小化 + 置前）；`apply_startup` 移除该调用。
  - 回归守卫：`tests/phase15_structure_guard.rs` 新增 `external_open_requests_are_polled_in_update_not_ui`（update 收、ui/启动路径不收、single_instance 调 focus_window）。
  - 实机自动验证（真 exe，临时改独立互斥/管道名与隔离 APPDATA，以免干扰正在运行的安装版）：最小化后第二实例打开 b.md → 窗口恢复（iconic=False）、成为前台（GetForegroundWindow=hwnd）、标题切到 b.md。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- `cargo test --workspace --locked` 全通过；`check-size`、`check-secrets` 通过。
- 本轮改动已在本地提交（未推送）；待所有者实机验收，验收后再重建安装版（未升版本号）。

## 下一步

- 所有者在安装版/新构建上验收本修复；验收后按惯例重建 `dist\aimio-md-0.1.0-setup.exe`。
- 后续按 roadmap §3 backlog 排期；Phase-19 顺延（需所有者明确安排）。

## 风险 / 待留意

- incoming 处理必须在 `App::update`，不可挪回 `App::ui` 或启动恢复——最小化窗口不会跑 ui 帧。
- 工作区另有未提交的 `.agents/skills/cpui-docs/` 与 `AGENTS.md`/`.agents/skills/README.md` 改动（非本轮产生，未动）。
- 根 `aimio-md/` 目录名与已删除的 `crates/aimio-md` 不同，勿混淆。
