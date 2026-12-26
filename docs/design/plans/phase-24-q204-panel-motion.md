# 方案：Phase 24 Q-204 后续迁移——面板进出动效统一

- 状态：所有者实机验收通过（2026-12-26）；安装版已重建（0.1.0 未升）；自验见 §7
- 日期：2026-12-26
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3/§4 · [动效标准 §3/§6](../ui/motion-standards.md) · [组件标准 §5](../ui/component-standards.md) · [Q-201 方案](q-201-unified-overlay-host.md)
- 何时读：接手 Q-204-A 面板进出动效统一（任务认领、实现、验收）时

## 1. 目标

Q-204 统一标准后续迁移的第一批落地：菜单面板、弹层列表、选区工具栏与自绘模态的开/关从瞬显瞬隐改为统一的 `motion::panel` 过渡——`opacity = progress` 淡入淡出 + `motion::slot(progress, 4.0)` 的 4px 滑入，自绘模态遮罩随同淡入，关闭反向播放，`reduce_motion` 直显——且不改变任何指针命中与键盘语义。

- 给谁用：Aimio-MD 全部用户（界面动效一致性）。
- 解决什么问题：标准已立、`motion::panel` 已存在且 `quick_open`、锚定输入浮层已接，但菜单/下拉/浮动工具条/查看器仍是瞬显，开关跳变与已接面板不一致；`motion::slot` 仍挂着 `#[allow(dead_code)]` 无真实调用方，「标准立了代码没落地」。

## 2. 范围

### 做

- **菜单面板**（`ui/menu_system.rs` + `ui/menu_panel.rs`）：顶栏下拉、右键/三点菜单、二级子菜单的进出场走 `motion::panel`（opacity + 4px 滑入）；既有全屏透明遮罩保持透明，只接外点。
- **弹层列表**（`richtext/popup_list.rs`，选区工具栏转换下拉 / 斜杠菜单共用）：面板进出场 `motion::panel`（opacity + 4px 滑入）。
- **选区工具栏**（`richtext/selection_toolbar.rs`）：工具栏自身的进入/退出 `motion::panel`（opacity + 4px 滑入）；转换下拉沿用弹层列表口径。
- **自绘模态**（`preview/lightbox.rs` 图片/图表查看器）：遮罩 `scrim` 底色与面板 opacity 随同一进度淡入（全屏模态只淡入、不做 4px 位移），关闭反向。
- **关闭反向（先播后清）**：各类面板的关闭从「立即清空状态」改为「先进入关闭态播完进度再清业务状态」；清空后下次打开从 progress=0 重新播（标准 §4）。
- **自验**：`reduce_motion`（`theme.motion == 0`）直显直隐；Harness 断言动效进度与 reduce_motion；所有者实机目测开关。

### 不做（明确排除）

