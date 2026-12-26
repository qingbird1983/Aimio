# UI 裸态审计 01：设置页 + 编辑页浮层（2026-12-24）

- 状态：审计报告（只读产品源码；标准待所有者确认）
- 日期：2026-12-24
- 基准：`main`（Q-202 后：`94fc8f1` 组件、`2832a32` 文档；2026-12-24）
- 方法：`improve-ui` 裁剪版（按界面表面追溯渲染链 → 三证门 → 反证过滤；一次两个 surface 家族）
- 关联：[编辑功能闭环总表](../ui/editing-flow-checklist.md) · [layout-standards](../ui/layout-standards.md) ·
  [visual-baseline](../ui/visual-baseline.md) · [pages](../ui/pages.md) · [settings-models](../ui/settings-models.md)

## Design language

- Audited surfaces:
  - **设置页家族**：通用/外观/显示/模型/翻译/文档库/快捷键/关于 8 个分区；添加服务对话框；编辑模型商对话框（含高级设置、模型两段）。
  - **编辑页浮层家族**：链接条、行内图片/引用图条、callout 标题条、代码语言条、富编辑/源码查找替换条；对照既有浮层（行内公式、选区工具栏、斜杠菜单、块手柄菜单、右键菜单）。
- Design sources:
  - `docs/design/ui/layout-standards.md` §5 输入框与焦点环标准（当前唯一成文焦点规则）、§2 滚动条安全边距；
  - `docs/design/ui/editing-flow-checklist.md` 规则 5（裸态禁令/隐藏面板纪律）与 C02/C04/D03/F01~F03/G03~G04；
  - `docs/glossary.md` 「裸态」词条；`crates/aimio-app/AGENTS.md` 视觉纪律；
  - `docs/design/ui/pages.md` 设置页 L2、快速打开弹层 L2、对话框系统 L2；
  - `docs/design/ui/settings-models.md`（状态：草案，仅作参考，未作为绑定合同）；
  - `docs/design/ui/visual-baseline.md` / `typography.md` / `icon-system.md`；
  - 实际渲染证据：`tmp/audit-shots/`（`--example shot`，1400×900；设置页 9 张亮色 + 4 张暗色）。
- Documented decisions:
  - 输入框统一 `ui::input::TextField`，聚焦 1px accent 发丝线、无 cpui 原生 3px 焦点环（Q-202）；出现 3px 粗环判裸态。
  - 编辑辅助面板统一为浮层/弹层，禁止占正文流的顶部/底部裸条（总表规则 5、F03）。
  - 设置页 L2 验收：左导航/返回、卡片行、模型页彩色 logo、翻译页带图下拉已通过（pages.md）。
- Governing owners and consumers:
  - 设置：`settings/mod.rs`（壳/通用/外观/文档库/关于）、`settings_display.rs`、`settings_provider.rs`（列表/添加服务对话框）、`settings_editor.rs` + `settings_editor_advanced.rs` + `settings_editor_models.rs`（编辑模型商）、`settings_translation.rs`、`settings_proxy.rs`、`settings_shortcuts.rs`、`settings/reading.rs`；控件 owner：`ui/input.rs`、`ui/components.rs`、`ui/buttons.rs`、`ui/provider_select.rs`、`ui/menu_system.rs`。
  - 编辑页浮层：`richtext/mod.rs`（渲染顺序）、`richtext/links.rs`、`richtext/bar.rs`（共享顶部输入条）、`richtext/callout_bar.rs`、`richtext/lang_bar.rs`、`richtext/inline_edit.rs`、`richtext/find.rs`、`editor/find_replace.rs`、`editor/view/mod.rs`；浮层先例：`richtext/popup_list.rs`、`richtext/inline_edit.rs::render_math_panel`、`richtext/selection_toolbar.rs`、`richtext/slash_menu.rs`、`richtext/block_handle.rs`、`shell/quick_open.rs`、`ui/menu_system.rs`。
- Explicit exceptions:
  - 模型配置/添加模型商对话框尺寸（cpui `Dialog` 512 宽单栏）经所有者裁决暂不重构替换（`settings-models.md` §5 2026-12-18 更正）。
  - 原生非文本控件（开关/分段/下拉/滑块/复选/按钮）目前无例外条款，也没有绑定标准；本轮不判 finding，列为标准缺口。

