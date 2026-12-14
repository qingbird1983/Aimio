# 界面图标标准

- 状态：现行（2026-12-13）
- 何时读：新增或修改任何 SVG 图标、图标按钮、工具栏、悬停高亮之前；视觉类验收前
- 关联：[visual-baseline](visual-baseline.md) · [standards/10](../standards/10-ui-delivery.md) · Winc（只参考参数与口径，不搬代码）

## 1. 尺寸只有三档

| token | px | 用途 |
|---|---|---|
| `tokens::ICON_SM` | 12 | chevron、面包屑分隔、行内指示 |
| `tokens::ICON_MD` | 16 | 图标按钮、菜单、树 / 导航行 |
| `tokens::ICON_LG` | 20 | 空态、设置卡片、引导图 |

- 新增图标只能取这三档，调用处禁止写 10 / 14 / 18 / 22 之类的字面值。
- 图标按钮内部的图标不单独设尺寸：`icon_button` 的 small 档由 cpui 按 `font_size_sm + 2`
  计算（当前 14，随字号设置缩放）；三档用于内容图标与自绘图标。
- 唯一例外：窗口控制（最小化 / 最大化 / 关闭）图标 14，盒 44×48——Windows 系统约定，
  不参与统一，也不算进三档。

## 2. 颜色：默认浅灰

| 状态 | 颜色 |
|---|---|
| 默认 | `theme.muted_foreground`（浅灰） |
| 悬停 / 选中 / 当前项 | `theme.foreground`（深一档） |
| 品牌 / 链接 / 状态 | `theme.accent`；危险用 `theme.danger` |

- 图标与文字同组时：**文字用前景色，图标用浅灰**；悬停一起加深。
- 文件、目录、导航、菜单图标一律浅灰，不再用 accent 给文件图标上色。
- 主按钮（primary）/ 危险按钮的图标用对应前景色（白），不套浅灰规则。

## 3. 按钮盒：两档，窗口控制例外

| 入口 | 盒 | 位置 |
|---|---|---|
| `components::toolbar_button` | 32×32（medium） | 文档 / 宫格 / 设置顶栏、侧栏头部 |
| `components::icon_button` | 24×24（small） | 列表行尾、面板头部、查找条、密集工具条 |
| `components::sidebar_toggle_button` | 32×32（自绘） | 窗口左上侧栏开关：圆角框 + 竖线 + 方向三角；展开 ◀ / 收起 ▶，框与竖线固定 |
| 窗口控制 | 44×48 | 最小化 / 最大化 / 关闭，自带整块悬停高亮 |

- 圆角：悬停气泡为**圆形**——组件用盒宽一半的圆角（24→12、32→16）+ `overflow_hidden`
  裁出；按钮本体没有圆角参数。设置页、功能卡片与顶栏共用同一入口，不许在调用处另画。
- `sidebar_toggle_button` 是唯一自绘图标按钮：cpui 的两个侧栏图标字形不对称，切换会位移约 1px；
  自绘用同一个中心（框 14×14、竖线左 1/3、三角 ±2.5），两种状态只换三角方向。
- 同排图标按钮间距 4（顶栏）或 2（密集行）。
- 悬停高亮铺满整个按钮盒（裁成圆气泡）；不允许只有图标变色、或同排按钮高亮框大小不一。
- 布局分段（源码 / 分栏 / 预览）用 `segmented` 的 medium 档，与相邻 32 按钮等高。
- 按钮图标随档位：medium 15、small 13（= 字号 + 2），不单独设尺寸。

## 4. 唯一入口

- 主工具条（顶栏 / 侧栏头部）：`crate::components::toolbar_button`（ghost、medium、icon-only）。
- 行内与列表行尾：`crate::components::icon_button`（ghost、small、icon-only）。
- 同排的纯图标（不是按钮）用 `ui.icon(icon).size(ICON_*)`；树 / 导航行用 `entry_row` 的图标槽。
- 禁止在调用处再写 `.small()` 或自定尺寸来“凑齐”：要新档位先改本表与 `tokens`。

## 5. 检查清单

- [ ] 内容图标尺寸 ∈ {12, 16, 20}；按钮图标随档位（medium 15 / small 13），没有手写尺寸
- [ ] 默认浅灰，悬停 / 选中变前景；没有为图标单独用 accent
- [ ] 主工具条是 `toolbar_button`（32），行内 / 行尾是 `icon_button`（24）
- [ ] 分段控件 medium，与相邻按钮等高（32）
- [ ] 深色主题下同样成立（`muted_foreground` → `foreground`）