- 不改任何指针/键盘行为：点击命中、外点关闭、Esc 优先、焦点归还、菜单键盘导航与子菜单交互保持现状（Q-201 验收口径不动）。
- **统一浮层宿主 G-01 不并入菜单/下拉/模态**（评估结论见 §3）；宿主维持只收锚定输入浮层。
- 不做 `motion::glide` 高亮/光标平滑、分段/导航/列表选中高亮游动、侧滑面板（SideSheet）接 `panel+slot`、白名单内手写 `animate_with`（侧栏树折叠、阅读滚动）迁入 `motion` 出口、组件阶梯逐项评估、截断 tooltip/aria 标签/颜色 token 守卫——留在 §3.1 backlog，后续轮次逐项取。
- 原生 `ui.dialog` 系弹窗（未保存确认、重命名/删除、存储确认、供应商编辑/新增等）已由 cpui 内建动效承接，本轮不动。
- 不改动效时长/曲线，不改 `panel`/`slot`/`glide` 既有签名。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 统一入口与规格 | 全部经 `motion::panel(ui, key, open)` 取 0..1 进度（时长 `panel_seconds` = `theme.motion × 5/3` ≈ 0.2s 由预设内定）；视觉 = `opacity = progress` + 位移 `motion::slot(progress, 4.0)` 沿面板进入方向滑入 | 时长/曲线唯一真源在 `ui::motion`；符合动效标准 §3「面板至少 opacity，4px 位移可选」；`theme.motion == 0` 时 `animate_with` 直达终态，`reduce_motion` 自动直显 |
| 关闭反向：先播后清 | 关闭动作（`close_menu` / `dismiss` / 关下拉与转换 / 关查看器）标记进入关闭态：保留面板与遮罩内容按 `panel(..., false)` 推进度，归零后清业务状态；关闭态只推进视觉，不接鼠标/键盘 | 标准 §4 要求关闭后状态清空、每次打开从 progress=0；现有 `end_frame` / `close_menu` 立即 `take` 会让 `panel(false)` 没有渲染帧可播 |
| 遮罩口径 | 既有的全屏透明遮罩保持透明（只接外点，不随进度变色）；仅自绘模态的 `scrim` 底色随同一 progress 淡入淡出，关闭后归零 | 透明遮罩是交互接点不是视觉层；自绘模态的遮罩才属于视觉淡入 |
| 统一浮层宿主 G-01 | 评估结论：**本轮不并入**。宿主 `anchor_overlay.rs` 契约是外点/Esc=取消并回焦编辑器、始终贴锚点；菜单有键盘导航/子菜单/指针保持，弹层列表与选区工具栏是复用组件/瞬态组合，模态不锚定。强行并入要给宿主加多套行为开关。本轮各面板只共享动效预设 `motion::panel`/`slot` | 并入是行为协议重构而非动效统一，风险大、收益低；Q-201 已定「宿主只收锚定输入浮层」 |
| 死代码收口 | 接入后 `motion::slot` 成为真实调用方，去掉 `#[allow(dead_code)]` 与「Q-204 接入时用」注记；`glide` 因未纳入本轮保留标注 | 出口函数只留真实调用方；避免「标准立了代码没落地」 |

> 详细取舍过程见看板决策日志 §4（此处只留结论）。

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Q-204-A | 菜单面板 / 弹层列表 / 选区工具栏 / 自绘模态统一 `motion::panel` 进出场（opacity + 4px 滑入、遮罩淡入、关闭反向、`reduce_motion` 直显） | Harness 断言进度与 `reduce_motion` 直显 + 所有者实机目测 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

