# 工作上下文交接卡

- 更新：2026-12-30 · 会话主题：**Q-242 实现完成（双栏源码编辑 → 预览同步），待所有者实机验收** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- Q-241 已验收（2026-12-30），安装版 `dist\aimio-0.1.3-setup.exe`（0.1.3 未升）。
- **Q-242 实现完成（2026-12-30，待所有者验收）**：方案/实施记录 `docs/design/plans/q-242-split-source-preview-sync.md`；
  CHANGELOG / roadmap 已更新；本轮未重建安装版。

## 上一轮完成了什么（本轮实现）

- 修 `crates/aimio-app/src/translate/mod.rs::debounce_source`：门控只在 `!mutated && source_dirty_at.is_none()`
  早退；仅 `editor == source` 清 `source_dirty_at`（恢复停手后 200ms 到期 `apply_source`；Q-171 回归修复）。
- 改 `crates/aimio-app/src/richtext/bridge.rs::install_parsed_rich`（拆出 `install_live_rich`）：
  解锁编辑会话（`layout == Layout::Preview && !page_locked`）不替换活文档；锁住阅读/源码/分栏下整篇解析
  文本与活文档不同时以 `RichEditor::new(rich)` 替换（同步 `synced_text`/`live_prefix`/aria/`focus_reset`）；
  文本相同不替换（保块 id/撤销历史）；prefix 只首次装入，不覆盖已有活文档。
- 新增 6 条 Harness：`crates/aimio-app/src/workspace/split_source_sync_tests.rs`（在 `panes.rs` 底部以
  `#[cfg(test)] #[path = ...] mod split_source_sync_tests;` 注册）；未改 `scroll_sync`（实测无需）。
- 文档：plan 状态/实施结果、CHANGELOG Fixed 顶部 Q-242 条、roadmap §1.1 Q-242 行。

## 下一步（按优先级）

1. 所有者实机验收 Q-242：默认双栏下左栏源码改字/删字，右栏预览约 0.2s 内跟随；大纲/目录随改；分栏滚动同步不跳。
2. 验收通过后：按惯例重建安装版（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio.iss`
   → `dist\aimio-0.1.3-setup.exe`，0.1.3 默认不升版本号）；push 需所有者明确要求。
3. 未决待所有者裁决：Q-241 遗留 `![[...]]` Obsidian 嵌入、`<details>/<summary>` 折叠交互；笔记方言 B2~B8；
   D2 定义维护入口取舍（Frontmatter 式摘要行 vs 仅源码）。

## 关键实现事实（续作用）

- 测试断言方法：`Harness::settle()` 在 `motion(true)` 下可能推进 >200ms 虚拟时间（光标/动效跑完），
  不要用 `settle` 断言「防抖前尚未同步」；用 `advance(16ms)` 循环 + 条件等待（见新测试 `wait_source_synced`）。
- 源码编辑输入走 `EditorState::rev`（不走 `editor_mutated`）；`debounce_source` 的 `source_dirty_at` 是首次变脏计时
  （节流语义，连续输入每 200ms 应用一次），不要改成每次输入重置。
- 编辑会话保护条件用 `layout == Preview && !page_locked`（含暂离文档表面/残留锁态），不要退回只看 `is_editing_page()`。
- 富编辑锁回保块 id 的既有回归：`richtext/tests_regressions.rs::editing_lock_keeps_single_live_document_and_disk_boundary`；
  `tests/phase23_guard.rs` 断言 `bridge` 含 `install_parsed_rich`。
- 新测试文件是 `workspace/split_source_sync_tests.rs`，挂载在 `panes.rs`（避免给已近 600 行的 `panes_tests.rs` / `tests.rs` 加行）。
- 既有长期注意：`cargo test` temp PermissionDenied 时 TEMP 指向 `target-scratch` 会破坏 `aimio-workspace` path 测试
  （系统 TEMP 正常）；**不要**自动启动 Aimio GUI 或桌面 bat；并发跑两次 `cargo test --workspace` 会互踩；
  安装版构建后清理 `target/`；cpui 快照补丁 13 文件；release 走本机代理 7897；icacls 完整性标签坑。
- check-size 既有 WARN：活文档总数 163 > 软上限 150（本轮新增 plan 后仍在既有超限状态），非本轮引入。

## 未决问题 / 已知未修

- `links.rs::toggle_task_at` 的 `editor_external_change()` 会清空活文档（分栏点任务复选框短暂显示骨架）；
  Q-242 范围外未改，可记 backlog。
- Q-242 方案可选测试「译文开启时右栏译文投影随新活文档重建」未补（实现顺序沿用 `apply_parse_full`，逻辑上已覆盖）。
- `DefaultLayout::default()` 为 `Preview`；「双栏默认」指配置 `default_layout=split` 或离屏 `document` 页。

## 自验（2026-12-30）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets -- -D warnings`；
  `cargo test --workspace` **1447 passed / 0 failed / 1 ignored**（基线 1441 + 新增 6）；
  `scripts/check-size`（1 项既有 WARN）、`scripts/check-secrets` 通过。
- **not run**：安装版重建（待所有者验收后）、实机人工走查、译文视图分栏专项测试、push。
