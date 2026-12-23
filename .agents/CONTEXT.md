# 会话交接接口

- 更新：2026-12-23 · 会话主题：**宫格即时布局（移除布局平滑过渡，Q-194）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-194 进行中（待所有者实机验收）**：宫格拉宽拉窄窗口/侧栏「慢半拍、一跳一跳」。
  - 根因：`gallery/layout.rs` 的 W3 布局过渡——卡宽用 `Spring(k=1200,c=60)` 逐帧追目标
    （拖动时目标连续变，必然滞后），跨列断点还叠加槽位滑入/滑出、文件夹↔文档交叉淡化与
    24px 滞后带；侧栏拖动每帧改 `body`，画面对不上指针。
  - 方案（参照 quiet-md `folder_page::page_grid`）：改为即时布局——每帧由可用宽直接算
    列数/卡宽/行高当帧绝对定位重排；保留可见行窗口化与槽位 `(row,col)` 声明顺序稳定；
    去掉滞后带。卡片悬停/按压弹簧（`card/mod.rs`、`gallery/motion.rs`）与页面转场不动。
  - 删除：`crates/aimio-app/src/ui/motion/layout.rs`（`LayoutSpec`/`hysteresis_cols`/`Slide`）、
    `gallery/layout.rs` 槽位过渡状态、`gallery/card/mod.rs::card_ghost`、`gallery/mod.rs` 淡化/滑入
    渲染分支。`ui/motion/layout.rs` 的删除已从 `ui/motion/mod.rs` 去掉模块声明。
  - 测试：`gallery::layout` 单测 5 例（即时切列/内容替换、缩窄立即回列、同列排序瞬切、
    可见行窗口化与 `(row,col)` 顺序、切目录重置）；`tests/layout.rs` 新增
    `gallery_layout_follows_resize_and_sidebar_drag_within_one_frame`（resize 与侧栏拖宽一帧到位），
    原 `gallery_resize_across_columns_reflows_and_returns` 保留。
  - 文档：`architecture/03-motion-library.md`、`architecture/02-app-modules.md`、
    `docs/design/ui/pages.md`、`crates/aimio-app/AGENTS.md`、`examples/motion_lab.rs` 头注释、
    roadmap（Q-194 进行中、移除 backlog 条目、决策日志）、CHANGELOG Fixed 均已同步。
- 既有修复链（已验收）：`650a92e` → `d272cfc` → `2743344`（关窗退出/最小化恢复/双击图标唤出
  已有窗口）；最新安装版 `dist\aimio-md-0.1.0-setup.exe`（7,312,123 B）为上一轮产物，本轮未重建。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`（复跑 exit 0，90 个 ok 结果段）、`check-size`、`check-secrets`
  全通过。注意：首轮全量测试 `aimio-update::proxy::tests::probes_mock_socks5_and_http_proxy_ports`
  偶发失败、单跑通过（backlog 已登记并行偶发类问题，与本轮改动无关）。
- 未做：安装版构建（待所有者实机验收后按惯例重建）；未实机目测（动能以测试锁几何，手感待验收）。

## 下一步

- 等所有者实机验收 Q-194：拖窗口拉宽/拉窄、拖侧栏宽窄，确认宫格当帧跟随、无滞后/跳动；
  通过后把 roadmap 的 Q-194 移入「已完成/已验收」并重建安装版。

## 风险 / 待留意

- 宫格列数现在无滞后带：停在列数阈值附近来回微调时列数会即时切换（与 quiet-md 同口径）；
  若所有者嫌临界抖动再加回不带动画的滞后带。
- 缩略图宽度随卡宽每帧变，`LayoutCache` 宽度变化会清块缓存重排；若实机拖动掉帧，
  下一步再看缩略图渲染节流/缩放策略（本轮未动缩略链路）。
- `motion_lab.rs` 仍保留完整旧过渡原型，仅作历史留档，不接入生产。
- incoming 处理必须在 `App::update`（最小化不跑 ui 帧）；自定义 `App::update` 保留
  「无窗口 → `app.quit()`」语义；管道 `FOCUS_MESSAGE` 前导控制字符协议勿改。