- [x] A1 菜单系统（2026-12-26 所有者实机验收通过）：打开顶栏下拉/右键/三点菜单时面板淡入并自 4px 滑入落位（约 0.2s）；关闭时反向淡出后消失；二级子菜单同样生效；键盘导航、Esc、外点关闭与焦点归还与改造前一致。
- [x] A2 弹层列表与选区工具栏（2026-12-26 所有者实机验收通过）：选区工具栏出现/消失与转换下拉开关为统一淡入/滑出；斜杠菜单（共用 `popup_list`）开关一致；点击命中与选择结果不变。
- [x] A3 自绘模态（2026-12-26 所有者实机验收通过）：图片/图表查看器打开时遮罩与内容淡入（全屏模态只淡入不位移），关闭反向；关闭后立即再开从 0 起播，无残留。
- [x] A4 `reduce_motion`（2026-12-26 所有者实机验收通过）：打开「减少动效」后上述开关均瞬时到位（无残留渐隐/状态卡住）。
- [x] A5 全量门禁（2026-12-26 自验通过）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast` **1245 通过 0 失败 1 ignored**（107 targets）；`scripts/check-size`、`scripts/check-secrets` 通过。
- [x] A6 所有者实机目测通过（2026-12-26）；安装版已重建：`cargo build --release -p aimio --locked --offline`（3m51s）→ `ISCC.exe installer\aimio-md.iss`（4.625s）→ `dist\aimio-md-0.1.0-setup.exe` **8,364,075 B**（2026-12-26 22:58:18，0.1.0 未升）。

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 关闭态保留面板期间误触：状态已标记关闭但面板仍在淡出 | 风险 | 关闭态只渲染不接输入（吞掉命中/沿用原外点遮罩）；Harness 断言关闭态点击无效 |
| 菜单频繁重开（同 key）时进度不归零或串用 | 风险 | 每类面板独立动效 key，弹出类按实例区分；验收 A1/A3 覆盖「关了马上再开」 |
| 淡出期间与业务副作用（回焦编辑器、清 pending、提交/取消）的时序冲突 | 风险 | 业务副作用保持在关闭动作发生时刻执行，仅视觉延迟清理；各调用方按现状行为回归 |
| 外部逻辑依赖关闭即 `open` 为 false | 风险 | 关闭态用独立字段承载淡出内容，`is_open` 等查询仍立即为 false，不改变外部读到的开关状态 |
| `popup_list` 调用方不止一处（转换下拉、斜杠菜单等） | 风险 | 进度 key 由调用方传入或按用途区分，避免互串；实现轮逐调用点核对清单 |
| 本轮不并入 G-01 后，菜单/下拉/模态仍各有宿主 | 待定 | 2026-12-26 评估暂不并入；若后续要求统一宿主，另立项重评（不在 Q-204-A 内顺手做） |

## 7. 实现落点（2026-12-26）

| 文件 | 落点 |
|---|---|
| `ui/motion/mod.rs` | `slot` 去掉 `#[allow(dead_code)]`（真实调用方接入）；`glide` 保留标注 |
| `ui/menu_system.rs` / `ui/menu_system_controls.rs` / `ui/menu_panel.rs` | `OpenMenu` 增 `closing`/`entered`；`close_menu` 仅标 `closing` 并先还焦点，`render_open` 在 `motion::panel(("menu-panel", key), !closing)` 归零后才清 `open`；`is_open` 立即 false；`MenuPanelWidget` 加 `progress`/`slide`（向下 4px）/`interactive`；二级子菜单独立键 `("menu-sub", key, index)`；淡出中不接悬停/点击/键盘/子菜单切换，`entered=false` 首帧先以 0 喂键预热；开合状态控制移入 `menu_system_controls.rs` 守 600 行 |
| `richtext/popup_list.rs` | `Row` 可克隆，新增 `Snapshot`（x/y/width/rows/selected/first/viewport_h）；`render(ui, &snapshot, progress, interactive)` 统一 `.opacity(progress).offset(0, slot(progress, 4.0))`；`interactive=false` 时不派发点击/按下 |
| `richtext/selection_toolbar.rs` | `ToolbarState` 增 `bar: Option<BarSnapshot>`（几何、激活态、转换按钮矩形）；`draw_bar` 按进度绘制，`interactive=false` 时按钮不 `focusable`、不绑键、无 hover/tooltip、不响应激活；工具栏不可见/无选区时走 `fade_bar_out` 按快照淡出；转换下拉复用 `popup_list::Snapshot` 淡出 |
| `richtext/slash_menu.rs` / `richtext/state.rs` | `RichEditorState` 增 `slash_shown`/`slash_closing` 快照；关闭后重绘淡出；无快照每帧以 0 预热 `"slash-popup"` |
| `preview/lightbox.rs` | `Lightbox` 增 `closing`；根遮罩 `.bg(scrim()).opacity(progress)`（键 `"lightbox"`）；`is_open` 立即 false；未打开分支每帧以 0 预热；关闭先播后清（归零才 `open = None`）；淡出中滚轮/拖动/按钮/遮罩点击不生效 |
| 测试 | `ui/motion/mod.rs::tests::panel_progress_animates_and_is_immediate_without_motion`；`ui/menu_system_tests.rs` 增 `menu_enter_and_exit_use_panel_motion_and_ignore_input_while_fading`、`menu_close_is_immediate_when_motion_is_disabled`；`richtext/tests_m1c.rs` 增 `selection_toolbar_enter_and_exit_use_panel_motion`（`richtext/tests.rs` 增 `open_document_with` 支持开动效的 Harness） |
| 自验口径 | 动效为动态行为，静帧 `shot` 不适用（末帧与改前一致）；以 Harness 虚拟时间断言进度中间态/关闭淡出/淡出中不响应/`reduce_motion` 直显，再加所有者实机目测（§5） |
