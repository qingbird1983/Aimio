# UI 组件与状态归一化标准（活文档）

- 状态：生效（2026-12-24，所有者定调；细则可随组件评估补全）
- 何时读：新增/改造任何可见控件、弹层、设置行、按钮、表单、列表或状态反馈之前；评审 UI 改动时。
- 关联：[ADR-0022](../adr/ADR-0022-ui-component-ladder-and-focus-ring.md) · [layout-standards](layout-standards.md) ·
  [visual-baseline](visual-baseline.md) · [typography](typography.md) · [icon-system](icon-system.md) ·
  [editing-flow-checklist](editing-flow-checklist.md) · [调研 34](../research/34-ui-audit-settings-editor-overlays.md)

## 1. 组件选型阶梯（唯一顺序）

1. **原生**：先用 cpui 原生组件（`ui.button` / `switch` / `segmented` / `select` / `slider` / `checkbox` / `dialog` /
   `menu_row` 等）。
2. **评估微调**：只用 theme、token、公开参数（尺寸/变体/aria/tooltip/布局）能否达到本项目标准？
   - 能达标 → **原生达标**，直接经 theme/参数使用，禁止在页面散落覆盖样式；
   - 不能（原生无入口或改不动）→ 进入第 3 步，判定为**自定义组件**。
3. **自定义组件（首选原生原子件组合）**：用原生容器/`Text`/`Icon`/`canvas`/`overlay`/`focus_within` 等原子件
   组合适配；保留原生焦点/键盘/读屏语义。
4. **自研组件**：原子件组合仍达不到要求（复杂自绘/虚拟化/自定义几何）→ 自研；**仍须**走统一属性/动作/状态
   与焦点环标准，不得自成一派。

**记录义务**：新增控件在下方「组件归属表」登记“档位 / owner / 公共入口 / 评估结论”；升级或替换时更新。
**现状缺口**：页面散落的原生控件（设置页开关/分段/下拉/滑块/复选/按钮、编辑页裸条按钮等）按此阶梯逐项评估，
在评估完成前保留现状，不把“未评估”当默认通过；评估与迁移由 Q-201/Q-203 后续轮次收敛。

## 2. 统一属性标准（唯一数值源）

| 属性 | 标准（来源） |
|---|---|
| 颜色 | 仅语义 token：`foreground` / `muted_foreground` / `surface` / `background` / `border` / `border_strong` / `accent` / `danger` / `success` / `warning`；禁 `Color::hex` 裸值（阅读区由 `document_theme` 单独负责） |
| 字号 | `theme.font_size`(13) / `font_size_sm` / `font_size_heading`；界面标题 20；详见 typography |
| 圆角 | 控件 `theme.radius`(8) / 小控件与行内码 `radius_sm`(4) / 弹层与卡片 `radius_lg`(12) / 设置卡片 16 / 弹层行 6 |
| 高度档 | `control_height_sm` 24 / `control_height` 32 / `control_height_lg` 40；列表行 `row_height` 30；图标按钮 24 / 32 |
| 间距 | `SPACE_1..4`（4/8/12/16）；弹层内边距 6~12；设置行内距 18/17 |
| 边框 | 常态 1px `border`；悬停 `border_strong`；聚焦 1px `accent`（输入框/框类） |
| 焦点环 | **全局 1px `accent` 蓝色发丝线**，圆角跟随控件；键盘焦点可见；指针焦点不显示（输入框聚焦边框常显）；禁止 3px 粗环/自定义环宽 |
| 滚动安全边距 | 按 [layout-standards](layout-standards.md) §2：最小 18 / 推荐 22–24；面板内滚动条距边框 6 |
| 截断 | 可截断文本保留完整信息通道：承载决策/校验/路径的截断必须 tooltip 或可展开（待补 helper 与守卫） |
| 图标 | 尺寸/颜色/按钮盒按 [icon-system](icon-system.md)；不照抄第三方图标尺寸 |

## 3. 统一动作标准（同动作同表现）

| 动作 | 标准 |
|---|---|
| 悬停 | 行/按钮：`foreground` 低透明浅底或 `border_strong`；弹层行用统一 row fill；禁用态不响应 |
| 按下 | 比悬停再深一档（各控件统一 `active` 强度），不位移不改变尺寸 |
| 聚焦 | 键盘焦点：1px accent 发丝线，圆角随容器；输入框聚焦：1px accent 边框 + 内层 `unframed()`；自定义控件必须有 focusable 语义与键盘激活 |
| 禁用 | `dimmed(theme, true)` 或统一低透明；键盘不可聚焦（除非只读复制语义）；tooltip 可解释原因 |
| 激活键 | 自绘按钮/行：Enter / Space；链接：Enter；菜单：方向键 + Enter + Esc；Tab 顺序跟随视觉顺序 |
| 关闭/回焦 | 弹层/对话框：Esc + 外点（模态按遮罩）→ 关闭并回焦触发控件/编辑器；提交失败保持打开并提示 |
| 遮蔽/遮罩 | 模态/弹层外点遮罩统一 `theme.scrim` 或透明遮罩，禁止穿透到下层控件；不得占正文流推内容 |
| 动效 | 走主题 motion / `reduce_motion` 直显；不新增过渡时长/曲线裸值 |
| 提示与名称 | 图标按钮/自绘控件提供 `aria_label` + tooltip；设置行控件至少具备可读名称；不重复冗长提示 |

