# UI 组件与状态归一化标准（活文档）

- 状态：生效（2026-12-24 所有者定调；2026-12-26 补锚定输入浮层宿主条目；细则可随组件评估补全）
- 何时读：新增/改造任何可见控件、弹层、设置行、按钮、表单、列表或状态反馈之前；评审 UI 改动时。
- 关联：[ADR-0022](../adr/ADR-0022-ui-component-ladder-and-focus-ring.md) · [motion-standards](motion-standards.md) ·
  [action-standards](action-standards.md) · [layout-standards](layout-standards.md) · [typography](typography.md) ·
  [icon-system](icon-system.md) · [visual-baseline](visual-baseline.md) ·
  [editing-flow-checklist](editing-flow-checklist.md) · [规范 12 交互优先](../standards/12-interaction-first.md) · [调研 34](../research/34-ui-audit-settings-editor-overlays.md)

## 0. UI 标准体系地图（唯一入口）

| 主题 | 权威文档 | 执行器 |
|---|---|---|
| 组件选型阶梯 / 统一属性·动作·状态 / 面板形态 / 颜色 / 悬停 | 本文件 | structure_guard 守卫 + 布局/像素测试 |
| 动效时长档 / 预设函数（展开折叠、面板、高亮、光标、平滑滚动、转场） | [motion-standards](motion-standards.md) | `ui/motion` + 守卫/单测 |
| 动作注册 / CLI 主功能命令 / 快捷键映射 | [action-standards](action-standards.md) | CLI 测试 + 快捷键/菜单同源 |
| 字号 / 字重 / 行距 / 列表行距 | [typography](typography.md) | 结构守卫（字重）+ 布局测试 |
| 页边距 / 滚动条安全距离 / 间距 / 对齐 | [layout-standards](layout-standards.md) | 布局测试 |
| 图标尺寸 / 颜色 / 按钮盒 | [icon-system](icon-system.md) | 布局/截图检查 |
| 阅读区排版与主题色 | [visual-baseline](visual-baseline.md) | 渲染测试 + 实机验收 |
| 交互响应优先级（用户动作优先 / 骨架先行 / 后台回填 / 长文档懒加载） | [规范 12](../standards/12-interaction-first.md) | 回归测试 + 动作帧/首屏实测 |

新标准只允许进入上述权威文档之一，禁止另起平行文档或在页面注释里“口头规定”。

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
| 截断 | 可截断文本保留完整信息通道：纯展示文本 `.truncate()` 后必须链式挂全文 `.tooltip(完整文本)`（既有结果提示可在其后覆盖）；交互覆盖层行（透明画布承接点击 + 兄弟文本）的全文 tooltip 挂真实命中响应 `ui.tooltip(&hit/&response, 完整文本)`，文本只截断——挂文本会被 cpui 登记为指针装饰、点击文本区失效。`tests/structure_guard.rs::truncated_text_keeps_full_tooltip` 守卫，覆盖层行文件见其 `OVERLAY_OWNERS`（Q-204-D） |
| 图标 | 尺寸/颜色/按钮盒按 [icon-system](icon-system.md)；不照抄第三方图标尺寸 |
| 下拉框 | 原生 `ui.select` 与自研图标/品牌下拉（`settings` 全部下拉）统一：**同页同组下拉统一宽**（`uniform_select_width` 按该页全部选项文本测量：原生按 cpui `ui.select` 框架、自研带图标另加图标/对勾空间，取最大需求且不低于 `SELECT_MIN_WIDTH` 160；不跨页硬套固定值，长模型名时原生模型下拉与自研模型商/免费源下拉一起加长）；高 `control_height`、内边距/间距同原生 Medium（12/8）、`surface` 底圆角 `theme.radius`；键盘焦点 1px accent 发丝环、展开态 1px accent 边框、悬停 `border_strong`；三角 10×6 / 1.5 笔画 `muted_foreground`、当前项对勾 10×8 / 1.5 笔画 `accent`（实现 `ui::components::{select_trigger, select_chevron, select_check, uniform_select_width}`） |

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

