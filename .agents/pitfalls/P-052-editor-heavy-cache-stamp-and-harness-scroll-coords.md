# P-052-编辑页大文档降级缓存戳与 Harness 滚动坐标

## 现象

2026-12-19 Phase-10 W5 接入 512KB 降级：1MB 文档稳态帧仍 ~8ms（每帧重估全块）；
Harness 大文档测试 `settle()` 报“10s 后仍请求下一帧”；`scroll_at` 没滚动。

## 根因

1. 降级缓存新鲜度原写作 `(!cached.estimated || want_real)`：离屏估算块 `want_real=false`
   永远不命中 fresh，每帧重新估算并重插全部块。应比较缓存形态是否与期望一致：
   `cached.estimated == !want_real`。
2. 编辑页 canvas 节点的 `rect()` 是整篇滚动内容高度（1MB 文档数十万 px），`scroll_at` 取
   `rect.y + rect.h*0.5` 落在窗口外，滚轮事件不进滚动容器。
3. 大文档 debug 每帧较慢，`settle()` 等平滑滚动/重绘会超过 Harness 自带的 10s 防死循环检测。

## 修复

- `layout.rs::ensure_layout`：`fresh = rev/width/image_stamp 相同 && cached.estimated == !want_real`；
  `estimated` 占位布局 `spans/lines` 为空，`line_for_offset`/`hit_pos` 对空 lines 需防护。
- Harness / 基准滚动用窗口可见坐标（如 `(700, 420)`），不要用 canvas 节点的 rect 中心。
- 大文档测试用 `scroll_at` 后 `advance` 几帧检查 `view_offset`/重排，不用 `settle()`。

## 预防

- 任何“估算↔真实”双形态缓存都断言两态切换后稳态帧不再重建（可测 `cache` 未变或看帧耗）。
- 基准脚本先确认滚动坐标确实改变了 `view_offset`，否则测到的是空滚动的假指标。
