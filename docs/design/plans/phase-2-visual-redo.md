# Phase 2 视觉重做：侧栏 / 顶栏 / 更多面板 / 设置页 / 宫格 / 正文宽度

- 状态：Q-016 / Q-017 已落地（2026-12-05 所有者验证通过）；Q-019 / Q-020 / Q-021 / Q-022 已落地（Q-021 / Q-022 当日所有者目测通过）；Q-018 进行中（Q-024 探针已完成：TextView + 行级缓存路线，详见 [phase-2-gallery.md](phase-2-gallery.md)）
- 日期：2026-12-05
- 关联：[phase-2-workspace-and-settings.md](phase-2-workspace-and-settings.md)（工作区与设置页骨架 §1–§9）· [roadmap](../roadmap/00-roadmap.md) · [standards/10](../standards/10-ui-delivery.md)
- 何时读：改界面几何 / 控件 / 动效前；复验视觉项时按本文件的自验口径
- 由来：原为 phase-2 方案 §10（169 行），全文超 300 行上限，按 standards/08 §2 独立成篇；章节编号由 §10.x 改为 §1–§6，正文未改写

来源：所有者 2026-12-04 反馈「连 demo 玩具都不如」，裁定**几何与视觉以 Quiet 截图为准**（所有者「UI 强制法典」在冲突处让位），
并给出九条硬要求；随后裁定**宫格的真实缩略图卡片 + 文件夹卡必须实现**。原型（`tmp/prototype/index.html`，不入库）
已按 Quiet 截图与 quiet-md 源码逐项对齐，度量面板 54 项全绿，本文件是把它落到 Rust 的设计。

## 1. 能力边界（按 gpui 0.3.15 / gpui-kit 0.12 源码核实，不是猜测）

| 需要 | 实际能力 | 落法 |
|---|---|---|
| 毛玻璃 | 元素级**没有** `backdrop_blur` / `filter`；窗口层走 `WindowBackgroundAppearance::Blurred`（Windows 后端 = `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`），交换链是 `DXGI_ALPHA_MODE_PREMULTIPLIED`，非 Opaque 时清屏全透明。**2026-12-05 第四次核对已定位真拦路层**：`gpui-component` 的 `WindowState` 插件在 `RootPlugin::style` 里给整窗表面精修 `.bg(theme.background)`，这层不透明底色盖在一切之上（比根元素铺底更底层），前三次「改根铺底 / 删贴图」都没动它，所以永远看到白底。| `glass.rs`：①`set_background_appearance(Blurred)`；②把 `Root` 的 `style().background` 覆盖为透明（渲染期间改会撞租借，故 `cx.defer` 到本轮末尾）；侧栏只铺 `rail_base().alpha(rail_alpha)` 一层。证据见 P-017 |
| 子树 transform | **没有** `Styled::transform`（只有图片 / SVG 吃 `TransformationMatrix`） | 卡片 hover 上浮用 `EffectTransition::slide_y`（改布局位置），不能 scale |
| 布局属性动画 | **有**：`with_animation(id, anim, \|el, d\| el.w(..))` 每帧先跑 animator 再 `request_layout`；另有 `EffectTransition`（`width` / `height` / `fade` / `slide_x` / `slide_y`）与 `spring(...)` | 侧栏收缩、折叠展开、segmented 滑块都用它 |
| 缩略图 0.28 重排 | **可行**：`TextView` 的 `body_font_size` 继承祖先 `.text_size()`，标题按它等比缩放（`text/node.rs:3516-3549`） | `div().text_size(px(15. * 0.28)).child(TextView::new(&state).style(...))`，与 quiet-md 机制一致 |
| 大量卡片 | `v_virtual_list(view, id, item_sizes: Rc<Vec<Size<Pixels>>>, f)` | 宫格**每行一个 item**（size = (avail, card_h + gap)） |
| 下拉动效 | `Popover` 内置**进场**（150ms `ease_out_cubic` + opacity + top），官方明确**无出场** | 进场复用内置；出场自绘（延迟关闭一帧 + `EffectTransition::fade`） |
| 开关滑动 | `Switch` 的 thumb 已用 `spring(...)` 滑动 | 直接用组件，不自绘 |
| 图标 | 默认子集 106 个缺 `languages` / `trash` / `save` / `download` / `ellipsis` 等；完整目录 1830 个（`AllAssets`） | 注册 `AllAssets`；两态图标用独立 SVG（`folder-closed` / `folder-open`、`chevron-down` / `chevron-right`、`eye` / `eye-off`、`panel-left` / `panel-left-open`、`sun` / `moon`），**不旋转同一图形** |
| 4 级文字明暗 | 语义 token 只有 3 级（`foreground` / `muted_foreground` / `border`） | ink = `foreground`、ink-2 = `muted_foreground`、muted = `muted_foreground.alpha(0.75)`、subtle = `foreground.alpha(0.45)` |

