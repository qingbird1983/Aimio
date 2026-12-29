# 界面图标标准

- 状态：现行（2026-12-18，Q-161 P3 后菜单自研）
- 何时读：新增或修改任何 SVG 图标、图标按钮、工具栏、悬停高亮之前；视觉类验收前
- 关联：[visual-baseline](visual-baseline.md) · [component-standards](component-standards.md) · [layout-standards](layout-standards.md) · [standards/10](../standards/10-ui-delivery.md) · Winc（只参考参数与口径，不搬代码）

## 1. 尺寸只有三档

| token | px | 用途 |
|---|---|---|
| `tokens::ICON_SM` | 12 | chevron、面包屑分隔、行内指示 |
| `tokens::ICON_MD` | 16 | 图标按钮、菜单、内容图标 |
| 提供商 logo（`ui::provider_logo`） | 16 / 22 / 24 / 32 | 翻译页下拉 / 添加服务 / 服务卡 / 编辑器标题（品牌标识不算图标档位） |

- 内容图标只能取 `ICON_SM` / `ICON_MD` 两档，调用处禁止写 10 / 14 / 18 / 22 之类的字面值（按钮、导航等内置档位由组件按字号计算）。
- 线条粗细：≤20px 的界面图标描边上限 1.25px（对齐 Winc / Plinth 的 1.22~1.25 观感），更大图标按 24 网格
  比例；由应用层 `ui::icons::paint` 自绘保证（P2 起不再改 cpui `icon.rs`）。官方控件内部图标（常规文字按钮、
  菜单项等）保持官方默认线宽（18px 外框 1.5），菜单项待 P3 应用层菜单替换后回到 1.25。
- 图标按钮内部的图标不单独设尺寸：`icon_button` 图标外框 = 小字号 + 2（当前 13，随字号设置缩放），
  `toolbar_button` 外框 = 字号 + 5（当前 18）；由 `ui/buttons.rs` 自绘。
- 侧栏导航行（设置页左导航、主侧栏树行、底部设置 / 返回）图标外框随字号 = 字号 + 5（当前 18，
  cpui 24 网格字形可见墨迹约 13.5px、描边 1.25），观感对齐 Winc 导航图标（可见 12~15px），
  与 `tokens::nav_icon_slot` 同口径。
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
- 工作区彩色标识（Q-233，非线性图标例外）：标识色由配置持久化（添加工作区时随机生成低饱和彩色）；
  资料库工作区行前 8×8 圆点居中于 18px 图标槽；工作区详情首行 18×18 圆角方块（radius 4）+ 11px 白字首字母，
  行尾 `ChevronDown`（`ICON_SM` 12）提示可展开；工作区切换菜单项图标槽 8×8 圆点同色；
  颜色统一经 `tokens::workspace_color` 解析，徽标字用 `tokens::badge_ink`，不受默认浅灰规则约束。
- 工作区详情首行右侧工具区（Q-234）：刷新（自绘 Refresh，随 `motion::spin` 旋转）/ 折叠所有目录（`CollapseAll`）/
  三点菜单（`More` 自绘三圆点）三枚 `icon_button`（24 盒、图标 13 小档、间距 2），右对齐在行内右侧；
  图标随首行悬停同变前景色，点击按钮不触发行激活。

## 3. 按钮盒：两档，窗口控制例外

| 入口 | 盒 | 位置 |
|---|---|---|
| `components::toolbar_button`（实现 `ui/buttons.rs`） | 32×32（medium） | 文档 / 宫格 / 设置顶栏、侧栏头部、目录面板头部（收起 / 左右切换 / 开目录） |
| `components::icon_button`（实现 `ui/buttons.rs`） | 24×24（small） | 列表行尾、面板头部、查找条、密集工具条 |
| `buttons::pill_button` | 高 24 胶囊（代码块规格） | 代码块标题栏：折行 / 复制胶囊（自绘底色、图标、文字） |
| `components::sidebar_toggle_button`（实现 `ui/buttons.rs`） | 32×32（自绘图标） | 窗口左上侧栏开关：圆角框 + 竖线 + 方向三角（按 18px 外框档绘制，墨迹约 13.5px）；展开 ◀ / 收起 ▶，框与竖线固定 |
| 窗口控制 | 44×48 | 最小化 / 最大化 / 关闭，自带整块悬停高亮 |

- 圆角：悬停气泡为**圆形**——`icon_button`/`toolbar_button`/`sidebar_toggle_button` 为自研 canvas 按钮，
  直接用盒宽一半的圆角画气泡；设置页、功能卡片与顶栏共用同一入口，不许在调用处另画。
- 自研图标按钮契约（`ui/buttons.rs`）：`Role::Button` + tooltip 作 aria 名称与提示（`ui.tooltip`）、Tab 聚焦、
  Enter/Space 激活、焦点环、hover 浅灰气泡（前景 6%）/ 按下 10%、图标默认 `muted_foreground` 交互时 `foreground`。
