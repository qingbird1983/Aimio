# 方案：Q-201 统一浮层宿主与编辑辅助面板浮层化

- 状态：Q-201-A / Q-201-B 均已验收封存（2026-12-26 所有者实机通过；安装版已重建，0.1.0 未升）
- 日期：2026-12-26
- 关联：[调研 34](../research/34-ui-audit-settings-editor-overlays.md) ·
  [组件标准 §5/§9](../ui/component-standards.md) ·
  [编辑功能闭环总表](../ui/editing-flow-checklist.md) ·
  [roadmap](../roadmap/00-roadmap.md) · [Q-200 方案](q-200-editing-flow-closed-loop.md)
- 何时读：下一轮实现编辑辅助面板/查找替换浮层化前。

## 1. 为什么选 Q-201

- Phase-23 已验收封存，看板无在途任务；Backlog §3.1 中只有 Q-201 被明确标为「下一轮首项」。
- 它修的是已开放入口的可见缺陷：打开面板时正文被顶动、滚动偏移变化、退出协议不一致；查找条还会压缩编辑区。
- Q-204 的统一动效迁移依赖统一浮层宿主，先落 Q-201 才能避免各面板各接一套。
- 其他候选不并在本轮：Q-205/Q-206 是动作/CLI 新能力，体量大且不阻塞当前编辑体验；
  并行偶发失败三例、长函数清理适合独立专项；§3.3 均为带触发条件的顺延项。

## 2. 现状盘点（据 Phase-22/23 后的代码）

| 现有占正文流的条 | 位置 | 现状 |
|---|---|---|
| 链接编辑条（`links.rs`） | 三块编辑辅助条按顺序在编辑滚动区之前渲染，均为普通流 `.flow().w_fill()` | 链接浮层已移除，Ctrl+K / 右键新建/编辑仍走顶部条 |
| Callout 头部条（`callout_bar.rs`） | 同上 | 类型 + 标题；与语言条共用 `bar.rs::overlay_input_bar` 骨架 |
| 代码语言条（`lang_bar.rs`） | 同上 | 输入围栏语言 |
| 查找替换条（`editor/find_replace.rs` 共享外壳） | 富编辑底部 / 源码编辑列底部 | 富编辑与源码页共用一个外壳，替换展开占第二条流 |

- 调研 34 原列的行内图片/引用图条已在 Phase-22 取消（C04 顺延另开版），不纳入本轮；
  roadmap/checklist 保留的旧描述在确认后按本表现状修订。
- 三条辅助条的状态与事务（`LinkEdit`/`CalloutEdit`/`LangEdit`，`finish_overlay_bar`、一步撤销、
  `rich_editor.refocus`）已闭环，本轮只换承载方式，不改业务结果。

## 3. 范围拆解（两轮，Q-201 名下）

### Q-201-A（下一轮）：统一锚定浮层宿主 + 三条编辑辅助面板

1. **标准先行**：在 `component-standards` §5/§9 补「锚定输入浮层」条目与关闭/回焦契约
   （见 §4），登记宿主 owner；调研 34 的 G-01 届时标「已定」。
2. **一个新公共宿主**：建议 `crates/aimio-app/src/ui/anchor_overlay.rs`（跨 `richtext/` 与 `editor/` 使用），
   只服务「锚定输入型浮层」。宿主负责几何与协议，调用方保留业务状态、校验、事务、撤销与面板内容。
3. **迁移三条**：链接编辑、Callout 头部、代码语言。链接保留字段/应用/取消/移除与一步撤销；代码语言保留
   字段/应用/取消；Callout 按所有者验收反馈（2026-12-26）改为点击头部即出 5 项预设下拉（图标 + 当前勾选），
   点选即应用（保留原标题/一步撤销，不再有标题输入与“无”项）。删除它们在根列的流内渲染位置。
4. **测试与验收**：见 §6、§7。通过所有者实机验收后重建安装版（0.1.0 不升）。

### Q-201-B：查找替换条迁同一宿主（已验收封存，2026-12-26）