## 2. Q-016 侧栏 + 顶栏

- **侧栏树改为自绘**（放弃 gpui-kit `tree`）：`tree()` 的 `render_item` 签名限定返回 `ListItem`，组件内部强制
  `.selected(...)` 覆盖选中样式，且展开收起是**直接增删行**（无高度过渡）——三条都挡住本轮要求。
  自绘后需要自己承担：扁平化可见节点、展开态、滚动。**虚拟化与键盘导航记 backlog**（触发条件：工作区大到侧栏卡顿）。
- **行与高亮**：行 30px，高亮块 28px（上下各 1px）→ **相邻两个高亮之间正好 2px**（所有者硬要求）；
  高亮是圆角 9 的填充、**无边框**；token 覆盖 `list_hover` = `rgba(0,0,0,.045)`、`list_active` = `rgba(0,0,0,.072)`，
  并让 `active_highlight = true`（选中时只换底色、不改文字色，文字色由行自己控）。
- **明暗**：未选中行文字 ink-2 + 图标 muted；hover 文字 ink + 图标 ink-2；选中文字 ink + 字重 500 + 图标 ink。
- **图标两态**：目录展开 `folder-open` / 收起 `folder-closed`；工作区箭头 `chevron-down` / `chevron-right`；
  侧栏开关 `panel-left` / `panel-left-open`。
- **折叠展开**：容器 `height` 过渡 200ms；**侧栏收缩**：`width` 280 → 0 过渡 260ms。
- **顶栏**：高 48、**无背景、无下边框、零文字按钮**；左面包屑（父级 muted、当前 ink，中间 `chevron-right`）；
  右侧 pane segmented（纯图标）+ 1px 竖线 + 图标组（翻译开关 / 「更多」）。**移除顶栏的主题与 HUD 开关**
  （设置页已有，同一动作只放一处）。窗口控制仍用系统标题栏（自绘无边框窗口记 backlog）。
  「更多」面板的构成见 §7（Q-021 起保存 / 导出 / 译文 / 页宽统一收进那一块）。

## 3. Q-017 自绘设置页

弃用 gpui-kit `Settings`（`list` + `px_4` 固定结构，插不进最大宽与居中，也没有滑动滑块与气泡）。

- **骨架唯一出口**（2026-12-05 三次返工定案）：`render_settings` 统一负责「左栏可见性 + 顶栏 + 内容列」，
  页面函数只产出内容、一律 `w_full()`，**不自带宽度、不加页面级内边距**——页面各写 `w(960)` 正是窄窗口被裁切的根因。
- 内容列上限 **720px**，窗口更窄时占满可用宽度（左右各 24、上 40、下 60）；页标题 22 SEMIBOLD；
  分组标题 13 SEMIBOLD ink-2；卡片圆角 16 + 1px border；行内边距 18 × 17、行最小高 62。
- 行标题 15 SEMIBOLD ink；**二级说明 13 muted、强制一行**（`truncate`），超出时自动加 `circle-question-mark`
  按钮 → `Popover` 气泡（max-width 320）显示全文。文案全部压到一行内。