## 5. 面板形态标准（下拉 / 弹窗 / 侧滑 / 浮层 / 内嵌卡）

**统一约束**：所有面板都不得占用正文流推内容（编辑辅助面板见总表规则 5）；外点/Esc 关闭并回焦触发方；
`reduce_motion` 下无延迟；亮暗自动；不手写阴影/圆角/颜色；进出场走 [motion-standards](motion-standards.md)。

| 形态 | 规格 | 交互 / 关闭 | 动效 | 现有 owner / 状态 |
|---|---|---|---|---|
| 锚定浮层 / 下拉面板（菜单、选择列表、工具栏浮层、快速打开、数学浮层） | 菜单 / 下拉 / 右键 / 三点面板（`ui/menu_panel.rs` 共用）圆角 **`theme.radius`(8)**（与原生 cpui `menu_panel` 一致，不用 12）；其它大浮层（`quick_open` / 选区工具栏 / 行内数学 / 弹出列表）沿用 `theme.radius_lg`(12)。1px `border`、底色 `surface`、阴影 **`shadow(16, 4, theme.shadow)`**；内边距 4~8；锚定距目标 4px，下方不足自动翻上，四周留 4px；最大高 ≤ 视口 60%（列表）或内容自然高；宽 = 触发器宽 / 最小 160~220 / 最大不越窗；菜单行高 30、高亮 28、行间 0；列表行高 32；空态/加载态保持面板尺寸不跳 | 外点/Esc 关闭；方向键/Enter 选择（菜单）；关闭/选中后回焦触发方或编辑器；不穿透遮罩 | `panel` + 可选 `slot(progress, 4.0)`；列表滚动走原生；**高亮平滑游走**（原生 `indicator` 同款）按所有者 2026-12-24 决定暂缓，后续统一接（下拉/三点/右键面板一起） | `ui/menu_system.rs` + `menu_panel.rs`（shadow 16,4）、`richtext/popup_list.rs`、`inline_edit.rs` 数学浮层、`shell/quick_open.rs`（已接 `panel`）、`selection_toolbar.rs`（已统一 16,4）；**Q-201 统一宿主后全部接 `panel`** |
| **锚定输入浮层**（编辑辅助：链接编辑 / Callout 预设下拉 / 代码语言 / 查找替换；查找条贴编辑区右上角 `show_top_end`） | 唯一宿主 `ui/anchor_overlay.rs`：锚点下方优先、距目标 4px，下方不足翻上；左右与上下 clamp 窗口内、四周留 4px；宽按面板约束不越窗，高自然高或 ≤ 视口 60%；`surface` 底、1px `border`、`theme.radius_lg`、`shadow(16, 4, theme.shadow)`，内边距 6~12；亮暗随主题；下拉列表类沿锚点左缘对齐（`show_aligned`），输入卡片居中；查找条右缘对齐编辑区右缘、顶边贴编辑区顶边（`show_top_end`，`Align::End`） | 全屏透明遮罩接住外点 → 取消关闭、回焦编辑器、**外点不穿透正文**；Esc 取消关闭回焦；提交/选中成功一步撤销并关闭，失败保持打开并现有提示；焦点在面板内可达（1px accent 环）；**不占正文流、不改正文块顶坐标与滚动偏移**；Callout 为 5 项带图标/勾选的预设下拉（复用菜单行，↑↓/Home/End/Enter/Space 操作，点选即应用，保留原标题）；查找条收起查询行/展开替换同一行，无结果显示计数 0 | 入场 `panel` 淡入（`opacity`）；关闭即清状态；`reduce_motion`/`theme.motion == 0` 直显；透明遮罩不改观感 | **Q-201-A / Q-201-B 已验收（2026-12-26）**（链接 / Callout 预设下拉 / 代码语言 / 富编辑与源码查找替换）；窄窗固定宽上限见 `find_bar_width` 注记；菜单/下拉/右键/模态不迁（留 Q-204） |
| 模态弹窗（确认/未保存/设置编辑/添加服务） | 原生 `ui.dialog` / `ui.alert_dialog`：默认宽 512、面板内边距 20、圆角 12、1px 边框、`surface`；标题/上楣与页脚固定，内容区滚动 `max_h = window_h − 220`（最小 240）；内容左右视觉 24（`pl4/pr20` 含面板 20）；滚动条距面板边 6；页脚右对齐 gap 8（ghost 取消 + primary 保存/危险确认）；`settings-models.md` §5 的 512 宽决策保留 | 遮罩 `theme.scrim`；Esc/点遮罩/取消关闭（alert 按 cpui 语义）；提交/取消后回焦并丢弃草稿；P-012：`dialog_dismissed` 在声明后同帧查 | cpui 内建 `float_shown`（`theme.motion`）；自定义模态用 `panel` + 遮罩淡入 | `core` via cpui `ui.dialog` + `settings_editor.rs` / `settings_provider.rs` / `prompts.rs` / `document.rs`；T3 GUI-only |
| 侧滑面板 / 抽屉（侧栏变体、详情/设置大面板，新组件） | 贴窗口左/右缘，宽 `clamp(320, 窗口宽×0.32, 420)`，高满（顶栏下）；底色 `surface`、靠内容侧 1px `border`、`shadow(16,4,theme.shadow)`；上楣/页脚固定 + 内容滚动；标题 17 + 关闭图标 24 | 外点/Esc 关闭回焦；焦点限制在面板内；遮罩 `scrim` 低透明或无遮罩但可外点 | `panel` + `dx = slot(progress, width)`（左滑/右滑） | **Q-204-K 评估（2026-12-27）：当前无使用场景（src 无调用、官方 `ui.sheet` 路径已顺延），不建统一组件；保留本规格，未来有场景再立项** |
| 内嵌卡片 / 设置行卡（非浮层） | 设置卡圆角 16、1px `border`、底色 `surface/background`、行内距 18/17、行最小高 62、行间 1px `border` 分隔；列表行卡（服务卡）最小高 62、圆角 16、左右 16、gap 8；面包屑/普通内容卡圆角 8~12 | 无遮罩；整行/按钮各自命中；键盘 Tab 顺序按视觉顺序 | 无进入动画（内容常驻）；状态变化用 `hover` 反馈 | `settings/mod.rs`、`settings_provider.rs`、`gallery` 卡片按 gallery-cards |
| Toast / 轻提示（非模态） | `ui.toast` 或应用 toast：单行/两行短文案，圆角 8、`tooltip` 底色或 surface+border，最大宽 480，底部/顶部安全边距 16；不拦截指针；同屏同类最多 1 条（合并/替换） | 自动消失（按 cpui toast 时长）；可被新提示替换；不抢焦点 | `quick` 淡入淡出 | cpui toast / 应用 `app.message` 状态提示（需 Q-201 统一，避免另造裸提示） |

