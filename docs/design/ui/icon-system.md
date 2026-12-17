# 界面图标标准

- 状态：现行（2026-12-13）
- 何时读：新增或修改任何 SVG 图标、图标按钮、工具栏、悬停高亮之前；视觉类验收前
- 关联：[visual-baseline](visual-baseline.md) · [standards/10](../standards/10-ui-delivery.md) · Winc（只参考参数与口径，不搬代码）

## 1. 尺寸只有三档

| token | px | 用途 |
|---|---|---|
| `tokens::ICON_SM` | 12 | chevron、面包屑分隔、行内指示 |
| `tokens::ICON_MD` | 16 | 图标按钮、菜单、内容图标 |
| 提供商 logo（`ui::provider_logo`） | 16 / 22 / 24 / 32 | 翻译页下拉 / 添加服务 / 服务卡 / 编辑器标题（品牌标识不算图标档位） |

- 新增图标只能取这两档，调用处禁止写 10 / 14 / 18 / 22 之类的字面值。
- 线条粗细：≤20px 的界面图标描边上限 1.25px（对齐 Winc / Plinth 的 1.22~1.25 观感；cpui 本地
  `icon.rs` 补丁，更大图标按比例），自绘侧栏开关同为 1.25；18px 外框放大不会把线条变粗。
- 图标按钮内部的图标不单独设尺寸：`icon_button` 的 small 档由 cpui 按 `font_size_sm + 2`
  计算（当前 14，随字号设置缩放）；三档用于内容图标与自绘图标。
- 侧栏导航行（设置页左导航、主侧栏树行、底部设置 / 返回）图标外框随字号 = 字号 + 5（当前 18，
  cpui 24 网格字形可见墨迹约 13.5px、描边 1.5），观感对齐 Winc 导航图标（可见 12~15px），
  与 cpui `sidebar_item` 本地补丁同口径（`tokens::nav_icon_slot`）。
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
| `components::sidebar_toggle_button` | 32×32（自绘图标） | 窗口左上侧栏开关：圆角框 + 竖线 + 方向三角（按 18px 外框档绘制，墨迹约 13.5px）；展开 ◀ / 收起 ▶，框与竖线固定 |
| 窗口控制 | 44×48 | 最小化 / 最大化 / 关闭，自带整块悬停高亮 |

- 圆角：悬停气泡为**圆形**——组件用盒宽一半的圆角（24→12、32→16）+ `overflow_hidden`
  裁出；按钮本体没有圆角参数。设置页、功能卡片与顶栏共用同一入口，不许在调用处另画。
- `sidebar_toggle_button` 是唯一自绘图标按钮：cpui 的两个侧栏图标字形不对称，切换会位移约 1px；
  自绘用同一个中心，坐标按 cpui 的 24 网格（框 18 格、描边 2、竖线 x=9、三角 4×8 格），
  按 18px 外框档绘制（墨迹约 13.5px，与 `toolbar_button` 一致），**不按按钮盒画满**；
  两种状态只换三角方向。
- 同排图标按钮间距 4（顶栏）或 2（密集行）。
- 「更多」三点由组件内部自绘（24/13 与 32/15 两档）：官方 `More` 按 24 网格画半径 1.5 的点，
  缩到 13~15px 后半径不足 1px，几乎看不见。图标位用透明 1×1 位图占住按钮盒，再按按钮尺寸
  画实心圆点（间距 7/24、半径下限 1.1），悬停从浅灰加深到前景；调用处仍写 `IconName::More`。
- 悬停高亮铺满整个按钮盒（裁成圆气泡）；不允许只有图标变色、或同排按钮高亮框大小不一。
- 布局分段（源码 / 分栏 / 预览）用 `segmented` 的 medium 档，与相邻 32 按钮等高。
- 按钮图标随档位：主工具条 medium 外框 18（字号 + 5，可见约 14~15px）、small 13（= 字号 + 2），不单独设尺寸。

### 3.1 三大块（顶栏 / 侧栏 / 菜单面板）

| 区块 | 入口 | 图标尺寸 | 明暗规则 |
|---|---|---|---|
| 顶栏 | `toolbar_button`（32 按钮 / 「更多」三点自绘） | 外框 18（字号 + 5）、描边 1.25 | 默认 `muted_foreground`，悬停 `foreground` |
| 侧栏 | 自研树行 / `nav_action_row` / cpui `sidebar_item` 本地补丁 | 外框 18（字号 + 5）、与文字间隔 4、描边 1.25 | 默认 `muted_foreground`，悬停 / 当前 / 选中 `foreground` |
| 菜单面板 | cpui `menu_item`（右键菜单、卡片三点菜单、顶栏「更多」等，统一 `context_menu` / `dropdown_menu`） | 外框 18（字号 + 5）、描边 1.25 | 图标默认 `muted_foreground`，悬停 / 聚焦 / 子菜单展开 / 选中（checked、toggled、`icon_lit`）`foreground`；文字保持前景色；危险项文字与图标用 `danger`；勾选标记 `accent` |

- 菜单面板里的自绘例外：`more_menu` 的「文档页宽」标题行图标用 `muted_foreground`；供应商下拉的品牌 logo
  按品牌尺寸规则（16），不属于线性图标。
- 菜单项图标颜色与尺寸由 cpui 本地 `ui/menu.rs` / `ui/icon.rs` 补丁统一；本仓只需按 `menu_item` 声明。

## 4. 唯一入口

- 主工具条（顶栏 / 侧栏头部）：`crate::components::toolbar_button`（ghost、medium、icon-only）。
- 行内与列表行尾：`crate::components::icon_button`（ghost、small、icon-only）。
- 同排的纯图标（不是按钮）用 `ui.icon(icon).size(ICON_*)`；树 / 导航行图标外框随字号（字号 + 5，当前 18）。
- 菜单面板项：cpui `ui.menu_item(...).icon(...)`（右键菜单与三点菜单共用 `shell/menu` / `sidebar_row`）。
- 禁止在调用处再写 `.small()` 或自定尺寸来“凑齐”：要新档位先改本表与 `tokens`。

## 5. 检查清单

- [ ] 内容图标尺寸 ∈ {12, 16}；顶栏 / 侧栏 / 菜单面板外框 18、描边 1.25，没有手写尺寸
- [ ] 默认浅灰，悬停 / 选中变前景；没有为图标单独用 accent（勾选标记除外）
- [ ] 主工具条是 `toolbar_button`（32），行内 / 行尾是 `icon_button`（24）
- [ ] 分段控件 medium，与相邻按钮等高（32）
- [ ] 深色主题下同样成立（`muted_foreground` → `foreground`）