- segmented 滑动滑块；开关用 `Switch`（弹簧滑动已内置）；下拉用 `Popover` + **全局统一菜单规格**。
- 导航含「设置」标题与分区图标；外观分区新增「毛玻璃」开关与「不透明度」滑块（写回 `rail_glass` / `rail_opacity`）。
- 六分区功能与 Q-015 **等价**（主题 / 语言 / 启动项 / provider 四项 / API key 遮罩 / 文档库增删 / 快捷键真实键位 / 关于）。
- 分区归属：「文档默认显示 / 翻译默认显示」属**行为偏好**，归**通用**；外观分区只留主题 / 毛玻璃 / 不透明度。

**实现口径（2026-12-05 所有者目测返工后定案）：**

> **唯一基准是本项目自己已成型的主页面**；Quiet 截图只作参考。设置页不另造第二套几何 / 色阶 / 控件，
> 能复用的直接调主页实现——所有者 2026-12-05 明确裁决「主页面已经成型，设置页套着走就行了」。

- **左栏 = 文档侧栏（同一份实现，两块函数）**：`sidebar::rail_spacer(open)` 负责**在布局里让出 280px**
  （一次性，不做动画），`sidebar::rail_panel(id, open, bg, border, inner)` 是**贴边浮层**：绝对定位、
  宽 `SIDEBAR_WIDTH`、底色 `rail_base().alpha(rail_alpha)`、右边框，宽度弹簧收放（`with_spring`，0 ↔ 280）。
  为什么必须拆成两块：预览用的 `TextView` 在**宽度变化时会重新测量全部块**（`ListState::measure_all`），
  宽度若逐帧动画，6.7k 行的文档每帧都要全文重排——实测 release 52ms/帧、debug 425ms/帧，
  展开一次要卡一秒多。改成「正文让位一次 + 面板自己滑」后，动画帧回到 7ms，
  每次收放只留下一次重排（200KB 样例 0.2–0.4s，普通文档无感）。证据见 P-018。
  **「隐藏」只允许一种表达**：`open = false` 时面板宽度收到 0（元素仍在），不再用「条件渲染直接不画」——
  那是设置页上一版的做法，因为没有元素状态，收缩只能瞬变，主页却是弹簧过渡，于是「同一属性」两页两种观感。
  顶部 48px 区（同 `RAIL_TOP_HEIGHT`）、13px 文字。**可见性与主页同一函数** `sidebar_visible(window)`
  ——手动收起或窗口窄于 `SIDEBAR_HIDE_BELOW`（760）自动隐藏、拉宽自动展开，且不改写 `sidebar_open`
  （窄窗口不算用户意图）；不可见时顶栏左侧留展开入口（图标 `PanelLeftOpen`，缩进统一取
  `RAIL_HEADER_PAD`（12），**两页同一 x**），点击留在设置页；可见时左栏顶部的收起图标 `PanelLeft`，
  也与主页侧栏同一个。导航行**直接调 `App::render_row`**——
  30 行容器 + 28 高亮块 + 圆角 9 + `hover_fills()` 统一色，因此**相邻高亮之间恒为 2px**
  （所有者硬要求，§2 同源）；选中 / hover / 图标 18 / 文字 13 / 字重与侧栏逐字段一致。
- **色阶**：`ink` / `ink2` / `muted` / `hover_fills` 一律引用 `sidebar.rs`，设置页不定义第二套明暗。
- **分段开关 = 顶栏布局切换**：整仓只有 `segmented.rs` 一份实现（`SegLabel::{Icon, Text}` 决定图标还是
  文字），顶栏三个图标与设置页「主题 / 文档默认显示 / 翻译默认方式」共用；滑块不带描边与阴影，
  轨道 `muted.alpha(0.85)`。上一版设置页另写了一份，滑块状态因此和主页对不上（所有者指出的「多一圈」）。
- **图标按钮**：`title_bar::icon_button` 是唯一实现（32×32、圆角 8、图标 18、`ink2`、hover 换底色、
  500ms 后弹气泡），`sidebar::icon_button` 只做参数适配，不再各写一套样式。