## 6. 颜色使用标准

| 用途 | 颜色 token / 规则 |
|---|---|
| 页面/卡片/弹层底 | `background`（窗口底）、`surface`（卡片/输入框/弹层/菜单）；`muted` 用于悬停/禁用底，不用于大面积主背景 |
| 文字 | 正文/标题/标签/控件 `foreground`；说明/占位/状态辅助 `muted_foreground`；标题靠字号/字重分层不另加色；危险 `danger`；链接/品牌文字 `accent` |
| 强调色 `accent` | **只用于**：主按钮（primary）底、焦点环（1px）、输入框聚焦边框、当前/选中态图标与勾选、链接/可点高亮、进度/加载指示；**禁止**用于普通文件/目录图标、装饰性背景大面积铺色、正文段落文字（链接除外）；需要低强度强调时用 `accent` 低透明叠底（≤12%）或 `selection` |
| 交互填充 | 行悬停/选中用 `row_fills` / `nav_fill`（§7）；图标按钮气泡 `foreground` 低透明（6%/10%）；按钮 primary/hover/active 用 theme 派生色；不手写 alpha 字面值 |
| 危险 / 成功 / 警告 | `danger` 仅破坏性动作/错误提示/校验失败；`success` 仅成功确认；`warning` 仅警示；禁止混用或当装饰色 |
| 边框 / 分隔线 | `border`（常态 1px）、`border_strong`（悬停/输入框 hover）、`header/separator` 用 `border`；不引入额外灰阶 hex |
| 装饰色（文档内容） | 只允许在 `preview/document_theme.rs`（阅读色板 ArcMD 纸面）、`preview/diagram_theme.rs`（Mermaid 配色）、Callout/语法高亮既有定稿表；界面外壳不得引用这些色作为控件颜色 |
| 品牌 / 例外色 | `ui/provider_logo.rs` 品牌色与首字白底、`ui/tokens.rs` 主题覆写（如 secondary）与图片灯箱遮罩/前景（`lightbox_scrim` / `lightbox_fg`）、`gallery/card/*` 卡片插画渐变/软阴影为**既有定稿装饰例外**；查找当前命中色 `FIND_HIGHLIGHT_CURRENT` 归 `preview/document_theme.rs`；新增 hex 只能进 token/主题/上述 owner 文件并登记，页面/控件禁止 `Color::hex` |
| 亮暗 | 所有颜色由 theme/token 自动随亮暗切换；禁止只适配亮色或硬编码白/黑（品牌 logo 白底例外）；对比度按 cpui 语义色使用 |