- 富编辑与源码页共用外壳；贴编辑区右上角，不跟随选区，展开替换行仍为浮层的一部分。
- 收 F01/F02 相关缺口（无结果态、外点关闭、回焦）。
- 不改变业务语义与快捷键；实施落点与自验见 §9。

### 明确不做

- 行内图片编辑表单（C04 顺延，另开版）；已删除的链接浮层不恢复。
- 菜单/下拉/右键/三点面板、模态弹窗不迁入本宿主（留 Q-204 统一）。
- 不接入非文本控件焦点/按钮体系（G-02/G-03/G-04）与高亮平滑游走（Q-204）。
- 不改变链接、Callout、代码语言的业务语义与快捷键。

## 4. 宿主契约（Q-201-A）

**类型边界**：只覆盖锚定输入浮层（popover）；菜单、下拉、模态继续走各自现有入口。

- **输入**：锚点窗口矩形（由各面板从当前 `LaidDoc`/`Scene` 取：链接=选区/光标矩形，
  Callout=`Scene` 头部 `CalloutEdit` 命中区的下缘（下拉沿左缘对齐，不盖住点击位置），代码语言=代码块顶部；
  取不到时回退到编辑区顶部锚点）、宽高约束、是否初始聚焦。
- **几何**：默认锚点下方 4px；下方空间不足翻到上方；左右 clamp 到窗口内，四周留 4px；
  最大高度不越窗；窄窗收窄宽度（不低于最小宽）；锚点来自内容坐标，滚动时按当前帧重算跟随。
- **视觉**：`surface` 底、1px `border`、`theme.radius_lg`、`shadow(16, 4, theme.shadow)`、内边距 6~12；
  颜色/字号/图标走 token；亮暗随主题。
- **交互**：
  - 打开：进入走 `panel` 动效；`reduce_motion` 直显；取初始焦点（原 `take_focus` 语义）。
  - 外点：全屏透明遮罩接住点击 → 取消关闭，**不穿透**到正文，回焦编辑器。
  - Esc：统一由宿主消费 → 取消关闭并回焦。
  - 提交成功：调用方执行原事务 + `after_edit`（一步撤销）+ 回焦，关闭面板。
  - 提交失败：保持打开并给现有错误提示（toast），不丢输入。
  - 取消：清 `pending`（沿用各面板现行为），不写文档。
  - 面板互斥：沿用各 `open` 清其它面板；切换文档/锁回阅读时关闭并清状态。
  - 关闭后回焦：统一回编辑画布（`rich_editor.refocus`）；焦点在面板内可达（链接/语言输入按 Tab 顺序；
    Callout 预设行用 ↑↓/Home/End/Enter/Space，当前项初始获焦），1px accent 焦点环。
- **不占流**：浮层在正文画布之后 overlay 绘制；打开/关闭/切换时不改变正文块顶坐标、滚动偏移和滚动区高度。

## 5. 后端归属判定

- 浮层定位、翻上/clamp、遮罩、关闭与动效是 UI 呈现与平台适配，归 `aimio-app` 的通用 UI 组件；
  不新增 `aimio-markdown` 接口。
- 链接上下文、Callout 头部解析、代码语言写入和一步撤销仍在 `aimio-markdown::document` 既有入口；
  本轮不把业务搬进 UI 宿主。

## 6. 实施步骤（Q-201-A）

1. **先读后设计**：按技能读 cpui 官方浮层/遮罩/焦点/动效文档，查 Winc/plinth 同类浮层先例（只读思路/按许可参考）；
   对照现有数学浮层、选区工具栏。
2. **宿主 + 标准**：落 `anchor_overlay`（几何计算可单测 + 渲染 + 遮罩/Esc + 动效）；同步 `component-standards`。
   回归：窗口四角翻上/翻转、窄窗 clamp、点外不穿透、Esc、`reduce_motion` 直显。
3. **迁三条**：`links.rs`、`callout_bar.rs`、`lang_bar.rs` 改调宿主；`bar.rs` 只留字段/动作行/锚点/收尾；
   链接/语言保留字段与页脚，Callout 改 5 项预设下拉（复用 `menu_item_row`，点选即应用）；删旧流内调用
   （`richtext/mod.rs` 滚动区前的三次渲染）。
