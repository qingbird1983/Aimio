# 会话交接接口

- 更新：2026-12-23 · 会话主题：**Q-195 目录栏内容与交互精修（已实施，待所有者实机验收）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-195 已实施（待所有者实机验收）**：方案 [docs/design/plans/q-195-outline-panel-polish.md]，
  改动集中在 `crates/aimio-app/src/workspace/outline.rs`（+ `scroll_motion.rs` / `app.rs` /
  `app_init.rs` / `workspace/document.rs` / `tests/layout.rs`）。
  - 头部开目录/收起/左右切换三按钮 → `toolbar_button` 32 档（图标外框 18）；头部高 40 不变。
  - 内容列左右 18 留白、条目行内 8；删标题层级缩进，全部左对齐（文字左缘距面板 26）。
  - 条目默认 `muted_foreground`、仅当前项 `foreground`（保留 `secondary` 选中底）；hover 不改字色。
  - 跟随去 `scroll_into_view`：`OutlineFollow` 200ms easeOutCubic（`ui.elapsed()` 帧时钟驱动），
    当前项完全可见不滚、用户滚动打断让位、`reduce_motion`/无动效档直接落位；切文档/关面板清状态。
  - 字号/行高由 `outline_metrics(&app.typography())` 推导：`13×z`、`28×z×(行距/1.625)`；悬浮高度同口径。
  - 悬浮面板阴影改应用层圆角自绘（`popover_shadow_layer`，`pointer_events_none`），去掉元素
    `shadow_lg()`；根因 cpui 元素 shadow 的 `Covered` 在圆角行按整块角方块跳过，底部两角留方形残影。
  - 测试：单测 `outline::tests::metrics_*` + `scroll_motion::tests::follow_reaches_target*`；Harness
    `outline_items_are_left_aligned_with_side_padding`、`long_outline_follows_the_active_item_smoothly`，
    既有 outline 测试全绿；shot 截图 `tmp/shots/outline-q195-float-soft.png` + 底部角放大自查通过。
  - 文档已同步：visual-baseline §4、icon-system、pages.md 状态行、roadmap（进行中 + 决策日志）、
    CHANGELOG、本文件。
- **安装版**：Q-195 尚未验收，未重建安装包；当前 `dist\aimio-md-0.1.0-setup.exe` 仍是 Q-194 后的版本。
- 既有修复链（已验收）：Q-194 宫格即时布局（`df82da8`）→ `650a92e` → `d272cfc` → `2743344`。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`（全绿）、`bash scripts/check-size`、`bash scripts/check-secrets` 全通过。
  注：本机 `bash` 是 WSL 占位，须用 `C:\Program Files\Git\bin\bash.exe` 跑脚本。
- 离屏 shot 自查（预览页 1300×820 悬浮面板）通过；实机验收待所有者完成。

## 下一步

- 等所有者实机验收 Q-195（7 项：按钮图标、左右留白、取消缩进、文字降淡、跟随平滑、字号行距联动、
  悬浮底部圆角阴影）；验收反馈按实机调整。
- 验收通过后：roadmap Q-195 移入已完成表、CONTEXT 更新、`cargo build --release -p aimio --locked` +
  `ISCC.exe installer\aimio-md.iss` 重建安装版（0.1.0 不升）并提交。

## 风险 / 待留意

- 自绘柔影是 2 层紧贴圆角微影(grow 3/1、下移 2、权重 0.25/0.40);已按 2026-12-23 实机反馈收紧,
  若仍嫌可见可再减外层或调权重。
- 目录跟随用固定 200ms；正文快速连续跨节时每节会重启动画段（当前显示位置为起点，无跳变）。
- 阴影层 canvas 用 `pointer_events_none`（不挡正文指针）；若后续改面板结构勿丢该属性。
- incoming 处理必须在 `App::update`（最小化不跑 ui 帧）；自定义 `App::update` 保留
  「无窗口 → `app.quit()`」语义；管道 `FOCUS_MESSAGE` 前导控制字符协议勿改。