- `sidebar_toggle_button` 是按钮族里唯一专门自绘字形的按钮：cpui 的两个侧栏图标字形不对称，切换会位移约 1px；
  自绘用同一个中心，坐标按 cpui 的 24 网格（框 18 格、描边 2、竖线 x=9、三角 4×8 格），
  按 18px 外框档绘制（墨迹约 13.5px，与 `toolbar_button` 一致），**不按按钮盒画满**；
  两种状态只换三角方向。
- 同排图标按钮间距 4（顶栏）或 2（密集行）。
- 「更多」三点由自研按钮直接自绘（24/13 与 32/18 两档）：官方 `More` 按 24 网格画半径 1.5 的点，
  缩到 13px 后半径不足 1px，几乎看不见。按按钮尺寸画实心圆点（间距 7/24、半径下限 1.1），
  悬停从浅灰加深到前景；调用处仍写 `IconName::More`。
- 悬停高亮铺满整个按钮盒（裁成圆气泡）；不允许只有图标变色、或同排按钮高亮框大小不一。
- 布局分段（源码 / 分栏 / 预览）用 `segmented` 的 medium 档，与相邻 32 按钮等高。
- 按钮图标随档位：主工具条 medium 外框 18（字号 + 5，可见约 14~15px）、small 13（= 字号 + 2），不单独设尺寸。

### 3.1 三大块（顶栏 / 侧栏 / 菜单面板）

| 区块 | 入口 | 图标尺寸 | 明暗规则 |
|---|---|---|---|
| 顶栏 | `toolbar_button`（32 按钮 / 「更多」三点自绘） | 外框 18（字号 + 5）、描边 1.25 | 默认 `muted_foreground`，悬停 `foreground` |
| 侧栏 | 自研树行 / `nav_row`（设置导航/返回/底部入口） | 外框 18（字号 + 5）、与文字间隔 4、描边 1.25 | 默认 `muted_foreground`，悬停 / 当前 / 选中 `foreground` |
| 菜单面板 | 自研 `ui/menu_system.rs` + `ui/menu_row.rs`（右键菜单、卡片三点菜单、顶栏「更多」、下拉选择等） | 外框 18（字号 + 5）、描边 1.25 | 图标默认 `muted_foreground`，悬停 / 聚焦 / 选中（checked、`icon_lit`）`foreground`；文字保持前景色；危险项文字与图标用 `danger`；勾选标记 `accent` |
| 目录面板头部 | `toolbar_button`（收起 / 左右切换 / 开目录，32 按钮） | 外框 18（字号 + 5）、描边 1.25 | 默认 `muted_foreground`，悬停 `foreground`（Q-195） |

- 菜单面板里的自绘例外：`more_menu` 的「文档页宽」标题行图标用 `muted_foreground`；供应商下拉的品牌 logo
  按品牌尺寸规则（16），不属于线性图标。
- 菜单项图标统一走 `ui/menu_row.rs`（`icons::paint` 1.25 笔画）与本节标准；不再依赖 cpui 本地 `ui/menu.rs` 补丁（已恢复上游）。
- 常规文字按钮（取消/保存/更新/连接测试等）直接 `ui.button(...)` 官方默认外观，不另设图标尺寸/颜色。

## 4. 唯一入口

- 主工具条（顶栏 / 侧栏头部）：`crate::ui::components::toolbar_button`（`ui/buttons.rs` 自研，32）。
- 行内与列表行尾：`crate::ui::components::icon_button`（`ui/buttons.rs` 自研，24）。
- 同排的纯图标（不是按钮）用 `crate::ui::icons::icon(ui, icon, ICON_*, color)`（自绘）；树 / 导航行图标外框随字号
  （字号 + 5，当前 18），在 canvas 内用 `crate::ui::icons::paint(p, icon, rect, color, scale)`。
- 代码块标题栏胶囊：`crate::ui::buttons::pill_button`（自绘）；语言胶囊 `language_pill` 仍为 row/text 容器。
- 菜单面板项：自研 `ui/menu_system.rs` + `ui/menu_row.rs`（右键菜单、三点菜单、顶栏「更多」、下拉选择），
  图标走 `icons::paint` 1.25 笔画；不再依赖 cpui 本地 `ui/menu.rs` 补丁（已恢复上游）。
- 禁止在调用处再写 `.small()` 或自定尺寸来“凑齐”：要新档位先改本表与 `tokens`。

## 5. 检查清单

- [ ] 内容图标尺寸 ∈ {12, 16}；顶栏 / 侧栏 / 自研菜单面板外框 18、描边 1.25，没有手写尺寸
- [ ] 默认浅灰，悬停 / 选中变前景；没有为图标单独用 accent（勾选标记除外）
- [ ] 主工具条是 `toolbar_button`（32），行内 / 行尾是 `icon_button`（24）
- [ ] 分段控件 medium，与相邻按钮等高（32）
- [ ] 深色主题下同样成立（`muted_foreground` → `foreground`）