- **下拉面板全局统一**：条目共用 `translate_group::menu_item`——30 高、圆角 7、hover 换底色，
  **左侧纯文字或「图标 + 文字」、右侧固定 16 宽 ✓ 勾位**；面板统一 `min_w 200` / `p 4` /
  圆角 10 / `popover` 底 + 1px 边框 + `shadow_lg`。主页翻译菜单与设置页下拉用同一个函数。
  **不放搜索框**（`Input` 会带焦点环）、**不做点击后一圈焦点高亮**、**不给选中项加背景高亮或文字加亮**，
  当前值只靠右侧 ✓ 表达；打开态只换底色，不改触发器边框颜色。
- **触发器**：高 32、圆角 10、最大宽 220，显示**当前值的中文文案**；英文枚举值只用于比较、不显示。
- **segmented**：几何 / 颜色 / 动效引用 `title_bar.rs` 的 `SEG_*`（`SEG_PAD` 2 / 高 28 / 圆角 10 + thumb 8 /
  200ms），仅按钮宽度按文案长度自适应。
- **模块拆分**：`settings_view.rs`（入口 / 导航 / 镜像 / setter）、`settings_pages.rs`（六分区内容）、
  `settings_widgets.rs`（行 / segmented / 下拉 / 气泡）、`settings_values.rs`（常量 + 值转换）。
  单文件守 600 行硬上限。
- **下拉不用 `Combobox`**：`ComboboxState` 的 items 存在实体里，界面语言切换后要 `set_items` 重建，
  而该调用需要 `&mut Window` 参数、setter 链条拿不到；改用 `base::Popover::trigger_with` +
  共享菜单条目，选项文案在 render 时读 `locale` 生成，语言切换自然更新。
- **进出场**：Popover 进场用框架内置 150ms；出场框架明确不支持（关闭即移除），
  本轮不伪造延迟关闭，记已知限制。
- **说明气泡**：组件图标子集无 question-mark，用已登记的 `IconName::Info` 作问号位；
  气泡用 `base::Popover`（max-width 320），只有说明超出一行才显示按钮。
- **滑块**：不透明度用 `Slider` 组件 + `SliderState::new().min(40).max(100).step(1)`，
  订阅 `SliderEvent::Change` 取 `value.end()` 写回 `config.rail_opacity`。
- **导航选中态**：分区切换只换右侧内容，不改 `App` 的栏目实体；当前分区用 `App` 上的
  `settings_page: SettingsPageId` 记录，重渲染时按它生成导航高亮。

## 4. Q-018 文档库宫格

设计口径、Q-024 实测数据与实装清单见 [phase-2-gallery.md](phase-2-gallery.md)：缩略图用 `TextView` + 0.28 字号，
但**必须把每行卡片缓存为独立实体**（`AnyView::cached`）——不缓存时 4 张可见卡每帧重排 42ms，
缓存后 P95 8.5ms；列数公式、卡片几何、视图导航与实装拆分同在那一篇。

## 5. 动效清单（统一缓动 `cubic-bezier(.2,.8,.2,1)`）

| 对象 | 时长 |
|---|---|
| hover（按钮 / 行高亮 / 卡片边框） | 150ms |
| 折叠展开、segmented 滑块、开关、下拉进出场 | 200ms |
| 侧栏收缩、文件夹卡纸张抬升 | 260ms |

## 6. Q-019 正文宽度三档

来源：所有者 2026-12-05 裁定「关于正文宽度，参考项目有三档设置的，可以参照，可以排进计划里」。
**口径照 quiet-md，不自创像素值**（只读学口径，不搬代码）。

参考实现事实（quiet-md，MIT）：

| 事实 | 位置 |
|---|---|
| 三档枚举 `PageWidth::{Standard, Wide, Full}`，`serde(rename_all = "lowercase")`，缺省 `Standard` | `crates/core/src/store.rs:210-233` |
| 列宽换算：`Standard → 主题 page.width`（默认 820）/ `Wide → 1020` / `Full → None`（铺满） | 同上 `PageWidth::max()`；主题项 `page.width` 在 `src/themes.rs:88` |
| 选择入口：文档菜单 › 页宽设置，三张等高卡片（默认 / 较宽 / 全宽）+ ←→ 键 | `src/docmenu.rs:466-556` |
| 记忆粒度：**按文档**存 `meta.width`，等于默认值时不上盘 | `store.rs:55`（`skip_serializing_if`）、`store.rs:4071` `set_width` |
| 渲染落点：页面布局按 `column_max()` 算左右外边距 | `src/editor/catalogue.rs:166-170,214` |