4. **测试**：
   - Harness 几何：三个入口打开前后正文首块 y 与滚动偏移不变；底部锚点翻上；窄窗不越界。
   - 交互：外点/Esc 取消并回焦且不穿透；提交成功一步撤销；提交失败保持；面板互斥；亮/暗各一张。
   - 原功能回归：链接新建/编辑/移除、Callout 预设切换（鼠标/键盘/右键/保留原标题/Esc）、语言写入。
   - 结构守卫：禁止这些条再以根列/滚动区前的普通流方式出现；引用唯一宿主入口。
   - 门禁：`cargo fmt --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
     `cargo test --workspace --locked`、`check-size`、`check-secrets`。
5. **验收**：所有者实机按三条入口各走一次（打开不位移 → 修改/预设选择 → 应用/取消 → 撤销/回焦）；
   通过后构建安装版，版本号不动。

## 7. 已确认口径（2026-12-26 所有者同意）

1. 先做 Q-201-A（三条编辑辅助面板）；查找替换单列 Q-201-B 紧接下一轮。
2. 外点/Esc = 取消关闭并回焦编辑器，外点那一下不穿透正文（与现有数学浮层一致）。
3. 宿主只收「锚定输入浮层」；菜单/下拉/右键/模态不迁，留 Q-204。
4. 查找条在 B 轮贴编辑区右上角，不跟随选区。

已按上述口径实现并更新 roadmap、`component-standards`、`editing-flow-checklist`；2026-12-26 所有者实机验收通过，
安装版已重建（`dist\aimio-md-0.1.0-setup.exe` 8,355,585 B，0.1.0 未升）；Q-201-B 为下一轮首项。

## 8. Q-201-A 实现落点与自验（2026-12-26）

- **统一宿主**：`crates/aimio-app/src/ui/anchor_overlay.rs`——`prime` 每帧推进三类入场进度
  （`motion::panel`，关闭态也推进，下次打开从 0 淡入）；`show` 用 cpui 官方
  `Place::Anchored { side: Bottom, align: Center }`（下拉列表走 `show_aligned(..., Align::Start)` 左对齐；下方优先、放不下翻上、4px 窗口避让）+
  全屏透明 `Place::Fill` 遮罩吃掉外点 + 统一消费 Esc；失败保持/提交/取消/事务全部留给调用方。
- **接线**：新增 `crates/aimio-app/src/richtext/panels.rs`（布局前 prime；正文与其余覆盖层之后按
  面板算锚点并渲染）。`links.rs` 锚点取选区包围盒/光标行；`callout_bar.rs` 取 `Scene` 头部命中下缘并左对齐；
  `lang_bar.rs` 取所属块顶。Callout 下拉复用 `ui::menu_system::menu_item_row`（图标/勾选/菜单行），
  点选或 Enter/Space 即应用、保留原标题；去掉标题输入与“无”项。
  `bar.rs` 只保留字段/动作行/块锚点/收尾协议。三条面板从 `richtext/mod.rs` 的流内顶部渲染删除。
  链接/Callout/语言 `open` 互清其它持续面板；面板打开时不画链接悬停气泡（见 P-069）。
- **自验**：
  - `richtext/tests_q201.rs`（4 条）：链接面板不位移不改滚动/外点不穿透不改选区/Esc 回焦；
    Callout 与代码语言不位移不改滚动；底部锚点翻上且不越窗；三条面板互斥。
  - `tests/q201_guard.rs`（2 条）：三条面板必须走 `anchor_overlay` 宿主、`richtext/mod.rs` 不得回潮
    `render_bar`；链接悬停气泡在面板打开时停显（P-069）。
  - 回归：原 `m1b`（链接全部链路）、`m2b`（Callout 预设：鼠标点选/↓+Enter/右键/保留原标题/Esc）、
    `m1c`（代码语言/菜单）、`m1a`（查找）通过。
  - 门禁结果见 CHANGELOG / CONTEXT；所有者 2026-12-26 实机验收通过，Q-201-A 封存；安装版已重建（8,355,585 B，0.1.0 未升）。

## 9. Q-201-B 实现落点与自验（2026-12-26）

- **宿主**：`ui/anchor_overlay.rs` 增 `AnchorOverlayKind::Find`（动效键 `anchor-overlay-find`）与
  `show_top_end(ui, pane, width, progress, children)`——锚点 `Rect::new(pane.x, pane.y, pane.w, 0)`、
  `Side::Bottom`、`Align::End`，贴编辑区右上角；`show`/`show_aligned`/`show_top_end` 共用私有
  `show_anchored`（外点遮罩、Esc、4px 窗口避让、入场 `panel` 淡入不变）。宽度改成
  `find_bar_width(replace_open)`：收起 460、展开 800——给计数（含截断 `+`）与英文文案留余量，
  行内 `ui.spacer()` 把关闭按钮顶到浮层右缘；已知取舍：窄窗（约 < 850px）会被宿主夹到窗宽-8，
  一行内容可能挤出，源码内有 `ponytail:` 注释记升级路径（fit-content + 计数预留槽）。
  自验：`crates/aimio-app/src/richtext/tests_q201_find.rs` 三条 Harness 测试（视角锚在编辑视口而非内容画布）：
  ① 富编辑浮层贴编辑区右上角、正文滚动 1500px 时控件位置不动、外点只关浮层并回焦且不改正文/选区/滚动；
  ② 展开替换后两输入同一行、右缘仍钉右上角、无结果计数显示 0、Esc 关闭回焦、继续键入直接写正文；
  ③ 源码浮层贴编辑区右上、滚到中部后打开/关闭回焦不把源码拉回文首、外点关闭并回焦、源码滚动偏移保持。
- **富编辑**：`richtext/find.rs::render_overlay(app, ui, pane, progress)` 在 `panels::render` 之后调用；
  `panels.rs` 的 `PanelFades` 增 `find: f32`（`prime(Find)`，每帧推进，关闭态归 0）；`richtext/mod.rs`
  删流内 `find::render_row`，`scroll_resp.rect()` 作 pane，`#[cfg(test)] view_rect` 供测试取视口。
