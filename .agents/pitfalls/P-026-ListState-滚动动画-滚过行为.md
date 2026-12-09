# P-026-ListState 滚动动画靠「滚过才停」判定会过冲回弹

> 模板文件：复制本文件为 `P-NNN-短slug.md`（NNN 三位递增编号）后删除本行；单篇 ≤ 80 行。
> 新增前先检索既有条目去重——同类坑更新原文件，禁止平行开新文件。

## 现象

（2026-12-09，Windows，Q-065）目录面板点击向下跳转时正文滚过目标标题一行多、顿一下再弹回；
向上跳转则有约 10px 的小过冲再回弹。`smooth_scroll` 每帧 `scroll_by`，判定逻辑自认无问题。

## 根因

gpui `ListState`（gpui-pre `elements/list.rs`）的两个非显然行为叠加：

1. `logical_scroll_top().item_ix` 是「视口顶部那一行」，向下滚动跨进目标行的瞬间
   `item_ix == target` 但 `offset_in_item` 是已滚进块内的深度（通常 > 0.5px）——
   「到达」判定几乎永远不成立，动画会继续把整块滚完、跨进下一行才触发停止条件，
   再 `scroll_to` 弹回，形成肉眼可见的过冲。
2. `scroll_by` 内部把像素偏移换算成 `ListOffset` 时落在块边界按 `Bias::Right` 取右侧块
   （offset 归 0）——这反而是精确对齐可利用的性质：`scroll_by(-offset_in_item)` 恰好停在块顶。

另外 `bounds_for_item(ix)` 只覆盖 `ix >= scroll_top.item_ix` 的已测量项：向下可用
（目标在下方，overdraw 800~1000px 内必已测量），向上恒 `None`，两个方向要分开处理。

## 修复

- 新增 `crates/aimio-app/src/outline_scroll.rs`：纯函数 `scroll_frame` 按帧决策
  （向下用 `bounds_for_item` 的实测距离钳住步长 + 末段距离折半减速；向上进入目标块后按
  `offset_in_item` 收敛到 0；远距离粗滚一步跨过目标立即对齐，回弹只剩一步）；
- `outline.rs::smooth_scroll` 改为消费该决策，停判定不再依赖「滚过目标行」；
- 模拟测试（块高数组复刻 `scroll_by` 换算）固化「向下全程不越过目标行 / 向上块内零跨行」。

##（Q-066 追加，2026-12-09）固定时长动效的正确姿势

像素距离收敛版仍有缺陷：时长 = 距离 ÷ 步长，跨段越多滚得越慢。改固定总时长
（参考 ArcMD `internal/editor/outline.go` 的 `outlineJump`：320ms + easeOutCubic 绝对插值）时：

- **`ListState` 没有可读写的绝对滚动坐标**，ArcMD 式 `from + (to-from)·e(t)` 插值不可照抄。
  等效做法是**时间差分**：测得起点视口顶到目标块顶的有向距离 `d0`（向下正、向上负），
  每帧推进 `d0 × [e(t) − e(t_prev)]`——曲线单调且 `e(1)=1`，差分累计恰好走满 `d0`，
  永不越过目标；时长与距离解耦。
- **向上测距用同帧往返探测**：`bounds_for_item` 对视口上方项恒 `None`。先
  `scroll_to(target)` 把锚点临时放到目标块顶（此时起点行在视口下方转为可测），读
  `bounds_for_item(start_ix)` 后立刻 `scroll_to(start)` 恢复。全程同步、不 `notify`，
  不触发渲染，肉眼无感；由此拿到精确 `d0`，无需按平均块高估计。
- **动画时长用真实时钟**（`Instant::now()` 累计），`dt` 取帧间实测并钳制——`timer(16ms)`
  有抖动，按帧数近似会让曲线随帧率变形。
- **动画期间手动滚动必须让位**：按帧内锚点变化检测（同块比像素偏差、跨行只比方向），
  参考 ArcMD `stepJump` 的打断逻辑。

## 预防

- 写任何「每帧 scroll_by 收敛到某行」的动画：停止判定用像素距离或**时间差分**
  （参照 `outline_scroll`），不要用行号越过与否；决策提纯为纯函数 + 模拟测试。
- 需要总时长恒定的动效（跳转、长距离滚动），优先固定时长 + easeOutCubic 时间差分，
  距离只进 `d0`，不进帧步长。
- 需要「滚到某行顶」而无需动画时直接 `scroll_to(ListOffset { item_ix, offset_in_item: px(0.) })`，
  或上游 `scroll_to_reveal_item`（语义是整块可见，非块顶对齐）。

##（如复发）再次发生记录

- 【YYYY-MM-DD：…（复发说明预防失效，须升级预防措施或写决策记录）】