LoomMD 落法：

- **三档与像素照抄**：标准 820 / 较宽 1020 / 全宽（无上限），默认标准。
  **枚举进配置、像素留界面层**：`loommd-config` 只认 `BodyWidth`（零 UI），820 / 1020 放
  `loommd-app::body_width::column_max()`——配置 crate 里不出现界面尺寸（决策日志 2026-12-05）。
- **粒度取全局**：`config.json` 加 `body_width: "standard" | "wide" | "full"`（serde 小写，缺省标准）。
  理由：本应用是阅读翻译工具，列宽属读者偏好而非文档内容属性；quiet-md 按页存 `meta.width` 是因为它是要发布内容的笔记应用。
  「按文档记忆」记 backlog，真出现「图文混排与纯文字文档需要不同列宽」再加。
- **入口只有一处**：设置页 › 通用 › 卡片内新增一行（紧接「翻译默认方式」之后），控件用 `segmented` 三档、
  写回走 `choice_seg(ChoiceKey::BodyWidth, …)`——三档正好是 segmented 的天然场合。
  quiet-md 那套顶栏卡片面板是笔记应用的高频切换，我们没有这个需求，按 standards/10 §3「同一动作只放一处」不复制。
- **渲染**：单栏视图（预览 / 仅译文 / 仅原文）的正文容器 `.max_w(px(cap)) + .mx_auto()`；全宽档不套上限。
  **分栏与逐段对照不套单栏上限**——两栏可用宽已接近半窗，再套 820 会在超宽屏上留大片空白并挤窄正文。
- **与左栏的关系（顺带收益）**：`rail_spacer` 让位后正文可用宽 = 窗宽 − 280。窗口宽到「可用宽 > cap」时，
  左栏收放**完全不改正文宽度** ⇒ 长文档收放从「一次重排」降到「零次重排」；窄于阈值时仍按 P-018 的一次重排走。
  这条同时是 Q-020 的前提：右栏一旦不再随 spacer 逐帧重排，spacer 就能跟着左栏的弹簧一起走，
  展开时「右栏先让位、面板还没到位」的空档才会消失（详见 P-018 坑 4）。
- **阈值语义**：cap 只在可用宽大于它时生效（`max_w` 本就这语义），窄窗自然贴合、不留白、不裁切。
- **文案**：`loommd-i18n` 三条档位名「标准 / 较宽 / 全宽」（与 quiet-md 同名）+ 一行说明（说明里点明「只影响单栏视图」）。

风险 / 待定：

- `TextView` 在外层限宽容器里是否居中：若组件自身撑满父容器，外层 `max_w + mx_auto` 即可；否则用内边距兜。
  **实现第一步先量一次**，不靠猜（教训见 P-014）。
- 全宽档在 4K 屏上每行可能 200+ 字符：不额外加隐藏上限，档位就是档位，由所有者自己选。
- 三档切换会改正文宽度 ⇒ 各触发一次全文重排（长文档约 0.2–0.4s）。这是用户显式动作，不接受动画化。

## 7. Q-021 顶栏「更多」面板

来源：所有者 2026-12-05「将主页右上角翻译图标后面的下拉图标换成三横杠的图标，鼠标气泡改名"更多"，
然后将页宽设置放进下拉面板里面……保存和导出 2 个按钮也收进下拉面板里」，参考
`briefs/111/ScreenShot_2026-12-04_190138_451.png`（Quiet 的「更多」菜单：图标 + 文字的行、右侧开关 / 勾位、分组线）。

