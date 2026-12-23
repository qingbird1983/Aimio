# 会话交接接口

- 更新：2026-12-23 · 会话主题：**Q-195 目录栏内容与交互精修（所有者实机验收通过，安装版已重建）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-195 已验收**（提交链：`7c6b1d5` 实施 → `7d2e2c0` 阴影收紧）：
  - 目录面板头部开目录/收起/左右切换三按钮 → `toolbar_button` 32 档（图标外框 18）；
    内容列左右 18 留白、取消标题层级缩进统一左对齐；默认 `muted_foreground`、仅当前项
    `foreground`（保留选中底）；
  - 跟随去 `scroll_into_view`，改 `OutlineFollow` 200ms easeOutCubic（`ui.elapsed()` 帧时钟，
    当前项已可见不滚、用户滚动让位、`reduce_motion` 直落）；字号/行高按正文偏好推导
    `13×z` / `28×z×(行距/1.625)`；
  - 悬浮面板阴影按实机反馈收紧为应用层 2 层紧贴圆角微影（grow 3/1、下移 2、权重 0.25/0.40），
    消除 cpui 元素 shadow 的底部方角残影且不扩散分层；`pointer_events_none` 不挡正文指针；
  - 测试：`outline::tests::metrics_*`、`scroll_motion::tests::follow_reaches_target*`、Harness
    `outline_items_are_left_aligned_with_side_padding` / `long_outline_follows_the_active_item_smoothly`，
    全仓测试全绿；shot 自查 `tmp/shots/outline-q195-float-soft.png`。
  - 文档已同步：方案 [docs/design/plans/q-195-outline-panel-polish.md]、visual-baseline §4、
    icon-system、pages.md、roadmap（已完成表 + 决策日志）、CHANGELOG、本文件。
- **安装版**：已重建 `dist\aimio-md-0.1.0-setup.exe`（7,304,298 B，2026-12-23 18:07；0.1.0 未升）。
- 既有修复链（已验收）：Q-194 宫格即时布局（`df82da8`）→ `650a92e` → `d272cfc` → `2743344`。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`、Git Bash 版 `scripts/check-size` / `scripts/check-secrets` 全通过。
  注：本机 `bash` 是 WSL 占位，须用 `C:\Program Files\Git\bin\bash.exe` 跑脚本。
- `cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss` 成功；实机验收由所有者完成。

## 下一步

- 后续按 roadmap §3 backlog 排期；无进行中任务。安装包为最新验收版。

## 风险 / 待留意

- 目录悬浮阴影为 2 层紧贴圆角微影，若后续觉得可见度不合适只调 `outline.rs` 的 grow/权重。
- 目录跟随固定 200ms；正文快速连续跨节时每节重启动画段（以当前显示位置为起点，无跳变）。
- 阴影层 canvas 用 `pointer_events_none`；若后续改面板结构勿丢该属性。
- incoming 处理必须在 `App::update`（最小化不跑 ui 帧）；自定义 `App::update` 保留
  「无窗口 → `app.quit()`」语义；管道 `FOCUS_MESSAGE` 前导控制字符协议勿改。
