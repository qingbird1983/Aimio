# 工作上下文交接卡

- 更新：2026-12-30 · 会话主题：**Q-242 方案定稿（双栏源码编辑 → 预览同步；本轮只做规划设计，未改代码）** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- Q-241 已验收（2026-12-30），安装版已重建 `dist\aimio-0.1.3-setup.exe`（0.1.3 未升）；Q-240 状态以 roadmap §1.1 为准。
- 本轮新增：Q-242 方案 `docs/design/plans/q-242-split-source-preview-sync.md`（roadmap §1.1 加行）；未改代码/测试，未重建安装版。

## 下一轮（按优先级）

- 实现 Q-242：按方案 §3 改 `translate/mod.rs::debounce_source`（R1 防抖计时不被无信号帧清空）与
  `richtext/bridge.rs::install_parsed_rich`（R2 非编辑会话整篇解析替换活文档），加滚动同步保护与
  Harness 回归（方案 §5，新文件建议 `richtext/tests_split_source_sync.rs`）。

## 关键实现事实（下一轮直接可用）

- **R1**：`debounce_source` 的 `if !mutated || self.editor == self.source { source_dirty_at = None; ... }`
  在停手后的无信号帧清掉计时 → `apply_source` 永不触发（Q-171 审计 27·14 引入回归）。修法：门控只
  跳过稳态比较（`!mutated && source_dirty_at.is_none()` 才早退），仅 `editor == source` 清计时。
- **R2**：`apply_parse_full → install_parsed_rich(rich, false)` 只有 `live_prefix` 首屏升级才替换活文档；
  普通文档丢弃新 `RichDoc`，分栏右栏 `reading_body` 仍读旧 `rich_editor.editor.doc`。
- 编辑会话拥有活文档的判定：`layout == Layout::Preview && !page_locked`；整篇解析落地且
  `editor.doc.source != rich.source` 时用 `RichEditor::new(rich)` 替换并同步 `synced_text/live_prefix/
  rebuild_aria_value/focus_reset`；内容相同不替换（保富编辑块 id 与撤销历史）。
- 顺序：`apply_parse_full` 中替换在 `base_reading.reset_doc()` 与译文投影重建之前（现有顺序可复用）。
- 回归保护：`richtext/tests_regressions.rs::editing_lock_keeps_single_live_document_and_disk_boundary`（富编辑锁回保块 id）；
  `tests/phase23_guard.rs` 断言 `bridge` 含 `install_parsed_rich`。
- 分栏测试模板：`workspace/panes_tests.rs::split_harness`；`DefaultLayout::default()` 是 Preview，
  「双栏默认」= `default_layout=split` 或 `boot::offscreen("document", …)`。

## 未决问题

- Q-241 遗留待所有者裁决：`![[...]]` Obsidian 嵌入（跨 workspace 资源解析）、`<details>/<summary>` 折叠交互；
  笔记方言 B2~B8 剩余范围；D2 定义维护入口取舍（Frontmatter 式摘要行 vs 仅源码）。
- Q-242 口径已定（所有者选择「修同步」）：右栏保持同一活文档渲染，不改成可编辑编辑页；200ms 节流不逐键。
- 本轮顺带发现未处理：`links.rs::toggle_task_at` 的 `editor_external_change` 会清活文档（分栏点任务框短暂骨架）；
  方案 §6 明确不在 Q-242 范围，可实现时视情况记 backlog。

## 关键提醒（坑 / 规范 / 易错点）

- `cargo test` temp PermissionDenied 时 TEMP/TMP 指仓库内 `target-scratch`，但 `aimio-workspace` path 测试对
  TEMP 路径形态敏感（系统 TEMP 正常）；**不要**自动启动 Aimio GUI 或桌面 bat；Bash heredoc 反斜杠坑；
  并发跑两次 `cargo test --workspace` 会互踩（单跑均过）。
- 安装版构建后清理 `target/`；cpui 快照补丁 13 文件；发布链路代理 7897；icacls 完整性标签坑（长期有效）。
- 文档与看板纪律：实施细节进 plan/CHANGELOG/CONTEXT，roadmap 看板行只留一句话目标 + 状态 + 链接。

## 自验（本轮）

- 本轮仅文档改动（plan / roadmap / CONTEXT），未改代码、未跑 cargo 门禁；收尾执行 `scripts/check-size` /
  `scripts/check-secrets`（结果见本轮对话）。
