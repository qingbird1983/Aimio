# Q-242 双栏源码编辑 → 预览同步（防抖门控回归 + 活文档同步）

- 状态：已验收（2026-12-30 所有者实机验收通过；安装版已重建，0.1.3 未升）
- 日期：2026-12-30
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1.1 · [ADR-0023](../adr/ADR-0023-single-live-document-preview-baseline.md) ·
  [Phase-23 设计稿 00](../specs/phase-23/00-unified-preview-baseline.md) · [standards/11](../standards/11-backend-first.md) ·
  [standards/12](../standards/12-interaction-first.md) · [Q-171 审计 27](../research/27-ponytail-audit-2026-12-21.md)
- 何时读：实现 / 复查双栏源码编辑同步、`debounce_source`、`install_parsed_rich` 或源码编辑后预览不更新问题时。
- 当时背景：所有者反馈「双栏默认下，编辑源码的文字，渲染预览页没有显示，不及时跟着变」。
  讨论确认不把右栏改成可编辑编辑页：右栏与编辑页本就渲染同一活文档（同基座、同几何），
  缺的是「源码文本 → 活文档」的同步链路。

## 1. 现象与复现

- 打开文档进入分栏（左栏源码编辑器，右栏阅读预览），左栏输入/删除文字，停手等待。
- 右栏内容不变；同时 `App.source` 不更新、大纲/翻译单元也不更新（派生数据全部停在打开时）。
- 对照：从源码/分栏切到「预览」解锁编辑页时，编辑页能显示最新文本（`ensure_rich_session`
  在 `synced_text != App.editor` 时按源码重新导入了活文档）——说明渲染链路本身没问题。

## 2. 根因（两条，缺一不同步）

### R1 防抖计时器被无信号帧清掉（`crates/aimio-app/src/translate/mod.rs::debounce_source`）

```rust
let mutated = self.editor_mutated || self.source_editor.rev != self.debounce_rev_seen;
self.editor_mutated = false;
self.debounce_rev_seen = self.source_editor.rev;
if !mutated || self.editor == self.source {   // ← 问题分支
    self.source_dirty_at = None;
    return false;
}
```

- 时间线：输入发生后下一帧 `mutated=true`、`editor != source` → 置 `source_dirty_at = now`，
  因不足 200ms 请求 200ms 后重绘并返回；到期帧 `mutated=false`（无新输入），落入
  `!mutated` 分支把 `source_dirty_at` 清掉并返回 → **`apply_source` 永远不触发**。
- 引入自 Q-171（审计 27·14）的代次门控：原逻辑只有 `if self.editor == self.source` 清计时器；
  门控只应豁免「常态帧的全量比较」，不能清掉在途的脏计时。
- 影响：源码编辑（源码布局与分栏左栏）后 `source`/`units`/`outline`/`footnote_index` 均不更新、
  `reparse_units` 不发起。富编辑锁回由 `flush_rich_to_reading` 兜底，所以只在源码/分栏暴露。
  注意 `handle_input` 的源码输入走 `EditorState::rev`，不走 `editor_mutated`，同样被清掉。

### R2 整篇解析落地不替换非编辑会话的活文档（`crates/aimio-app/src/richtext/bridge.rs::install_parsed_rich`）

- `apply_parse_full` → `install_parsed_rich(rich, false)`：已有活文档时只有
  `!prefix && live_prefix && !is_editing_page() && 旧 doc.source.len() < 新 source.len()`
  才替换。普通文档 `live_prefix=false`，整篇解析产出的新 `RichDoc` 被直接丢弃，只刷新
  `units/outline/block_ranges/footnote_index` 并 `base_reading.reset_doc()`。
- 分栏右栏 `panes.rs::render_split → reading → reading_body` 渲染的仍是
  `app.rich_editor.editor.doc`（旧活文档）；`DocViewport` 锚点也还是旧块 id。
- 「编辑页中不替换」的保护本身正确（富编辑页是活文档真源，防块 id 重排/光标跳位），
  但缺少「非编辑会话（锁住阅读 / 源码 / 分栏）按最新解析结果替换活文档」的分支；
  编辑页之所以正确，是解锁时 `ensure_rich_session` 会比 `synced_text` 重导入。

