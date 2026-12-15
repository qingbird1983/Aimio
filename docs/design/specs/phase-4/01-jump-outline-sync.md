# Phase 4 / W4-W5：平滑跳转、目录跟随与分栏同步

- 状态：定稿（2026-12-15）
- 日期：2026-12-15
- 关联：[phase-4 合同](../../plans/phase-4-reading-layout-scroll.md) ·
  [00-scroll-layout](00-scroll-layout.md) · [research/14](../../research/14-reading-layout-scroll-i18n-theme.md) ·
  原版 Aimio `outline_scroll.rs` / `outline_jump.rs` / `scroll_sync.rs`（路径见 `local/paths.md`，
  只参考原理与参数）

## 背景

现状：

- 目录点击按高度表估计 offset，`set_scroll_offset` 瞬移，再最多 24 帧「估计跳 → 实测对齐」；
  没有动画，也没有用户滚动打断。
- 目录跟随只在原文预览调用；译文视图不更新；长目录当前项不会滚入面板视口。
- 分栏滚动同步只有配置与设置开关，没有实现；cpui 已提供 `scroll_metrics` /
  `set_scroll_offset`，不需要原版的轮询线程。

本设计定义统一的状态机与纯逻辑，供 W1 的滚动外壳和 W3 的译文块流共用。

## 目标

- 长目录点击 → 固定总时长 320ms 的 easeOutCubic 平滑滚动；用户滚动可打断；终点精确对齐。
- `reduce_motion` 或 `theme.motion == 0` 时同帧落位，不播动画。
- 原文与译文视图都更新目录高亮；长目录当前项自动滚入面板视口。
- 分栏编辑器 ↔ 右栏按滚动进度双向跟随，无回弹；开关关闭时互不影响。

## 方案

### D1 跳转状态机（绝对 offset 模型）

原版用 `ListState::scroll_by` 的时间差分；cpui 的 scroll 有绝对 `offset`，可以直接插值，
不需要往返探测。状态：

```rust
pub(crate) struct ScrollJump {
    from: f32,
    target: f32,
    block: usize,
    started: std::time::Instant,
    last_written: f32,
    settle_frames: u8,
}
```

`App` 新增 `scroll_jump: Option<ScrollJump>`。点击目录时：

1. `block = outline_blocks[index]`（标题所在顶层块）；
2. `target = plan.tops[block]`（块顶的内容坐标；与现有「标题顶对齐页首留白线」口径一致）；
3. `from = 当前 scroll offset`；`started = Instant::now()`；写入 `App.scroll_jump`。

每帧在 scroll 声明后：

```text
offset = ui.scroll_offset(&scroll)
if jump:
  if reduce_motion || ui.theme().motion == 0:
      set_scroll_offset(target); clear; sync_active
  else if 已经写过一帧 && (offset - last_written).abs() > 24:
      // 用户滚轮/拖动/滚动条：立即让位
      clear; sync_active
  else:
      t = (now - started) / 320ms
      next = from + (target - from) * ease_out_cubic(t)
      set_scroll_offset(next); last_written = next
      request_repaint
      if t >= 1:
          // 收尾：目标块已渲染则按实测 rect 校正一次（最多 3 帧）
          if let Some(rect_y) = map.jump_rendered.then_some(map.jump):
              corrected = (offset + (rect_y - page.top)).max(0.)
              if (corrected - target).abs() > 0.5:
                  target = corrected; started = now; continue
          clear; sync_active
```

- 动画期间 `request_repaint()` 保证连续帧；结束即停，不常驻重绘。
- 打断容差 24px 是首帧后的判定，避免首帧 `last_written` 尚未建立时误判。
- 目标块在窗口化下可能是估计位置；动画结束后若块已渲染，用实测 `rect.y` 校正；
  未渲染则接受估计（现有行为一致），下一次滚动进入窗口后目录跟随会自然纠正高亮。
- `ScrollJump` 只在点击目录/脚注跳转时创建；普通滚动不创建。

### D2 目录跟随

统一函数：

```rust
pub(crate) fn sync_active_block(app: &mut App, block: usize) {
    // outline_blocks 是每个标题对应的顶层块索引（升序）。
    let active = app.outline_blocks.iter().rposition(|b| *b <= block);
    if active != app.outline_active {
        app.outline_active = active;
        app.outline_reveal = true;   // 面板下一帧把当前项滚进视口
    }
}
```

