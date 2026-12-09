# P-027 deferred 浮层必须 occlude，否则点击穿透到下层 hitbox

> 模板文件：复制本文件为 `P-NNN-短slug.md`（NNN 三位递增编号）后删除本行；单篇 ≤ 80 行。
> 新增前先检索既有条目去重——同类坑更新原文件，禁止平行开新文件。

## 现象

（2026-12-09，Windows，Q-067）自绘右键 / 「…」/「+」菜单（`menu_view.rs` 的 `deferred(anchored())` 面板）
弹出后，点击菜单项会**同时**触发浮层正下方压着的那一行 / 那张卡的 `on_click`：
点「复制路径」打开另一篇文档、点「刷新」树乱跳、点「新建文件夹」视图跳走（被误报为「新建文件夹无效」——
文件夹其实建成了，磁盘上留着「新建文件夹 2/3」两次成功记录）。

## 根因

gpui（gpui-fast 0.1.20）的鼠标命中模型：`hit_test`（`window.rs` / `fast/composition.rs`）把包含指针的
**所有** hitbox 都收进 `ids`，只要前方没有 `HitboxBehavior::BlockMouse` 的 hitbox，`hover_hitbox_count`
就等于 `ids.len()`——**同一位置多层元素都算 hovered**。`on_click` 手势（div.rs）只检查自身
`hitbox.is_hovered(window)`，于是 mousedown/mouseup 落在重叠区时，浮层行与被压住的行/卡的 click
监听**都会触发**。`deferred` + `anchored` 只改变绘制顺序与定位，**不产生遮挡**。

菜单打开那一次点击不受影响，是因为「…」按钮在 `on_mouse_down` 里记 `opened: Instant`，
行 / 卡的 `on_click` 用 `menu_just_opened()`（300ms 窗口）抑制——只保护「打开菜单的那一下」，
不保护「点菜单项的下一下」。

## 修复

浮层根节点加 `.occlude()`（`InteractiveElement`）：hitbox 变 `BlockMouse`，后方 hitbox 全部
`is_hovered == false`。对齐 gpui-kit 组件版 `Popover` 自己的做法（`popover.rs` content 根节点
`.id("content").occlude()`）。`on_mouse_down_out` 不受影响：点浮层外 hitbox 不含指针，照常关菜单。

## 教训

- **自绘浮层的检查清单加一条：遮挡**。看到「点 A 却触发了 B」且 A/B 空间重叠，先查 hitbox 遮挡，
  再查事件传播（`stop_propagation` 只挡同一次分发的后续监听，挡不住另一个元素的完整 click 手势）。
- `menu_just_opened()` 这类时间窗抑制只覆盖打开动作本身，不能替代遮挡。
- 侧栏行 / 宫格卡的「子元素 hitbox 被父行覆盖」（`sidebar_row.rs` 头注释）是同一机制的反向表现：
  多层 hitbox 都活着，谁先收到取决于分发顺序。
