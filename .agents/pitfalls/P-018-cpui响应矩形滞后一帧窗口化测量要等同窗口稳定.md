# P-018 cpui 响应矩形滞后一帧：窗口化测量要等同窗口稳定

- 现象（Phase-3 W3 验收反馈，2026-12-15）：长文档（`briefs/LoomMD验收/排版语法演示.md`）点击大纲
  「序列图」后视图停在流程图区域（偏约 400px），流程图顶部被视口裁掉；空占位 column 的
  `children_with_response(...).rect().h` 读到的总是上一帧同位置元素的高度；大跳跃滚动后整屏空白。
- 根因：cpui 的 `Response::rect()` 反映上一帧（按元素 id 复用节点）的布局，不是本帧刚设的
  style。窗口化 `render_document` 在窗口区间（`plan.start..plan.end`）因滚动/跳转发生变化的
  那一帧仍把 `rect.h` 写回 `window.measure(index, …)`，把上一帧别的块高度写到新块索引上，
  高度表被污染并放大为跳转振荡；目录跳转原逻辑又用「连续两帧估计 target 相同」判停，
  窗口未真正到达/未稳定就提前停止。
- 修复 / 预防：
  1. `BlockWindow` 记录上一帧窗口区间（`range`），只有 `same_range(start,end)` 的连续同窗口
     帧才回填 `measure`；`retain`（重解析）清空 range；
  2. `render_document` 只在本帧窗口稳定且目标块确实被渲染时报告 `jump_rendered` 与目标
     窗口 y；未渲染时给高度表估计内容 y；
  3. `panes.rs` 跳转：未渲染→按估计位置请求 offset 并把新偏移提前写入下一帧
     `preview_scroll`；请求后等一帧（`jump_last == offset` 且 `!jump_rendered` 只计数不动），
     稳定后按 `target - page.top` 校正；最多 24 帧；对齐即停；
  4. `md_window::estimate` 的 Mermaid 按源码行数估高、空壳 HTML 块估 24，减小滚动跳动。
- 参考：`crates/aimio-app/src/preview/md_window.rs`、`md_view.rs::render_document`、
  `workspace/panes.rs` 的 jump 段；集成回归 `tests/diagrams_images.rs::
  outline_jump_aligns_sequence_heading_and_keeps_diagram_visible`。
- 复发记录：无。
