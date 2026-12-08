# ADR-0003：Markdown 解析层选型 markdown-rs 与后台异步解析

- 状态：生效
- 日期：2026-12-04
- 关联：[standards/02 附录 A](../standards/02-coding.md) · [ADR-0002](ADR-0002-gpui-kit-ui-stack.md)
- 取代：无
- 何时读：修改 `aimio-md` 解析实现、评估替换解析库或调整性能基准口径前

## 背景

Aimio 需要同时支撑 CommonMark + GFM 的预览渲染、AST 原文字节偏移映射（用于逐段译文切分与目录定位），以及 10 万字长文档编辑时的流畅度（UI 帧预算 ≤ 16.7ms）。

## 决策

1. **解析库定为 `markdown`（wooorm/markdown-rs）`^1.0.0`**（与 gpui-kit 同版本线），开启 GFM 与 frontmatter；调用处一律包裹 `std::panic::catch_unwind` 防护上游已知 panic（#275）。
2. **整篇解析与翻译单元计算移出 UI 线程**：在 GPUI `background_executor` 执行，采用递增序号丢弃过期结果；units 未就绪期间翻译与导出入口禁用。
3. **`xtask bench` 预算口径约束 UI 线程纯逻辑链路**（块切分 + 失效判定 + 对照渲染），整篇 `to_mdast` 解析（10 万字约 138ms）保留为无预算报告项持续观测。

## 理由

- 否决 `pulldown-cmark`：其为事件流需自建 AST，且与 gpui-kit 内部渲染（同样用 `markdown::to_mdast` + `ParseOptions::gfm()`）不同源，块结构对齐成本高。
- 实测 10 万字整篇解析在 UI 线程导致 254ms 掉帧；移入后台后 UI 线程降至 0.95ms，且避免了当前块级增量解析 14% 边界范围不一致的复杂度（增量解析记 backlog）。

## 后果

- 积极：零新增编译单元、AST 块结构与预览天然同源、长文档编辑不卡 UI 线程。
- 代价：依赖 `markdown-rs` 整篇解析速度；若未来后台解析与 TextView 争抢 CPU，再启动块级增量解析或重评解析器。
