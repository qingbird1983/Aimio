# 会话交接接口

- 更新：2026-12-26 · 会话主题：**分栏左右滚动跟随修复（已验收，安装版已重建 `dist\aimio-md-0.1.0-setup.exe` 8,346,176 B / 2026-12-26 18:49:49，0.1.0 未升）** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **分栏滚动跟随「滚不动/卡顿」已验收（2026-12-26）**：`crates/aimio-app/src/workspace/scroll_sync.rs` 两处根因——① 同步写入对侧后的落点被当成用户滚动反拖主动侧（右栏滚轮 37→69→48 反复回弹），加程序写入回声抑制（一 tick），回声不算用户滚动；② 右栏只设 `viewport.pending_anchor` 导致跟随隔帧步进，改为按块锚点算偏移后同一次布局 `ui.set_scroll_offset(&right, …)` 并同步 `viewport.offset/anchor`、清 `pending_anchor`。回归：`panes_tests.rs` 两条双向上下滚轮（右栏主导/编辑器主导，主动侧不回弹、跟随侧不反向、右栏逐帧跟随），`scroll_sync` 单测 +2，`tests/phase23_guard.rs` 锁定直接写入与回声字段。`cargo fmt --check` / `clippy --workspace --all-targets -- -D warnings` / 全量 workspace 测试 / `check-size`（既有 briefs+tmp 提醒）/ `check-secrets` 通过；实现提交 `e0904b9`；所有者实机验收通过后重建安装版 `cargo build --release -p aimio --locked`（3m42s）→ `ISCC.exe installer\aimio-md.iss`（4.66s）→ `dist\aimio-md-0.1.0-setup.exe` **8,346,176 B**（2026-12-26 18:49:49，0.1.0 未升）。
- **Phase-23 已验收封存（2026-12-26）**：所有者实机验收通过，安装版已重建 `dist\aimio-md-0.1.0-setup.exe` **8,342,286 B**（2026-12-26 14:58:14，0.1.0 未升）；全量测试 **1228 通过 0 失败 1 ignored**，fmt / clippy `-D warnings` / check-size（仅既有 briefs/tmp 提醒）/ check-secrets 通过；实现提交 `722bdf8`，文档验收记录随后一并提交。ADR-0023 + 设计稿 00 §7 + 方案；阶段 A~E 落地：
  - A 基座：`BlockCacheKey` 含 `BlockId`；空段/空 HTML/尾随空白/折行两态同几何；估算缓存按内容共享、占位按块 id；`Definition` 源码框统一为基座块（预览与编辑同显）。
  - B 单一活文档：预览/编辑共用 `RichEditor.doc` 与 `base_reading.cache`；前缀仅升级整篇一次；锁/解锁与后台派生解析不替换活文档/块 id；锁回保留内存编辑，磁盘只由保存写回。
  - C 统一视口：新增 `workspace/doc_viewport.rs`（`offset`/`anchor`/`pending_anchor`/`reset_top`）为预览/编辑/译文共用；删除旧 `preview_scroll*`/`translation_scroll`/编辑 `scroll_to`/`view_offset`/双锚点；切换/回焦只传锚点。
  - D 译文投影：`aimio-translate::project_translation` 在原 `RichDoc` 上做节点文本替换，保留结构与全部 `BlockId`，仅文本/高度变；译文片段经 `document::import_inline`/`import_table_cells` 解析并刷新 `origin_hash`；删除 `render_blocks*` 与逐行重排链路；对照在同块内追加译文/未译链接。
  - E 分栏同步：源码字节 ↔ 块锚点双向映射（`scroll_sync::byte_to_anchor`/`anchor_to_byte`），切入分栏按来源页位置初始化；删除百分比同步。
- **已验收封存链**：Q-194~198、Q-200~204、Phase-20 M1~M4、Phase-21、Q-211~217、Phase-22 一~二十轮（Q-217 安装版 `8,346,089 B` / 2026-12-26 08:03:20）。
- **Phase-22 后续**：Block 4+ 示例按案例驱动下次续做。

## 本轮完成了什么（分栏滚动跟随修复）