**为什么要收**：顶栏一排 4 个纯图标按钮（翻译 / 保存 / 导出 / 更多）只能靠气泡辨认，低频动作（保存 / 导出）
却各占一个常驻位；Quiet 的做法是一个「更多」入口装下它们。代价是保存 / 导出多点一次，
换来顶栏只剩「布局 / 翻译 / 更多」三组，与 Quiet 一致。

构成（自上而下，一行 30 高、圆角 7、左图标 + 文字 + 右尾位）：

| 段 | 行 | 尾位 | 行为 |
|---|---|---|---|
| 视图设置 | 页面设置 | `chevron-left` | 悬停向左展开二级面板（三张页宽预览卡，不靠点击） |
| — 发丝线 — | | | 左右各留 8，**两头不到边** |
| 视图 | 译文 / 对照 | 勾选位 16（恒占位） | 点已勾选的那项 = 回原文；源码布局下整段变灰 |
| — 发丝线 — | | | 同上 |
| 动作 | 保存 | — | 未改动时变灰；点后落盘并关面板 |
| 动作 | 导出译文 | — | 文档未就绪时变灰；点后写 `<文档>.zh.md`、顶栏提示路径，并关面板 |

- **入口**：`IconName::Menu` 三横杠、气泡「更多」（`Text::More`）；点开时按钮保留悬停底色。
- 几何：面板宽 208、内边距 4、圆角 10、`popover` 底色 + 1px border + `shadow_lg`；二级面板宽 222、同一个
  `mr(8)` 的缝。**菜单本体位置不动，二级面板往左长**——右边缘仍锚在触发按钮上。
- **二级面板必须是同一 popover 里的兄弟节点，不能绝对定位溢出**：`Popover` 用 `on_mouse_down_out` 判外点，
  溢出边界的子元素会被当成「外面」，点它等于关菜单（第一版实测踩到，见 P-019）。
- **二级面板内容是三张小预览卡片**（所有者 2026-12-05 指定「用这种小预览图的小卡片的形式」，照
  Quiet 的页宽面板）：62×72、圆角 10、间距 10，面板 = 3 卡 + 2 缝 + 左右各 8 = 222。
  卡内一块「纸」的缩略（46×30，圆角 4，`hover` 底）+ 四条 2px 线，下方档位名（11 号）；
  **纸宽 = 46 × 档位系数 0.66 / 0.84 / 1.0**，线条长度按 1 / 1 / 0.88 / 0.62 递减——三档的差别
  就是"正文在页面上占多宽"，画出来比读三个词快。
  选中卡：2px 深边框（`ink.alpha(0.45)`）+ 线条与文字转 ink；未选：1px `border` + `p(1)`——
  两者内容盒都是 58×68，切换时文字不跳 1px。
  卡片写入 `config.body_width`（`App::set_body_width`）——与设置页 › 通用 › 正文宽度是
  **同一个设置、同一份状态**，两处入口。小标题「正文宽度」不能省：面板离开父条目后要能自述。
- **悬停切换**：悬停「页面设置」开二级；悬停其余任意一行即收起（`more_submenu_open` 置 false）。
  翻译进行中 / 源码布局下图标整体变灰（与 Q-016 的冻结口径一致）。
- **可点位置一律手指光标**（所有者 2026-12-05「鼠标移动到这些可点击的位置要变成手指图标」）：
  面板行（仅未禁用）、卡片、三横杠入口、顶栏图标按钮、分段选项、侧栏行与工作区标题行、
  设置页下拉触发器 / 说明气泡 / 开关。禁用项与正文保持箭头，窗口控制按钮保持系统箭头
  （那是 Windows 标题栏惯例）。自验靠 `GetCursorInfo` 比句柄，见 P-020。
- **保存 / 导出移出顶栏**：`title_bar.rs` 删掉两个图标按钮与 `Hint::with_action`（快捷键气泡只剩纯文字）；
  `Hint` 现在只有 `text`，`Save` action 不再被顶栏引用。
- **未来功能的去处**：新功能先问「该不该进这个面板」——低频、单一动作、不必常驻可见的进这里；
  高频动作仍占顶栏图标位，同一动作只放一处（standards/10 §2）。