## 3. 方案（最小完整改动，不动后端、不换右栏渲染器）

原则：右栏继续渲染唯一活文档（ADR-0023 I3）；不新增第二份 doc/缓存；不改页面几何；
保留 200ms 节流（沿用 `source_dirty_at` 首次变脏计时，连续输入最多落后约 0.2s 刷新一次；
长文档仍走后台解析 + `parse_pending` 合并，不逐键同步）。

### 3.1 修 `debounce_source` 的计时语义（R1）

- `source_dirty_at` 只在 `editor == source`（已同步）时清除；无新变化信号但已有在途脏计时时
  继续走到期判断；无信号且无在途脏才 O(1) 早退：

```rust
let mutated = self.editor_mutated || self.source_editor.rev != self.debounce_rev_seen;
self.editor_mutated = false;
self.debounce_rev_seen = self.source_editor.rev;
if !mutated && self.source_dirty_at.is_none() {
    return false; // 常态帧 O(1) 早退（门控本意）
}
if self.editor == self.source {
    self.source_dirty_at = None;
    return false;
}
// 以下保持：首次变脏 get_or_insert(now)，不足 200ms 时 request_repaint_after 继续等，到期 apply_source
```

- 连续输入期间 `mutated` 多数帧为真、脏计时已存在，走原节流；停手后到期帧 `mutated=false`
  但 `source_dirty_at.is_some()`，仍进入计时判断并 `apply_source`。
- 更新函数注释（门控只跳过稳态比较，不清在途脏计时）。

### 3.2 `install_parsed_rich` 支持非编辑会话整篇替换活文档（R2）

- 编辑会话拥有活文档的判定：`let edit_owns_live = self.layout == Layout::Preview && !self.page_locked;`
  （解锁编辑态即算，含暂离文档表面；比 `is_editing_page()` 少 `main_view`/`surface` 条件，
  避免在主页/设置/宫格残留锁态时误替换编辑会话）。
- 分支：
  1. `editor.is_none()`：保持现有首次装入口径（`synced_text = doc.source`、`live_prefix = prefix`、
     `rebuild_aria_value`、`focus_reset`）。
  2. `prefix == true`（首屏前缀，长文档渐进加载）：保留现有升级条件
     （`live_prefix && !edit_owns_live && 旧 source 更短`），不降级整篇活文档。
  3. `prefix == false`（整篇解析）且 `!edit_owns_live` 且 `editor.doc.source != rich.source`：
     用 `RichEditor::new(rich)` 替换活文档，`synced_text = 新 doc.source`、`live_prefix = false`、
     `rebuild_aria_value()`、`focus_reset()`；内容相同则不替换（保住富编辑锁回后的块身份与
     撤销历史，`editing_lock_keeps_single_live_document_and_disk_boundary` 依赖此点）。
- 替换发生在 `apply_parse_full` 现有流程内：随后 `base_reading.reset_doc()` 清旧排版/交互缓存
  （缓存键本就含 `BlockId` + 内容哈希，未改块可复用）；译文开启时随后
  `rebuild_translation_projection()` 基于新活文档重建投影；大纲/脚注同批已更新。
- 保留函数名 `install_parsed_rich`（`tests/phase23_guard.rs` 断言）并更新注释。

### 3.3 分栏滚动同步不被替换打乱（实测结论：无需改代码）

- 替换活文档后 `viewport.anchor` / `scroll_sync_anchor` 仍引用旧文档的块与字节；右栏
  `last_layout` 被 reset，下一帧 `scroll_sync::tick` 可能由旧锚点换算出的错位字节反拖左栏。
- **实现实测（2026-12-30）**：现有机制已足够——替换当帧 `reading_body` 用新布局重建
  `viewport.record` 锚点，`scroll_sync` 旧字节与编辑器新顶字节比较时编辑器主导（`ToRight`）
  重对齐，不触发反拖；`split_source_edit_keeps_both_scroll_positions` 回归测试锁定
  （两侧滚动后编辑，双栏位置不跳回顶部、不被拉走）。因此未改动 `scroll_sync` 代码；
  若后续长文编辑实测出现反拖再按原预案用字节锚点复位。