> 2026-12-26 补充：所有者已确认 G-01 口径并立项 Q-201（拆 A/B 两轮）。F-01 原列的行内图片/引用图条已在 Phase-22 取消、链接浮层已整体移除，当前待迁为链接编辑 / Callout 头部 / 代码语言三条；F-02 查找替换条归 Q-201-B。见 [Q-201 方案](../plans/q-201-unified-overlay-host.md)。

## Findings

| # | Problem | Evidence | Proposed change | Scope | Confidence |
|---|---|---|---|---|---|
| F-01 | 链接、行内图片/引用图、callout 标题、代码语言四个编辑辅助面板仍是**占正文流的顶部横条**：打开即缩小编辑区、把正文顶下去/改变滚动偏移；且没有遮罩或外点关闭，只能 Esc/按钮退出，与同页行内公式浮层的退出协议不一致。 | 合同：总表规则 5（「不允许出现占用正文流、把正文顶下去的裸条；编辑辅助面板统一为浮层/弹层（遮罩/外点/Esc 关闭、回焦…）」）、C02/C04/D03、F03。运行时：`richtext/mod.rs:208-211` 在阅读几何与 `ui.scroll().h_fill()`（433）之前依次渲染 `links::render_bar`/`lang_bar::render_bar`/`callout_bar::render_bar`/`inline_edit::render_image_bar`；四个面板均为普通流 `.flow().w_fill()`（`links.rs:130-137`、`bar.rs:29-35`、`inline_edit.rs:227-234`），非 `ui.overlay`。`links.rs:109`、`bar.rs:26`、`inline_edit.rs:194` 仅消费 `Key::Escape`，无全屏遮罩/外点监听；对照 `inline_edit.rs:355-369` 行内公式浮层用 `Place::Fill` 透明遮罩接外部点击取消。 | 用统一浮层宿主承载编辑辅助面板：改为 `ui.overlay` 锚定卡片（选区/对象命中锚点、下方不足翻上、四周留 4px、圆角 `theme.radius_lg`、1px `border`、`surface`、`shadow(16,4,shadow)`，与现有公式/菜单浮层同款）；加遮罩/外点/Esc/取消统一关闭并回焦编辑画布；正文不位移、滚动偏移不变。四个面板的状态与事务/校验/一步撤销/回焦逻辑原样保留。 | `richtext/mod.rs`、`links.rs`、`bar.rs`、`callout_bar.rs`、`lang_bar.rs`、`inline_edit.rs`（`render_image_bar`），新增/复用一个浮层宿主；关联 Harness 测试与截图。 | 高 |
| F-02 | 富编辑页与源码页的**查找/替换条占底部流**：打开后编辑区高度被压缩，条本身是无边框/圆角的普通 surface 行；且没有外点关闭，只支持 Esc（聚焦时）/关闭按钮。 | 合同：总表规则 5、F01（「查找条目前占正文底部流；无外点关闭/浮层定位…」）、F02、F03。运行时：富编辑 `richtext/find.rs:55-63` 在根列 `px(24.).pb(12.)` 渲染，`richtext/mod.rs:540` 在 `ui.scroll().h_fill()` 之后调用，占根列布局高度；源码 `editor/view/mod.rs:49-59` 先渲染 `render_source_editor` 再在底部列渲染查找条，直接压缩编辑器高度。共享条 `editor/find_replace.rs:127-132` 为 `.row().p(6).px(8).bg(theme.surface)` 普通流，按钮为 `.ghost().small()`/`.small()` 原生按钮；`find_replace.rs:113-116` 只在 `bar_focused` 时响应 Esc，`231-241` 仅关闭按钮。 | 将共享查找条迁到同一浮层宿主：锚定编辑区右上或底部外侧的浮层卡片（不占根列/编辑器高度），保留查询/计数/上一下一/替换展开/全部替换/关闭一步撤销行为；遮罩外点/Esc 关闭并回焦；富编辑与源码共用一套外壳。 | `editor/find_replace.rs`（共享渲染）、`richtext/find.rs`、`richtext/mod.rs`、`editor/view/mod.rs`；关联 F-01 宿主与测试。 | 高 |

