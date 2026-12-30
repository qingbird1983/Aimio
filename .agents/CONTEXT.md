# 工作上下文交接卡

- 更新：2026-12-30 · 会话主题：**Q-242 验收通过（双栏源码编辑 → 预览同步），安装版 0.1.3 已重建** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-242 验收通过（2026-12-30）**：所有者实机验收通过；安装版重建 `dist\aimio-0.1.3-setup.exe`
  8,554,970 B（16:25:51；0.1.3 未升；`sha256:0f9cc73c…3f5138`；仅本地，未推送）。
  方案/实施记录：[q-242-split-source-preview-sync.md](docs/design/plans/q-242-split-source-preview-sync.md)。
- Q-242 实现落点：`translate/mod.rs::debounce_source` 门控修复（停手后 200ms 到期照常 apply_source）；
  `richtext/bridge.rs::install_parsed_rich` 非编辑会话整篇解析同步活文档；新增 6 条 Harness
  `crates/aimio-app/src/workspace/split_source_sync_tests.rs`（挂在 `panes.rs` 的测试子模块）。
- Q-241 已验收（2026-12-30），安装版随本轮 Q-242 重建覆盖；Q-240 状态以 roadmap §1.1 为准。

## 下一轮（按优先级）

1. 待所有者指定下一项工作（说"开始"即按指示规划/实施）。
2. 可选收尾/候选：Q-241 遗留 `![[...]]` Obsidian 嵌入与 `<details>/<summary>` 折叠交互（待裁决）；
   笔记方言批 B2~B8 剩余范围（待裁决）；D2 定义维护入口取舍（待裁决）。
3. 本轮顺带发现未修（backlog 候选）：`links.rs::toggle_task_at` 的 `editor_external_change()` 会清空活文档，
   分栏点任务复选框会短暂显示骨架——不在 Q-242 范围，可后续小单收。
4. Q-242 方案可选测试未补：译文开启时右栏译文投影随新活文档重建的专项测试（逻辑沿用 `apply_parse_full`）。

## 关键实现事实（续作用）

- `debounce_source` 门控：`!mutated && source_dirty_at.is_none()` 才 O(1) 早退；仅 `editor == source` 清计时；
  `source_dirty_at` 是首次变脏计时（节流口径，连续输入约每 200ms 应用一次），不要改成每次输入重置。
- 编辑会话（解锁编辑页）保护条件用 `layout == Layout::Preview && !page_locked`（含暂离文档表面/残留锁态）；
  不要退回只看 `is_editing_page()`。文本相同不替换活文档（保块 id/撤销历史）。
- 既有回归：`richtext/tests_regressions.rs::editing_lock_keeps_single_live_document_and_disk_boundary`；
  `tests/phase23_guard.rs` 断言 `bridge` 含 `install_parsed_rich`。
- 测试断言方法：`Harness::settle()` 在 `motion(true)` 下可能推进 >200ms 虚拟时间（动效跑完），
  不要用 `settle` 断言「防抖前尚未同步」；用 `advance(16ms)` 循环 + 条件等待（见 `wait_source_synced`）。
- `panes_tests.rs` / `richtext/tests.rs` 都接近 600 行上限，加测试请新建文件并挂载（如本轮做法）。
- `DefaultLayout::default()` 为 `Preview`；「双栏默认」= 配置 `default_layout=split` 或离屏 `document` 页。
- 长期注意：`cargo test` temp PermissionDenied 时 TEMP 指 `target-scratch` 会破坏 `aimio-workspace` path 测试
  （系统 TEMP 正常）；**不要**自动启动 Aimio GUI 或桌面 bat；并发跑两次 `cargo test --workspace` 会互踩；
  cpui 快照补丁 13 文件；release 走本机代理 7897；icacls 完整性标签坑；安装版构建后按需清 `target/`。
- check-size 既有 WARN：活文档总数 163 > 软上限 150（非本轮引入）。

## 未决问题

- Q-241 遗留待所有者裁决：`![[...]]`（跨 workspace 资源解析）、`<details>/<summary>` 折叠交互；
  笔记方言 B2~B8 范围（WikiLink/`[TOC]`/定义列表等）；D2 定义维护入口（Frontmatter 式摘要行 vs 仅源码）。

## 自验（本轮验收轮）

- **passed**：Q-242 实机验收通过（2026-12-30）；本地安装版重建：release 构建 3m57s
  （`target\release\aimio.exe` 23,029,760 B，16:25:41，FileVersion 0.1.3）→ ISCC 4.5s →
  `dist\aimio-0.1.3-setup.exe` 8,554,970 B（16:25:51）。
- **not run**：push（需所有者明确要求）；译文开启下的分栏源码编辑专项测试（可选项未补）。