- **源码**：`editor/view/mod.rs::render_editor_pane` 每帧 `prime(Find)`，删底部查找条列；
  `app.editor_response.rect()` 作 pane 调 `find_replace::render_overlay`；`close_source_find` 关面板并置
  `source_editor.refocus`；`aimio_editor::EditorState` 增 `refocus`/`refocus_scroll`，
  `render_source_editor` 回焦时记当前滚动偏移，下一帧先恢复该偏移（cpui `ui.focus` 把大画布当超大目标
  滚入视口会拉回文首，用一次性恢复抵消；不改 cpui 快照）。
- **共享外壳**：`editor/find_replace.rs`：`render_find_bar` 去掉自绘底色/内边距/`bar_focused`/自查 Esc（宿主统一消费），
  行 `w_fill`；`FindBarState` 去 `bar_focused`；`FindState`/`FindEdit`（编辑器后端）去 `bar_focused`、留 `focus_query`；
  源码 Ctrl+F/Ctrl+H 打开时置 `focus_query`，关闭时清 open/replace_open/focus_query 并回焦。
- **回归**：`richtext/tests_m1a.rs` 更新一处——外点画布现在会关闭查找条（Q-201-B 新语义），继续替换前
  重开替换行；`m1a` 5 条、`q201` 7 条、`aimio-app --lib` 350 条、全量门禁结果见 CHANGELOG / CONTEXT。
- **验收**：所有者 2026-12-26 实机验收通过，Q-201-B 封存；安装版已重建（`cargo build --release -p aimio --locked` 4m48s → `ISCC.exe installer\aimio-md.iss` 4.67s → `dist\aimio-md-0.1.0-setup.exe` 8,361,535 B @ 2026-12-26 21:35:22，0.1.0 未升）。