## 4. 统一状态标准（每组件四态 + 交互态齐备）

- **基础四态**：空 / 加载（进行中占位或按钮 spinner，不撑高布局）/ 错误（`danger` 文案 + 修正路径）/ 禁用。
- **选择态**：选中/当前项用 `accent` 或统一 row fill；单选/多选/开关的“开”语义一致（`accent` 填充）。
- **展开态**：折叠/展开只旋转 chevron + 内容折叠；展开不改变同级其它项布局跳变。
- **暂态**：保存/脏标记/未保存确认/导出/翻译进行中的反馈必须明确，不用 toast 承担会改变布局的错误（校验留在字段旁）。
- **焦点可见性**：任何键盘可操作控件都必须能被 Tab 到且有可见焦点环；图标按钮/自绘行/菜单/列表不例外。

## 5. 组件归属表（滚动维护；新控件必须登记）

| 能力 | 档位 | 公共入口 / owner | 评估结论 / 备注 |
|---|---|---|---|
| 单行输入框 | 自定义组件（原生原子件组合） | `ui/input.rs::TextField`、`frame` | 原生 `text_input` 有 3px 环且无宽度开关；改为 `unframed()` + `focus_within` 1px accent 边框；结构守卫禁止裸用 |
| 图标按钮（常规/工具条） | 原生（原生达标评估中） | `ui/buttons.rs::icon_button` / `toolbar_button` | 当前委托 `ui.button`（复用原生焦点/读屏）；`More` 自绘；焦点环随全局标准 1px accent |
| 按钮（主/次/幽灵/危险） | 原生经 theme | 直接 `ui.button`（待收口到统一入口） | 需在 Q-201/后续评估 primary/outline/ghost/danger/small 与弹层按钮排是否全部经 theme 达标（G-04） |
| 开关/分段/下拉/滑块/复选 | 原生经 theme（评估中） | 直接 `ui.switch` / `segmented` / `select` / `slider` / `checkbox` | 焦点环已统一 1px accent；尺寸/状态/无障碍标签仍按 §2~§4 评估（G-02/G-06） |
| 弹层/浮层宿主 | 待定（Q-201） | 现有先例：`richtext/popup_list.rs`、`inline_edit.rs` 数学浮层、`shell/quick_open.rs`、`ui/menu_system.rs`、`ui.dialog` | 先定唯一宿主（G-01），再迁编辑辅助面板/查找条与自定义弹层 |
| 菜单/下拉面板 | 自研组件（原生原子件组合） | `ui/menu_system.rs`、`menu_panel.rs`、`menu_row.rs` | 自研视觉已验收；焦点环随全局标准 |
| 侧栏树行/导航行 | 自研组件（原生 canvas 原子件） | `ui/components.rs::nav_row`、`workspace/sidebar/*` | 自绘行；焦点环随全局标准（canvas `.focusable()`） |
| 设置页左导航/卡片行 | 自研组件（原生原子件组合） | `settings/mod.rs`、`ui/components.rs` | 行/卡片自绘；内部控件按上表评估 |
| 供应商带图下拉 | 自研组件（原生原子件组合） | `ui/provider_select.rs` | logo 组合；焦点环随全局标准 |
| 源码编辑器 | 自研组件 | `editor/view/*` | ADR-0011；光标/选区自绘；外部查找条待迁浮层 |
| 富编辑页覆盖层 | 自研组件（基座 + 原生原子件） | `richtext/*`、`md_base/*` | ADR-0017；辅助面板/查找条按 Q-201 迁统一浮层 |
| 对话框（设置/确认/未保存） | 原生经 theme | `ui.dialog` / `ui.alert_dialog` | 现有 `settings-models` 512 决策保留；G-05 定稿 |

## 6. 执行器与守卫（从源头堵死）

- `tests/structure_guard.rs::raw_text_inputs_go_through_design_system`：禁止页面直接调用 `ui.text_input` / `ui.textarea`。
- `tests/structure_guard.rs::manual_focus_rings_are_forbidden`：禁止页面手写 `Style::ring` 自定环宽/颜色。
- `tests/input_focus_style.rs`：输入框发丝线边框 + 原生按钮/自定义导航行键盘焦点均为 **1px accent** 环（像素断言）。
- `src/ui/tokens.rs` 单测：`app_theme` 亮暗 `focus_ring_width == 1.0` 且 `ring == accent`。
- 后续补：G-01 浮层宿主几何断言、G-03/G-04 控件尺寸/状态测试、截断 tooltip 守卫、`aria_label` 覆盖检查。
- 代码评审清单：新控件必须在 §5 登记并按阶梯给出理由；页面不得新增 3px 环/裸原生输入/私有色值/私有按钮样式；
  同属性/动作/状态查 §2~§4 唯一标准，不得各自为政。