## 4. 后端归属判定（standards/11）

- 不改 `aimio-markdown` / `aimio-translate`：`parse_units`（后台解析产出 `RichDoc`）、
  `RichEditor::new/from_source/export`、`LayoutCache`（键含块身份与 `origin_hash`）均已有。
- 本任务改动是 app 层文档会话状态机（防抖计时 + 替换判定 + 分栏同步锚点复位），属 UI 事件循环
  与会话装配，无新算法、无 IO、无解析逻辑；不新增后端入口。

## 5. 自验

新增 Harness 回归（建议 `crates/aimio-app/src/richtext/tests_split_source_sync.rs`，
`richtext/mod.rs` 注册 `#[cfg(test)] mod tests_split_source_sync;`；`panes_tests.rs` 复用
`split_harness` 打开方式）：

1. **防抖触发（R1）**：源码布局/分栏输入后停手，推进 ≥200ms + 等后台解析 → `App.source == App.editor`、
   `units_ready` 回到 true、`outline`/派生数据更新。
2. **分栏右栏同步（R2）**：左栏点击源码并输入新文字，推进时间等解析落地 → 右栏可访问 Label
   （右侧坐标区）出现新文字、旧文字不再显示；`rich_editor.editor.doc.source` 含新文字且与
   `source` 一致；磁盘文件未变、`dirty=true`。
3. **删除/替换**：删除或改写已有文字同样同步（不只是追加）。
4. **源码布局 → 预览**：源码布局编辑后切回预览（锁住阅读），显示新文本。
5. **连续输入**：间隔小于 200ms 连续输入，最终右栏是最新文本，旧解析结果不覆盖新内容。
6. **编辑页保护回归**：富编辑解锁页中输入后后台解析落地不替换活文档（块 id 不变）；
   既有 `editing_lock_keeps_single_live_document_and_disk_boundary` 保持绿。
7. **滚动不跳**：在文档中部编辑后右栏/左栏不跳回文首、不反拖（`source_scroll_offset` 稳定）。
8. **长文档前缀升级不回归**：首屏前缀 → 整篇升级仍工作；分栏编辑后最新内容生效。
9. （实现成本低则补）译文视图开启时，分栏源码编辑后右栏译文投影基于新活文档重建。

门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
`cargo test --workspace`、`bash scripts/check-size`、`bash scripts/check-secrets`。
实机验收（所有者）：默认双栏下左栏改字/删字，右栏约 0.2s 内跟随；滚动仍同步；保存前后磁盘行为不变。

交付形态：两处修复 + 滚动同步保护（如需）+ Harness 回归 + CHANGELOG/看板/CONTEXT 更新。
安装版按所有者验收后重建（0.1.3 默认不升版本号）。

**实施结果（2026-12-30）**：实际新增 6 条 Harness（`crates/aimio-app/src/workspace/split_source_sync_tests.rs`，
`panes.rs` 测试子模块注册），覆盖上面 1~8（1/2 合并为端到端一条；9 译文可选未补）；全量
`cargo test --workspace` 1447 passed / 0 failed / 1 ignored（基线 1441 + 6）；
fmt / clippy / check-size / check-secrets 通过。验收（2026-12-30）：所有者实机验收通过；本地安装版重建
`dist\aimio-0.1.3-setup.exe` 8,554,970 B（0.1.3 未升，仅本地，未推送）。

## 6. 明确不做 / 风险

- 不把右栏改成可编辑编辑页或双编辑入口（所有者已确认方向）；不换渲染器。
- 不逐键同步、不缩短防抖到 0；长文档逐键全量解析会卡 UI（规范 12）。
- 不新增第二份活文档/缓存；不改 `LayoutCache` 键；不把 `parse_units` 移回 UI 线程。
- 不在本轮顺手改 `links.rs::toggle_task_at`（`editor_external_change` 清活文档导致分栏短暂骨架）
  与富编辑查找/IME 等其它路径；如需另记 backlog。
- 风险：长文档 0.2s 周期全量解析 + 主线程装新 `RichDoc`（`RichEditor::new` 语义哈希）的卡顿；
  视口锚点在大量文本增删时的轻微位移；实现后用测试 7 与长文档实测确认。