## 7. 悬停与选中高亮标准

- **行类（列表/导航/菜单/弹层行/主页行）唯一真源**：`tokens::row_fills(theme)` → `(hover, selected)`：
  亮色前景 alpha 0.045 / 0.072，暗色 0.06 / 0.10；`nav_fill(theme, lit)` 0.5=hover、1.0=selected 同源。
  未交互时完全透明、不带默认底色；高亮高度 = 行高 − 2（上下各 1，相邻间隔 2px），左右内缩按组件标准
  （侧栏 14、菜单行 8、列表行 6）；圆角 `radius_sm`(4) 或行圆角 6。
- **图标/工具按钮气泡**：hover 铺满按钮盒的圆形气泡（`foreground` alpha 0.06，按下 0.10；图标默认
  `muted_foreground`，hover/press `foreground`）；按钮盒 24/32，不按图标大小缩气泡。
- **标准按钮**：直接使用 cpui 主题按钮变体（primary/outline/ghost/secondary）的 hover/active，禁止在调用处覆盖颜色。
- **输入框/下拉**：hover 边框 `border_strong`，聚焦边框 `accent` 1px（无粗焦点环）。
- **链接**：常态无下划线、hover 显示下划线（文档阅读区按 visual-baseline）；界面内可点文字 hover 变 `accent` 或 underline。
- **卡片/宫格**：宫格卡片的悬停姿态/阴影按 [gallery-cards](gallery-cards.md)（弹簧/纸叠例外，不套行填充）；普通设置卡无悬停底色，行内控件自行响应。
- **悬停动画**：仅需要渐变的微反馈走 `motion::hover`（quick 档）；普通颜色切换直接 hover 伪状态，不加计时器。

## 8. 文字 / 布局 / 图标 / 动效（引用权威文档）

- 文字：字号/字重/颜色/行距/截断见 [typography](typography.md)；界面只用 400，标题靠字号分层（文档正文/标题按 visual-baseline）。
- 布局：页边距/滚动条安全距离/间距刻度/行距/对齐见 [layout-standards](layout-standards.md)。
- 图标：尺寸档（内容 12/16、组件派生 13/18、品牌 logo 16/22/24/32、窗口控制例外）与颜色见 [icon-system](icon-system.md)。
- 动效：时长档/预设函数/禁止清单见 [motion-standards](motion-standards.md)。

