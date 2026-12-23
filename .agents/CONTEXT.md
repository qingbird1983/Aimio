# 会话交接接口

- 更新：2026-12-23 · 会话主题：**宫格即时布局（Q-194，所有者实机验收通过并重建安装版）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-194 已验收**：宫格拉宽拉窄窗口/侧栏「慢半拍、一跳一跳」修复（提交 `df82da8`），
  所有者 2026-12-23 实机验收通过（反馈「比之前好太多了」）。
  - 根因：W3 布局过渡（卡宽 `Spring(1200,60)` 每帧追连续变化的目标必然滞后；跨列断点叠加
    槽位滑入/滑出、文件夹↔文档交叉淡化与 24px 滞后带）。
  - 方案：参照 quiet-md `folder_page::page_grid` 改即时布局——每帧由可用宽直接算列数/卡宽/
    行高，当帧绝对定位重排；保留可见行窗口化与槽位 `(row,col)` 声明顺序稳定；卡片悬停/按压
    弹簧与页面转场不动。删除 `ui/motion/layout.rs`（`LayoutSpec`/`hysteresis_cols`/`Slide`）、
    `gallery/layout.rs` 槽位过渡状态、`card_ghost` 与淡化/滑出渲染分支。
  - 测试：`gallery::layout` 单测 5 例 + `tests/layout.rs` 新增
    `gallery_layout_follows_resize_and_sidebar_drag_within_one_frame`（resize/侧栏拖宽一帧到位）。
  - 文档已同步：architecture 02/03、pages.md、`crates/aimio-app/AGENTS.md`、roadmap（Q-194 已验收、
    backlog 条目移除、决策日志）、CHANGELOG、CONTEXT。
- **安装版**：验收后已重建 `dist\aimio-md-0.1.0-setup.exe`（7,303,012 B，2026-12-23 17:05，0.1.0 未升）。
- 既有修复链（已验收）：`650a92e` → `d272cfc` → `2743344`（关窗退出/最小化恢复/双击图标唤出已有窗口）。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`（exit 0，90 个 ok 测试段）、`check-size`、`check-secrets` 全通过。
  首轮全量曾偶发 `aimio-update` 代理端口测试失败一次，单跑与复跑全量均通过（既有并行偶发项）。
- `cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss` 成功；
  实机验收由所有者完成。

## 下一步

- 后续按 roadmap §3 backlog 排期；无进行中任务。安装包为最新验收版。

## 风险 / 待留意

- 宫格列数现无滞后带（与 quiet-md 同口径）：临界点来回微拖时列数即时切换；若嫌抖动再加回不带动画的滞后带。
- 缩略图宽度随卡宽每帧变会触发 `LayoutCache` 按宽重排；若后续实机拖动掉帧，再看缩略渲染节流。
- `examples/motion_lab.rs` 保留为已撤销 W3 布局过渡的历史原型，不接入生产。
- incoming 处理必须在 `App::update`（最小化不跑 ui 帧）；自定义 `App::update` 保留
  「无窗口 → `app.quit()`」语义；管道 `FOCUS_MESSAGE` 前导控制字符协议勿改。
