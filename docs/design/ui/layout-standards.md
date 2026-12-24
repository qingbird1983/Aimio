# UI 布局标准（边距 / 滚动条安全距离）

- 状态：生效（2026-12-14）
- 何时读：新增或改动任何**滚动容器**、对话框内容、列表页边距时；调 UI 对齐前先按本表取值。

## 1. 滚动条规格（cpui 现状，`crates/cpui/src/ui/scroll.rs`）

| 项 | 值 | 常量 |
|---|---|---|
| 条宽（常态） | 6 | `BAR` |
| 条宽（悬停） | 10 | `BAR_WIDE` |
| 条距滚动容器边缘 | 2 | `BAR_INSET` |
| 官方预留槽（`scrollbar_gutter()`） | 14 | `GUTTER` |
| 本仓对话框内滚动条距面板边框 | **6** | 面板内边距 20 被容器负外边距吃掉 16，剩 4 + inset 2 |

“距面板边框 6”是当前布局的定值：滚动条画在滚动容器右缘，容器被对话框面板的 20px
内边距包住，本仓用 −16 的负外边距把容器拉到极限，滚动条最终落在距边 6 处。
cpui 升级后此值可能变，**变了就按 §2 公式重算**并在本表更新。

## 2. 内容页边距（内容到面板/容器边框）标准

```
内容边距 ≥ 滚动条右边距 + 条最宽 + 安全距离
```

代入现状（6 + 10）：

| 档 | 公式 | 内容边距 |
|---|---|---|
| 全局最小（紧） | 6 + 10 + 2 | **18** |
| 推荐下限 | 6 + 10 + 6 | **22** |
| 推荐上限 / 常规 | 6 + 10 + 8 | **24** |

- 全局最小值 **18**；条件允许时用 **22–24**（呼吸更足，悬停也更稳）。
- 未出现滚动条的容器也按同一档取值，避免出现/收起滚动条时内容跳动。
- 不套 `scrollbar_gutter()` 的容器按本公式；若开启官方槽（14），内容边距再额外加 4。

## 3. 适用范围与例外

| 区域 | 现值 | 结论 |
|---|---|---|
| 设置 › 模型 › 编辑模型商 | 24 | 达标（§2 推荐档） |
| 设置页外层内容 | 24 | 达标 |
| 侧栏文件树 | 8 | **未达标**（滚动条会压树行），记入 Q-108 待统一 |
| 对话框面板自身内边距 | 20 | 不参与本公式（它在外侧） |

## 4. 落地写法

- 滚动容器只做上下限位（`max_h`）；不套小容器滚动，长内容随面板滚动。
- 左右边距由内容列自己给（`pl` / `pr`），滚动条 overlay 在外侧。
- 固定上楣 / 页脚时，它们与内容列使用同一左右边距，保证垂直对齐。

## 5. 全局焦点环与输入框标准（2026-12-24 ADR-0022 / Q-202 / Q-203）

- **全局焦点环统一**：所有可聚焦控件（原生按钮/开关/分段/下拉/滑块/复选/对话框按钮、原生原子件组合的自定义组件、
  自研 canvas 组件）键盘焦点一律显示 **1px `theme.accent` 蓝色发丝线**，圆角跟随控件；自定义没有焦点环的必须补上
  （`canvas().focusable()` 或容器 `focus_within`）。实现：`Theme::focus_ring_width = 1.0` + `ring = accent`
  （cpui 快照最小补丁见 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`，上游候选）。禁止 3px 粗环与页面手写
  `Style::ring`（守卫 `structure_guard::manual_focus_rings_are_forbidden`）。
- 指针点击不显示键盘焦点环（cpui `focus_visible` 语义）；输入框聚焦时保留 1px accent 边框（点击或键盘均可见），
  与发丝线环同色同宽。
- **输入框**一律经 `crates/aimio-app/src/ui/input.rs` 的 `TextField`（复合输入框用 `frame` +
  `TextField::frameless`）：圆角 `theme.radius`、高 `theme.control_height`、左右内边距 8、底色
  `surface`、常态 1px `border`、悬停 1px `border_strong`、聚焦 `focus_within` 转 1px `accent`。
  内层输入必须 `unframed()`；禁止页面直接调用 `ui.text_input` / `ui.textarea`，守卫
  `tests/structure_guard.rs::raw_text_inputs_go_through_design_system` 卡住回潮。
  cpui 0.4.3 的 `text_input` 没有 `focus_ring(false)` 开关（旧 Q-108 记录已失效），统一组件是唯一正解。
- 裸态判定：界面出现 3px 粗焦点环 = 直接用了原生控件（裸态）；组件选型与统一属性/动作/状态见
  [component-standards](component-standards.md)。
- 运行态验证：`tests/input_focus_style.rs` 断言输入框外壳外 2px 无蓝色、外壳内 1px 是 accent 发丝线；
  原生按钮与自定义导航行键盘焦点均为 1px accent 环（环外 2px 无蓝色）。
- 光标每 **0.5s** 闪烁；有输入时重置为可见。编辑器正文用 `unframed()`，本就没有边框，光标同样闪烁。
