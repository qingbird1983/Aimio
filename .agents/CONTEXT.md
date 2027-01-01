# 工作上下文交接卡

- 更新：2027-01-01（会话主题：Q-252 修复审计 47 全部 14 条发现，自测通过待所有者验收）

## 当前状态（对照 roadmap 看板）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.4（已发布；本轮未升级版本）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- 分支 `phase-29-unified-source-truth`；Phase-29 方案/设计稿 00/ADR-0026 定稿，M1~M4 及验收后三项修复（双击展开不跳+ fold 动效、取消不可编辑对象单击选中环等）均已获所有者 **2027-01-01 验收通过**。
- 本轮 **Q-252**（看板进行中行）：修复 `docs/design/research/47-ponytail-audit-2027-01-01.md` 全部 14 条发现（5 Must / 6 Should / 3 Nice）。自测通过，**待所有者验收**；安装版仍是上一轮验收态（版本 0.1.4；Q-252 验收通过后按惯例重建安装版）。
- 上一轮验收态安装包：`dist/aimio-0.1.4-setup.exe` 8,842,034 B（2027-01-01 02:30:36，sha256 `a071ac4cc8db9d61371e9f1515d7a1d65c999f036928920cbb1e7b8c64328e26`）；`target/release/aimio.exe` 24,313,856 B（02:30:31）。

## 上一轮完成了什么（Q-252）

1. **must-fix 交互**：分栏左栏源码编辑器持焦时右栏阅读覆盖层不再消费 Ctrl+A/Ctrl+C（`render_document` 新增 `accept_keys` 门控；复制保留原始 Markdown）；跨块选区经过 HTML/图片/公式等源码型块时按整篇源字节选区替换（`input_source::active_target` 只在选区完全落在源码型块内时块内接管，跨块时整篇范围接管，不再只改该块前缀）；删除/替换最后一个可编辑段落只剩不可编辑块时补空段落编辑锚点（`mutation::caret_after_removal`，不再落 block id 0）。
2. **重解析与性能**：`plan_reparse` 对代码块首/末围栏行（含分隔换行）被触碰时回退整篇（删除闭合围栏不再与全量分叉）；`EditPlanner::apply` 不再整篇 `refresh` + `diff_bounds`：从 `EditPlan.patches` 收缩最小 `TextEdit`，用 `plan_reparse`/`reparse_blocks` 局部结果增量安装 `SourceMap`（形状不一致或整篇计划回落 `refresh`）；`SourceMapBuilder`/`SourceMap` 建 `(block,cell)` 与按顶层块索引（导入 O(N²)→近线性，`finish` 一次遍历建 owner 索引），查询拆到 `source_map/query.rs`。
3. **映射与缓存一致性**：`record_text` 转义优先于直接匹配且合并循环不吞 `\`（`a\\b` 往返正确）；代码块 `record_embedded` 从首行围栏之后定位内容；`typeset_flow` 展开缓存断言更新为按块失效（miss 1 / hit 1）；`SourceMap` 规模基准与 `EditPlanner` 键入基准进 `xtask bench`。
4. **app 侧状态与批处理**：后台整篇解析落地经 `document::adopt_fresh(fresh, previous)` 保留旧块 id（`install_live_rich` 替换活文档时展开目标不再跳块）；`editor_replace_batch` 批量 pin 平移按升序原始范围 + 累计 delta 映射后再 `shift_edits`；`blocks::retain_expanded_block` 去重收口到 `App::retain_expanded_block`。
5. **清理**：删除死文件 `planner/{session,store}.rs`（804 行）；删除 `aimio-editor::model` 旧 `EditorState` 历史/选区/替换接口（`Cursor`/`EditGroup`/`apply`/`record`/`replace`/`replace_group`/`undo`/`redo`/`can_undo`/`can_redo`/`select`/`invalidate`/`indent`/`outdent`/`line_count`/`logical_line` 及其旧测试；`EditorState` 只留视图状态/高亮/布局缓存；`reset()` 改无参，已同步 app 4 处调用；`aimio-editor/README.md` 已更新）。

## 下一步（按优先级）

1. 所有者验收 Q-252；验收通过后重建安装版（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio.iss` → `dist\aimio-0.1.4-setup.exe`，版本不升），再看板行移入已完成。
2. 可选后续（未列入当前阶段）：`EditPlan`/规划函数改纯输出 `TextEdit`（每键仍整篇 clone `work`；release 键均 4.3ms 已 < 16ms 预算）；增量重解析局部块类扩展（列表/引用/表格等）；长文档性能验收（`cargo xtask bench`：既存 `UI 线程链路` 预算在 debug 下本就 FAIL，按 release 口径；release 下该项也仍 25ms > 16ms，属既有 markdown 1.0 限制，非 Q-252 引入）。

## 未决问题

- Q-252 待所有者验收；无其它未决设计问题。`cargo xtask bench` 会因既有 `UI 线程链路`（release 25.07ms vs 16ms 预算）以 exit 1 结束，新增项无预算仅打印。

## 关键提醒

- 新坑已沉淀 [P-079](pitfalls/P-079-audit47-source-map-escape-and-batch-delta.md)：SourceMap 转义/围栏匹配顺序与批量编辑累计 delta。
- `SourceMap` 查询已外移 `source_map/query.rs`（`source_map.rs` 保持 <600 行）；私有字段由子模块直接访问，改结构时同步两边。
- 修 `EditPlanner::apply` 时不要改用 `reparse` 的 doc 整体替换 `plan.doc_after`：`map_blocks` 对交换块按位置匹配可能对调 id；当前实现保留 `doc_after` 只安装增量 map（形状一致才采用）。
- 验证证据（本轮）：全量 `cargo test --workspace --locked` = 全绿（上次 1578 passed/2 failed 的两条失败均已通过，且新增测试全过；app lib 453 passed）；fmt、clippy `-D warnings`、check-size（仅活文档 WARN）、check-secrets 通过；`cargo test -p xtask` 通过；bench 新项实测 release：import 2000 块 38.6ms / 4000 块 92.1ms、`to_source ×1000` 0.02ms、EditPlanner 键入（2000 块）4.31ms/键。