### 反证过滤（未进入 findings 的候选）

- **设置页原生 `switch/segmented/select/slider/checkbox` 的 3px 焦点环**：合同 §5 的「3px 粗环=裸态」目前写在输入框章节，未覆盖非文本控件；且没有已定义的替代组件/发丝线方案（现有 `ui/buttons.rs` 也委托 `ui.button`，自绘 `.focusable()` 同样走主题 3px ring）。无唯一纠正 → 记录为标准缺口 G-02，不立 finding。
- **设置页回退/操作按钮层级不一致（outline「测试连接/清除缓存/更新目录」 vs ghost「移除」）**：无绑定按钮层级规范，可能存在“移除仅解除绑定不删盘”的故意弱化 → 记 G-03/G-04，不立 finding。
- **高级字段标签列未按 `settings-models.md` §4.3 加上内距 8**：该文档状态为草案，且 §6 仍保留 960 宽/两栏等历史描述，不能作为现行绑定合同 → 记 G-05。
- **设置页长说明被 `.truncate()`（编辑模型商接口地址说明等）无 tooltip**：无成文“截断必须 tooltip”规则，现有 proxy/quick-open 只是局部先例 → 记 G-07。
- **设置页部分开关/下拉未设 `aria_label`（如 open-hides-sidebar、reduce-motion、scroll-sync、show-status-bar、language select）**：属无障碍语义项，且无绑定检查规则；不进入视觉 findings，记 G-06。

## Standard gaps（需所有者确认后才能固化）

| # | 缺口 | 证据 / 影响面 | 建议补齐方向 |
|---|---|---|---|
| G-01 | **统一浮层/弹层宿主规范**（阻断 Q-201） | 现有浮层各自实现：`popup_list.rs`/`selection_toolbar.rs`/`slash_menu.rs`/`block_handle.rs`/`inline_edit.rs` 数学面板/`quick_open.rs`/`ui/menu_system.rs`/`ui.dialog`；关闭语义、遮罩、锚定翻转、焦点捕捉、Escape 竞争、z-order、滚动跟随、动效/`reduce_motion`、亮暗、指针隔离、测试配方均未统一成文 | 定义唯一宿主（或为 anchored/popover/modal 三型）职责与参数；明确外点/Esc/失焦/提交失败后的行为与回焦；给 Harness 几何/截图/像素测试模板；Q-201 先落宿主再迁面板 |
| G-02 | **非文本控件设计标准 + 焦点环口径扩展到全控件** | 设置页 34 处原生控件调用（`ui.switch`×10、`ui.segmented`×7、`ui.select`×2、`ui.slider`×2、`ui.checkbox`×2、原生 `ui.button`×10+）；`ui/buttons.rs` 的图标按钮仍委托 `ui.button`，自绘 `.focusable()` 也会显示 3px 主题 ring；只有输入框有 1px 发丝线标准 | 定：保留原生主题控件还是封装自绘；若保留，焦点环是否统一降为 1px 发丝线、如何实现（主题/包装/快照补丁登记）；尺寸档（24/32）、圆角、禁用/错误/焦点态与守卫测试 |
| G-03 | **设置页行布局与右侧控制区标准** | 行 = 左标签+说明 / 右控件；控件宽度混用固定（select 160、switch 自宽、slider 固定、segmented 内容宽）与 fill；长说明截断；启用/禁用/加载/错误在运行态无统一约定 | 定行最小高、标签列宽/对齐、右侧控件槽宽度与对齐（推荐统一右对齐槽 + 最大宽）、窄窗折行/省略规则、空/载/错/禁用四态、长文 tooltip 口径；补布局测试 |
| G-04 | **按钮体系标准（原生 vs 自绘 vs 图标）** | `ui.button` primary/outline/ghost/small 直接使用；`ui/buttons.rs::icon_button` 普通图标委托 `ui.button`、`More` 自绘；`block_handle`/`settings_provider` 预设卡用自绘 `focusable()`；弹层动作按钮混用 `.small()/.ghost()/.primary()` | 定尺寸/层级（primary/outline/ghost/danger）、危险操作视觉、焦点环、图标档位、弹层底部按钮排与 tooltip 规范；给统一按钮包装与守卫 |
| G-05 | **设置对话框规范定稿** | `ui.dialog` 512 宽 + 自绘标题/滚动/页脚，`settings-models.md` 仍为草案且与实现有偏差（标签列上内距 8、历史 960/两栏描述）；`layout-standards` 只覆盖滚动条安全边距 | 将现行实现（512 单栏、内容区滚动 `max_h = win-220`、`pl4/pr20`、标题/页脚固定、`dialog_dismissed` 时机 P-012）写成定稿；草案迁历史或更新为现状；明确大面板 Sheet 仅备选 |
| G-06 | **设置页/弹层无障碍与键盘契约** | 原生控件语义参差：部分 switch/select 有 `aria_label`、部分无；行 label 与控件未显式关联；弹层关闭后回焦已有约定但缺统一核对清单（G03） | 规定每个设置行控件必须有可读名称（关联行标题或显式 aria_label）、Tab 顺序、Esc/外点关闭回焦、读屏角色；补 Harness 无障碍断言 |
| G-07 | **长文本截断与 tooltip 规则** | 设置页多处 `.truncate()` 说明/路径/状态（`settings_editor_advanced.rs:44`、`settings_proxy.rs:234/275/342`、`mod.rs:521` 等）；部分状态有 `.tooltip`（proxy test 错误），大部分无；用户截图已出现接口地址说明被截断为「（不…」 | 定“凡截断且承载决策/校验信息的文本必须 tooltip 或可展开”；给统一 `truncated_text` 辅助或审查规则 |
| G-08 | **文档清理** | `layout-standards.md` 曾并存两个 §5，旧版引用已不存在的 `text_input(..).focus_ring(false)`；本次已合并修正为单一 §5（Q-202 口径） | 后续把 standards/pages 与实现漂移纳入定期审计 |

