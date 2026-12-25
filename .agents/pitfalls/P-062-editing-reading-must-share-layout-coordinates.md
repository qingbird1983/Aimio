# P-062 编辑页与预览页必须共用同一排版坐标，不得为 chrome 留白改排版起点

## 现象

Phase-22 五轮后切换预览 / 编辑，整页内容高度不一致（编辑页整体低 8px，切页跳动）。所有者 2026-12-25 反馈：「编辑页为了让上面图片焦点环显示，把整个页面下移了，但预览页没有动，导致切换两个页面不在一个高度上」。

## 根因

- 焦点环 `ring_rect` 相对媒体槽顶本就上溢 `RING_PAD = 8z`（负 y）；五轮误判会被画布上边界裁剪，在 `LayoutCache::layout` 给编辑态 `running_y` 加 `top_inset = 8z`（阅读态 0），污染了 `tops` / `total_height`，编辑与阅读成了两套坐标。
- 实际编辑页与阅读页共用 `reading_geometry::geometry` 的 `page.top = 48px`（环 -8 仍落在页顶留白内），且 cpui `Canvas` 默认 `clip = false`（P-015），只受祖先滚动视口裁剪；焦点环不需要下移排版。

## 修复

- 删除 `media_card::top_inset` 与 `cache.rs` 的编辑态顶留；`running_y` 两态都从 0 起，编辑 / 阅读共用 `tops` 与 `total_height`。
- 回归：`phase22_source_card::editing_and_reading_share_same_top_without_ring_inset` 断言两态 `tops[0] = 0`、`total_height` 相等，且 `ring_rect.y < 0`（外溢由 `page.top` 与不裁剪自身的画布容纳）。

## 预防

- 瞬时 chrome（焦点环 / 按钮 / 选区 / 工具栏）只进绘制与命中，**不进** `LayoutCache` 排版起点；编辑与预览必须走同一套 `tops`。
- 遇到 chrome 溢出先核对页面外层 `page.top` 与祖先 clip（P-015），不要用布局留白补。
- 同源复发（八轮 `layout_image_editing` 传 `show_caption=false`）一并收敛：编辑态与阅读态调用同一媒体布局函数时必须传同一显示参数。
- 回归守卫：`tests/phase22_align.rs::editing_and_reading_share_block_heights_for_baseline_blocks` 逐块断言编辑态与阅读态 `height` / `top` / `total_height` 一致（无展开源码卡 / 无光标 / 无标记时）。新增编辑态分支先跑这条。