- 原文预览：用 `outline_tops`（标题块的内容 y）+ 当前 offset + 48 阈值求当前块，再调用
  `sync_active_block`（替代现有 `sync_active` 的 index 查找）。
- 译文块流：用窗口化当前段起点（`plan.start` 或首个可见块）→ 直接作为当前块；
  不再在译文分支清空 `outline_target`。
- 目录面板：渲染条目时收集当前 active 行的 `Response`；若 `app.outline_reveal` 为真，
  调用 `ui.scroll_into_view(&response)` 并清标记。只在 active 变化时做，避免每帧抢滚动。
- 目录面板自身的滚动保持用户可操作；新 active 到来时滚到当前项即可。

### D3 分栏同步

不新增线程；在每帧界面声明完成后处理。

数据：

```rust
pub(crate) struct ScrollSyncAnchor {
    editor: Option<f64>,
    right: Option<f64>,
}
```

读取：

- 编辑器：`ui.scroll_metrics(&editor_response)` 的 `progress()`（textarea 支持作为 area）。
- 右栏：原文与译文都使用 W1/W3 的滚动容器 `Response`，`scroll_metrics` 的 `progress()`。
- 没有可滚内容（内容不满屏）→ `None`；任一侧 `None` 时不做同步。

决策（纯函数，单测覆盖）：

```text
editor_moved = |editor - anchor.editor| > EPS
right_moved  = |right - anchor.right| > EPS
if editor_moved:  写右侧 = editor progress；anchor.editor = editor；anchor.right = 写入值
else if right_moved: 写编辑器 = right progress；anchor.right = right；anchor.editor = 写入值
else: 更新锚点
```

- 两侧同动时编辑器优先（右栏常因窗口变化重排，不应反向拖编辑器）。
- EPS = 0.002（内容进度比例，原版口径）。
- 写入：`set_scroll_offset(editor, progress × editor_max_offset)`；
  `set_scroll_offset(right, progress × right_max_offset)`。
- 同步只在 `Layout::Split && config.scroll_sync_enabled()` 且没有 `scroll_jump` 动画时生效；
  动画期间不抢滚动。
- 切布局/切文档时清空锚点，避免拿旧进度写新内容。

## 数据与接口

- `App.scroll_jump: Option<ScrollJump>`、`App.scroll_sync_anchor: ScrollSyncAnchor`、
  `App.outline_reveal: bool`。
- 纯逻辑模块 `workspace/scroll_motion.rs`：`ease_out_cubic`、`jump_offset(from,target,elapsed)`
  （返回下一 offset 与是否结束/打断）、`sync_step(...)`；单测从原版语义重写为 offset 模型。
- `OutlineMap` 继续提供 `tops` / `jump` / `jump_rendered`；译文块流提供同名字段（见 02）。

## 验收

- A4：长目录点击 320ms 平滑落位；中途滚轮打断；`reduce_motion` 同帧落位。
- A5：原文/译文滚动时高亮跟随；长目录当前项入视口；面板开关/左右切换后不跳。
- A6：分栏同步双向跟手、无回弹；关闭开关互不影响。
- 单测：插值端点、单调性、时长固定（近/远距离帧数相同）、打断判定、同步锚点吸收。
- 离屏：`cpui-test` 以 `Setup::motion(true)` + `settle()` 验证跳转结束位置；
  `scroll_at` 后验证另一侧 progress 接近（同步）。

## 风险

| 风险 | 缓解 |
|---|---|
| 窗口化下目标 offset 是估计值 | 动画结束实测校正；A4 用长文档覆盖未渲染块跳转 |
| 用户滚动打断误判 | 首帧后判定 + 24px 容差；用 harness 模拟滚轮打断 |
| 同步与跳转互相抢 | 动画期间禁用同步；同步写入不触发 `scroll_jump` |
| 目录 `scroll_into_view` 每帧抢滚动 | 只在 active 变化时置标记、消费一次 |
| `scroll_metrics` 是上一帧 layout | 同步写入本帧、锚点吸收下一帧；单测 + 实机确认无抖动 |