## 设置页渲染审计结论

- 已按 `--example shot` 渲染并人工核对：**亮色** `settings` / `appearance` / `display` / `model` / `translation` / `translation-model` / `shortcuts` / `library` / `about`；**暗色** `settings` / `appearance` / `model` / `translation`（原图在 `tmp/audit-shots/`，不入库）。
- 设置页无存活视觉 findings：8 个分区与两处对话框的标题/卡片/行距/边距/左导航/返回/按钮与控件在亮暗下均符合现有 `pages.md` 验收等级与 `settings-models.md` 的现行部分；未发现 binding 合同下的确定性视觉矛盾。
- 输入框（本次 Q-202 迁移后）均已使用 `TextField`，亮/暗下聚焦为 1px accent 发丝线；`settings-editor` 的 API key 复合框、名称/地址/环境变量、搜索框与快捷键搜索框都已覆盖。
- 非文本控件的 3px 焦点环与混合控件风格属**标准缺口**（G-02/G-04），需要所有者先定口径，不能按视觉 finding 直接改。

## Improve first

**F-01（编辑辅助面板统一浮层宿主）**：它同时覆盖链接、行内图片/引用图、callout 标题、代码语言四个入口，是总表规则 5 与 Q-201 的首要项；修正一次即同时解决「占正文流、打开面板正文下移」「无外点关闭、退出协议与公式浮层不一致」两个最高频投诉，并给 F-02 查找替换条提供同一个宿主样板。建议先由所有者确认 G-01 的宿主边界与关闭语义，再立项 Q-201 实施。

## 审计边界与未做

- 只读产品源码；未改任何 `crates/` 代码；未提交。只改了一处文档：合并 `layout-standards.md` 重复 §5、删除失效的 `focus_ring(false)` 描述。
- 未截取编辑页实际打开面板的截图（`shot` 示例无键盘快捷键注入）；F-01/F-02 的“占流/无外点”由渲染顺序与代码路径证明，足够满足三证门；实施阶段需补 Harness 几何/截图与实机验收。
- 未审计其它页面家族（侧栏/宫格/主页/翻译/导出/菜单系统等），按所有者要求最后统一走查。