- `scroll_sync.rs`：`ScrollSyncAnchor` 增 `editor_echo/right_echo`，`sync_step` 忽略程序写入后一 tick 的回声并在回声落定后吸收实际值；`tick` 的暂停分支清回声；`ToRight` 直接换算 clamp 后偏移并写右栏滚动容器、同步 `viewport.offset/anchor`，不再设 `pending_anchor`。
- 测试：`panes_tests.rs` 抽出 `split_harness`/`wheel_split`/`assert_split_scroll`，新增 `split_wheel_on_right_keeps_scrolling_and_editor_follows`、`split_wheel_on_left_keeps_scrolling_and_right_follows`；`scroll_sync` 修正旧单测起点并新增两项回声抑制单测；`phase23_guard.rs` 断言无 `viewport.pending_anchor = Some` 且存在直接写入。
- 文档：Phase-23 设计稿 §7 阶段 E、CHANGELOG Fixed、本交接。

## 更早完成（Phase-23）

- 新文档：ADR-0023、`docs/design/plans/phase-23-page-boundary-and-preview-baseline.md`、`docs/design/specs/phase-23/00-unified-preview-baseline.md`（§7 落地），roadmap/AGENTS 红线/CHANGELOG 同步。
- 基座：`crates/aimio-markdown` 的 `cache.rs`/`cache_window.rs`/`cache_estimate.rs`/`layout.rs`/`blocks.rs`/`source_box.rs`/`wrap.rs`/`semantic/block.rs`/`query/mod.rs`；`import_inline`/`import_table_cells`；拆出 `EstimateKey` 占位复用与 `block_spacing` 守 600 行。
- 译文：新增 `crates/aimio-translate/src/projection.rs`（单测覆盖结构/id/表格/对照）；删除 `render_blocks*`；app `translate/mod.rs` 改为 `translation_projection` + `translation_revision`，`translate_base.rs` 只消费投影。
- app：`doc_viewport.rs`；`panes.rs`/`translate_base.rs`/`richtext/mod.rs`/`richtext/bridge.rs`/`editor/view/mod.rs`/`scroll_sync.rs`；`md_base/local.rs` 与编辑页共用缓存；`install_parsed_rich` 带 `live_prefix` 只允许前缀→整篇升级。
- 回归：`aimio-markdown/tests/preview_edit_geometry.rs`（含 Definition）；app `tests_regressions.rs` 新增预览=编辑同几何/锁回单活文档与磁盘边界；`translate_base.rs` 新增译文投影保结构；`crates/aimio-app/tests/phase23_guard.rs` 结构守卫。

## 下一步

1. 无遗留。既有 backlog 见 roadmap §3（Q-201 统一浮层宿主、Q-205 动作注册表与 CLI 主命令等）；Phase-22 Block 4+ 示例按案例驱动下次续做。

## 风险 / 待留意

- **Definition 行为变化（已验收）**：原「定义块阅读隐藏」为与编辑几何对齐改为预览/编辑同显（旧测试 `w4_content` 已按新口径更新）；所有者已实机验收。
- **编辑态源码卡展开**：公式/图表/HTML 源码卡展开仍属共享折叠交互并改变该块高度（与预览代码块展开同属用户交互态）；默认折叠下预览/编辑几何一致。
- **译文投影缓存**：`project_translation` 每次重建克隆整篇 `RichDoc` 并重新解析已译片段（`origin_hash` 刷新后进基座缓存）；流式 150ms 节拍在超长文档上可能较耗，若实机长文翻译卡顿可改为按命中块增量更新。
- **对照模式文本**：对照在原文与译文之间加硬换行，同块高度随文本变化；原精确标签查找测试已改为包含匹配。
- **布局缓存键不变量**：`origin_hash` 必须随内容刷新（投影/编辑均刷新），否则基座缓存命中旧几何；`BlockCacheKey` 必须含 `BlockId`。
- **分栏字节映射**：按顶层块源码范围比例换算（嵌套/编辑后 stale source 为近似），范围边界的极精确对齐（行级）仍有近似余量；切入分栏仍走 `pending_anchor`，运行中同步由 `tick` 同次布局直接写右栏滚动容器。
- **分栏回声抑制时序**：`scroll_sync` 依赖「同步写入本帧布局即生效、下一 tick 读到回声」，故右栏必须直接 `ui.set_scroll_offset`；`tests/phase23_guard.rs` 禁止回到 `viewport.pending_anchor = Some`（会隔帧步进），暂停同步（关闭开关/目录跳转动画）时清回声计数。
- 历史风险：`bg_pool` 挂起 SMB、`LocalFile` 白名单、`source_scan` 等见上一轮；并行 flake 三例、check-size briefs/tmp 提醒仍有效。
