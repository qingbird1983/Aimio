# 05 · 预览帧耗:测量与窗口化(2026-12-13)

- 状态:现行方案
- 何时读:改预览/译文渲染、调滚动与目录跳转、或怀疑长文档卡顿时。
- 关联:[02 cpui 能力](02-cpui-capability.md)、[04 离屏渲染](04-offscreen-render.md)、
  [phase-1 施工图 §18](../specs/phase-1/00-shell.md)、[P-002](../../../.agents/pitfalls/P-002-cpui%20无帧耗时采集,HUD%20只能用帧间隔且测试帧时间为常量.md)

## 1. 问题

10 万字文档(`tmp/samples/long.md`,121 个顶层块)打开后,预览每帧 **24.1ms**(60 FPS 预算
16.7ms),只能跑到约 40 FPS。空文档只要 0.4ms,说明成本随文档大小线性增长。

## 2. 测量方法

`crates/aimio-app/examples/perf.rs`(release):

```bash
cargo run -q -p xtask -- samples        # 生成 tmp/samples/long.md
cargo run -q --release -p aimio-app --example perf -- tmp/samples/long.md
```

用 `cpui_test::Harness` 离屏渲染,等后台解析落地(10 万字约 130ms),预热 5 帧后连测 40 帧,
报 p50 / p95 / 最大值。判定线 = 60 FPS 一帧 16.7ms。这是**应用层**成本(UI 构建 + 离屏绘制),
不含真实窗口的呈现与合成;真实窗口的帧间隔没有可靠探针(见 P-002)。

## 3. 根因

- cpui 是 immediate-mode:每帧重新声明整棵组件树,文本没有跨帧布局缓存。
- 预览把**全文所有顶层块**都声明一遍,长文档每帧重新排版全部文字。
- 成本 ≈ 0.23ms / 千字符(1000 段 10 万字 23.6ms、44K 字单段 10ms,与块结构无关)。

## 4. cpui 的能力边界(调研结论)

| 能力 | 结论 |
|---|---|
| 帧耗时 | `FrameOutput` 只有 `drawn / repaint / damaged / wake`,没有耗时;`CPUI_TRACE` 只打印事件与帧标志 |
| 虚拟列表 | `ui.list(count)` 公开,行高可实测(`estimated_row_height` 起步),只构建可见行 |
| 内部 `culled` | `pub(crate)`,只给 List/Select/Tree 用,应用不能直接调 |
| 列表 id | 由声明位置决定,不能注入;换文档后旧行高会串到新文档 |
| 滚动 API | `scroll_offset / set_scroll_offset / scroll_to_row / top_row`,偏移以「内容顶」为基准 |

## 5. 方案:自实现窗口化(`md_window.rs`)

不用 `ui.list`(高度表跨文档会串、行高估计无法按块类型定制),保留现有 `ui.scroll()`:

- **高度表** `BlockWindow`:`heights[i]` = 该顶层块的实测高度(含块间距)。未测块按块类型
  估计(标题 / 段落按字数 / 代码按行数 / 表格按行数…)。
- **每帧计划**:前缀和 → 由「上一帧滚动偏移 ± 800px 余量」算出要声明的块区间
  `start..end`;上方未渲染的块用一个固定高度占位,下方同理。
- **实测回填**:渲染过的块用 `children_with_response` 的 `rect.h` 写回高度表;
  `rect` 是上一帧布局,首帧全为 0,故首屏会在一两帧内校准。
- **高度表生命周期**:同一文档重解析(编辑防抖)保留前缀(编辑通常在局部);换文档时清空。
- **目录跳转**:用高度表算目标块的内容 y,`set_scroll_offset` 对齐;高度表每帧被实测修正,
  重复对齐到值稳定(最多 8 帧),未渲染块的估计误差在 2 帧内消掉。
- **目录标题位置**:直接用全量前缀和(不再依赖「渲染块的 rect」),未渲染的标题也有位置。

## 6. 结果

| 场景 | 改前 | 改后 |
|---|---|---|
| 分栏(编辑器 + 预览),稳态 p50 | 24.1 ms | **1.3 ms** |
| 纯预览,稳态 p50 | 23.5 ms | **1.2 ms** |
| 打开 10 万字(文档落地帧) | 86.8 ms | **16.0 ms** |
| 空文档 | 0.4 ms | 0.4 ms |

- 译文视图本来就用 `ui.list` 逐行虚拟化(见 `translate_view.rs`),不受本次改动影响。
- `tests/layout.rs::preview_declares_blocks_around_the_scroll_offset` 锁定「首屏外的块未声明、
  滚到底后声明」;`md_window` 单测锁定区间计算与类型估计。

## 7. 已知残留

- **估计高度误差**:拖滚动条一次到底时,可滚范围按已测块的均值扩张,可能需要再拖一次
  (真实内容比估计高约 20%)。
- **滚动条长度**随实测块变化而轻微跳动(首次滚过未测区域时)。
- **跳转首帧**用估计高度,2 帧内收敛;截图/录屏可能看到一次微调。
- 编辑器侧(分栏左栏)未单独测量;分栏与纯预览差值 < 0.7ms,暂不构成瓶颈。