## 9. 组件归属表（滚动维护；新控件必须登记）

| 能力 | 档位 | 公共入口 / owner | 评估结论 / 备注 |
|---|---|---|---|
| 单行输入框 | 自定义组件（原生原子件组合） | `ui/input.rs::TextField`、`frame` | 原生 `text_input` 有 3px 环且无宽度开关；改为 `unframed()` + `focus_within` 1px accent 边框；结构守卫禁止裸用 |
| 图标按钮（常规/工具条） | 原生（原生达标评估中） | `ui/buttons.rs::icon_button` / `toolbar_button` | 当前委托 `ui.button`（复用原生焦点/读屏）；`More` 自绘；焦点环随全局标准 1px accent |
| 按钮（主/次/幽灵/危险） | 原生经 theme | 直接 `ui.button`（不另建包装入口） | ✅ Q-204-K 评估（2026-12-27）：primary/outline/ghost/danger/small 与弹层按钮排（页脚 ghost 取消 + primary 保存）全部经 theme 达标（G-04）；不新增包装入口（YAGNI） |
| 开关/分段/下拉/滑块/复选 | 原生经 theme | 直接 `ui.switch` / `segmented` / `select` / `slider` / `checkbox` | ✅ Q-204-K 评估（2026-12-27）：焦点环经 theme 统一 1px accent（G-02；原生开关像素断言新增）；设置页空文本开关/下拉补 `.aria_label` + `settings_native_controls_have_accessible_names` 守卫（G-06）；分段自带滑条不重复接 glide；G-03/G-04 尺寸/状态回归测试缺口保留在 §10 |
| 弹层/浮层宿主（菜单/下拉/模态） | 待定（Q-204） | 现有先例：`richtext/popup_list.rs`、`inline_edit.rs` 数学浮层、`shell/quick_open.rs`、`ui/menu_system.rs`、`ui.dialog` | 继续走各自现有入口；迁移与统一留 Q-204，不再扩成「全量浮层一次性重构」 |
| 锚定输入浮层宿主 | 自定义组件（原生原子件 + overlay） | `ui/anchor_overlay.rs`（`prime`/`show`/`show_aligned`/`show_top_end`）、`richtext/panels.rs` + `richtext/find.rs`/`editor/view/mod.rs`（各面板入口） | Q-201-A 已验收（2026-12-26）：只收锚定输入浮层；定位/遮罩/关闭回焦/入场淡入由宿主负责，业务事务留调用方；查找替换 Q-201-B 已验收（2026-12-26，富编辑与源码共享外壳 `editor/find_replace.rs`）；链接悬停气泡在面板打开时必须停显（P-069） |
| 菜单/下拉面板 | 自研组件（原生原子件组合） | `ui/menu_system.rs`、`menu_panel.rs`、`menu_row.rs` | 自研视觉已验收；焦点环随全局标准 |
| 侧栏树行/导航行 | 自研组件（原生 canvas 原子件） | `ui/components.rs::nav_row`、`workspace/sidebar/*` | 自绘行；焦点环随全局标准（canvas `.focusable()`） |
| 设置页左导航/卡片行 | 自研组件（原生原子件组合） | `settings/mod.rs`、`ui/components.rs` | 行/卡片自绘；内部控件按上表评估 |
| 供应商带图下拉 | 自研组件（原生原子件组合） | `ui/provider_select.rs` | logo 组合；焦点环随全局标准 |
| 源码编辑器 | 自研组件 | `editor/view/*` | ADR-0011；光标/选区自绘；查找条已迁锚定浮层（Q-201-B，2026-12-26 验收） |
| 富编辑页覆盖层 | 自研组件（基座 + 原生原子件） | `richtext/*`、`md_base/*` | ADR-0017；链接/Callout/代码语言已迁统一锚定输入浮层（Q-201-A 已验收 2026-12-26）；查找条 Q-201-B 已验收（2026-12-26） |
| 对话框（设置/确认/未保存） | 原生经 theme | `ui.dialog` / `ui.alert_dialog` | 现有 `settings-models` 512 决策保留；G-05 定稿 |