风险 / 待定：

- 深色主题下 `theme.popover` 与页面底色同为 `#0a0a0a`，面板只靠 1px border 与阴影界定；这是全局下拉
  （含设置页）一贯的观感，不在本任务里单独给菜单提亮——要改就整组改。
- 二级面板目前与主面板顶边对齐，未与「页面设置」行对齐；行高 30 与标题行的差值是 13px，观感可接受，
  真觉得偏再按行偏移。
- 面板总宽 208 + 8 + 222 = 438，右边缘锚在触发按钮：窗口窄于约 500 时会顶到左边界，靠 Popover 自身
  的定位兜底；真出现裁切再把卡片缩到 56 宽。

## 8. Q-022 侧栏宽度可拖拽

来源：所有者 2026-12-05「左栏拉宽拉窄好像被搞没了，之前是有的」；随后裁定
「用分栏左右拖拽一样的把手」——不自己造外观，直接复用设计系统的分隔条。

实现（`rail.rs`）：

- **把手本体**：`gpui_component::resizable::resize_handle`——组件库为「应用侧栏这类
  没有 ResizablePanelGroup 拥有的边缘」准备的独立把手，外观渲染器与分栏分隔条
  （`h_resizable` 的分隔线）**同一份**：一条发丝线 + 悬停时冒出的小胶囊，胶囊随
  Idle → 悬停 → 按住 → 拖拽逐档变长变实（20/0.35 → 28/0.6 → 44/0.9），过渡由
  组件自己做。此前手画的三档 div 版已删除。
- **摆位**：把手横跨边界（默认跨骑，不 `inside`），容器左沿 = 栏宽 − 1，带子按
  「左沿 −4、宽 9」自己骑上去——线压住侧栏右边框，内外各探 4px。必须放侧栏
  **外侧**：压在侧栏里的那半会被侧栏滚动条吃掉按下（滚动条 deferred 绘制、悬停即
  浮现，P-001），探出去的那半才是真能按下的地方。
- **按下位置**：把手带遮挡（`occlude`），祖先的按下监听在按下点 `is_hovered` 为假；
  `on_drag` 构造器拿到的指针偏移只喂拖拽预览，落点读到的是渲染时的原始载荷，
  改不了。解法：把手之上再盖一层**不遮挡**的透明探测层收 `on_mouse_down`——
  它在把手之上、又不挡别人，自己收得到按下，把手也照常启动拖拽。
- **宽度换算**（`rail_width_for`，纯函数有单测）：起点宽度 + 位移，按三条收口——
  静态范围 240..=800（`loommd-config`）、静态下限、正文保底 540（窗口宽 − 540；
  窄窗时下限优先）。拖到最右停在 800，拖到最左停在 240。
- **落盘**：`config.sidebar_width`（新配置项，`load` 时按范围 clamp）。拖动期间不写盘，
  每次移动重置一个 350ms 的防抖任务（drop 取消旧任务），静置即落盘——不依赖
  `mouse_up`（可能落在窗口外）。位移监听挂在根节点 `on_drag_move`（capture 阶段，
  指针拖出把手后只有根始终在指针底下）。
- **范围**：只有主页侧栏可拖；设置页左栏恒 280（Q-020 的弹簧收放不涉及宽度）。

自验（真机实测）：拖 100px 后 `config.json` 的 `sidebar_width` 精确 +100（280 → 380）；
拖窄撞下限停在 240，边界像素 = 248（客户区原点 + 240）逐像素吻合；悬停把手出现
胶囊、光标转 col-resize（`GetCursorInfo` 句柄比对）。

风险 / 待定：

- 拖动是逐帧改正文起点的，预览态长文档每帧全量重排（Q-019 的 52ms/帧问题在拖拽
  同样存在）——目前拖拽手感可接受；真卡了再把拖拽期间的正文重排降频。
- 探测层叠在把手之上但不遮挡：若未来把手内部行为依赖「自己是命中顶层的」，这层
  会造成隐性冲突，届时改为把手暴露按下回调。