## 10. 执行器与守卫（从源头堵死）

- `tests/structure_guard.rs::raw_text_inputs_go_through_design_system`：禁止页面直接调用 `ui.text_input` / `ui.textarea`。
- `tests/structure_guard.rs::manual_focus_rings_are_forbidden`：禁止页面手写 `Style::ring` 自定环宽/颜色。
- `tests/structure_guard.rs::ui_font_weights_are_uniform`：禁止界面 `font_medium()` / `font_bold()`（品牌首字块例外）。
- `tests/structure_guard.rs::manual_motion_timings_are_forbidden`：禁止页面/业务模块手写 `Motion::new` / `ui.animate_with`（唯一白名单 `ui/motion/mod.rs` 出口自身；动效一律经 `ui::motion` 预设）。
- `tests/structure_guard.rs::ui_colors_come_from_tokens`：禁止页面/控件手写 `Color::hex` / `Color::rgb` / `Color::rgba`（白名单 `ui/tokens.rs`、`ui/provider_logo.rs`、`preview/document_theme.rs`、`preview/diagram_theme.rs`、`gallery/card/*`；测试文件跳过）。
- `tests/structure_guard.rs::truncated_text_keeps_full_tooltip`：纯展示文本挂 `.truncate()` 的语句必须同时挂 `.tooltip(...)`；交互覆盖层行文件在守卫 `OVERLAY_OWNERS` 显式豁免该句规则，其全文 tooltip 改挂真实命中响应 `ui.tooltip(&hit/&response, …)`（Q-204-D）；宫格列表时间列按指针所在列切换全文（修改/创建/访问），标题列与 `⋯` 列回退行名（Q-204-F）。
- `tests/structure_guard.rs::focusable_controls_have_aria_labels`：自绘控件挂 `.focusable()` 的语句必须同句带 `.aria_label(`（Q-204-F）；三处跨语句绑定白名单 `ui/buttons.rs`、`richtext/selection_toolbar.rs`、`ui/menu_row.rs` 带原因写在守卫里。
- `tests/input_focus_style.rs`：输入框发丝线边框 + 原生按钮/原生开关/自定义导航行键盘焦点均为 **1px accent** 环（像素断言；原生开关为 Q-204-K 新增）。
- `tests/structure_guard.rs::settings_native_controls_have_accessible_names`：`src/settings` 下 `ui.switch(` / `ui.select(` 语句链必须同句带 `.aria_label(`（空文本原生控件不能只剩左侧标签；测试文件与注释行跳过；Q-204-K）。
- `src/ui/tokens.rs` 单测：`app_theme` 亮暗 `focus_ring_width == 1.0` 且 `ring == accent`；行高亮唯一真源。
- `tests/q201_guard.rs`：`anchored_editor_panels_use_shared_overlay_host`（三条面板必须走 `anchor_overlay::show`、宿主保留 `Place::Anchored`/`Place::Fill`/Esc/motion，`richtext/mod.rs` 不得回潮 `render_bar`）；`link_hover_hint_stays_off_while_an_anchor_panel_is_open`（P-069）。
  几何/交互回归：`richtext/tests_q201.rs`（不位移、外点/Esc 不穿透、底部翻上、面板互斥）。
- G-03 行布局（`setting_row`）与 G-04 按钮「原生经 theme」评估已定（Q-204-K，2026-12-27）；**控件尺寸/状态回归测试仍待补**；
  菜单/下拉/模态等浮层的统一留 Q-204（Q-204-A 已接 `panel` 进出场，统一宿主评估不并入）。
- 代码评审清单：新控件必须在 §9 登记并按阶梯给出理由；页面不得新增 3px 环/裸原生输入/私有色值/私有按钮样式/
  手写动效时长；同属性/动作/状态查 §2~§8 唯一标准，不得各自为政；新动作查 [action-standards](action-standards.md)。
