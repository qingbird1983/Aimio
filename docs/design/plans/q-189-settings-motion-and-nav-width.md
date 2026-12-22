# Q-189 方案：设置页进出场接入页面转场 + 导航宽度快照

- 状态：已实施（2026-12-23 所有者实机验收通过）
- 日期：2026-12-23
- 关联：[Q-146 页面转场](q-146-page-transitions.md) · [页面转场骨架](../../../crates/aimio-app/src/gallery/transition.rs) ·
  [术语表](../../glossary.md) · [pages.md](../ui/pages.md) · [ADR-0010](../adr/ADR-0010-sidebar-sections-and-custom-tree.md) ·
  [ADR-0018](../adr/ADR-0018-gated-sidebar-sync-and-library-roots.md) · [standards/10](../standards/10-ui-delivery.md)
- 何时读：改设置页进入/返回动效、设置页左导航或返回入口宽度、`gallery/transition.rs` 或 `root` 页面分层之前

## 1. 背景与目标

所有者 2026-12-23 要求：

1. **设置页的进入与返回改用「页面转场」**（也就是宫格页进入/返回所用的那套动效组件；术语见
   [glossary.md](../../glossary.md)：页面转场，口语「进出场动效」）。直接接入现有
   `gallery/transition.rs` 转场骨架，不另造就 **出现/消失状态机** 或新的进出场状态机/时长/曲线。
2. **设置页左导航（侧栏）宽度永远按进入时的页面主侧栏宽度来定**。现状固定
   `SETTINGS_NAV_WIDTH = 280`，返回入口宽 252 也写死，与主侧栏拖宽后的实际宽度脱节；
   待办「设置页返回入口宽度自适应」即指此项。

### 1.1 实现前现状核对（术语与根因）

- 宫格页的进出场效果在本仓的正式名称是 **页面转场（page transition）**：由
  `gallery/transition.rs`（场景无关转场骨架）+ `gallery/snapshot.rs`（视图键/主区矩形/快照）实现；
  方向档 Enter（进入 360ms）/ Exit（返回 340ms）/ Switch（平级或跨表面 280ms）；目标
  `Target::Live`（旧画面位图淡出盖在实时新页上）或 `Target::Snapshot`（新画面位图进场）；
  旧/新画面不能快照时按 Q-146 的降级路径走；`reduce_motion` 直接切页。
- 设置页**此前没有接入页面转场**：`snapshot::view_key` 对 Settings 返回 `ViewKey::none()`、
  `can_capture` 对 Settings 为 false、`title_bar::root` 在 Settings 时跳过 `render_over`、
  `app::ui` 在 Settings 时调用 `transition::cancel_all`。
- 现在看到的设置页“侧滑”是另一回事：`title_bar::root` 始终按
  `placeholder = sidebar_width * presence("sidebar").share` 给主区让位，`main_column` 排在占位后。
  进入 Settings 时 `sidebar = main_view != Settings && …` 翻为 false → `presence("sidebar")`
  从 1→0（约 0.2s）→ 占位 280→0 → `main_column` 里的设置页（左导航 + 右栏）从 x=+280 滑到 0
  （右→左）；返回时占位 0→280（左→右），主侧栏面板同时从左滑入。它是初版 `root` 布局与侧栏
  `presence` 的顺带联动，不是专门的设置页动效，也没经过页面转场组件；全场只有设置页触发，
  因为只有它会把 `main_view` 切到 Settings 翻转该判定。`settings::render` 里的
  `presence("settings-nav")` 只负责设置页内手动开合左导航的收展，不负责进入/返回。

范围：覆盖所有进入入口（侧栏底部设置、Settings 快捷键 `toggle_settings`、空态/菜单
`open_settings`）与所有返回路径（左下返回按钮 `close_settings`、再次触发 Settings 快捷键）；
覆盖从任意主视图（主页 / 资料库根 / 宫格 / 列表 / 文档等）进入与返回。
不覆盖：设置页改独立窗口（backlog 顺延项）；设置页内部各分区布局与内容；主侧栏自身拖宽/落盘/
开合动效；设置分区间切换动效；不做设置页离屏快照。

## 2. 交互与行为口径

### D1 逻辑状态立即切换，转场只影响呈现

- `open_settings` / `close_settings` / `toggle_settings` 的 `main_view` / `settings_return`
  逻辑与现状一致、**立即生效**：进入即 `main_view = Settings`；返回即恢复 `settings_return`。
  转场在途期间快捷键/菜单仍按逻辑 `main_view` 判定。
- 返回后的点击、快捷键、既有测试状态断言因此不变；快速连点沿用转场骨架的接棒槽/降级规则。

### D2 导航宽度快照（进入时定，会话内不变）

- App 新增瞬态字段 `settings_nav_width: f32`（初值 `SIDEBAR_WIDTH_DEFAULT = 280`）。
  每次 `open_settings()` 真正从非 Settings 切到 Settings 时记录
  `settings_nav_width = clamp_sidebar_width(app.sidebar_width)`（240..=800）。
- 设置页会话期间（进入转场、停留、返回转场）左导航宽度、返回入口宽度、显示阈值
  **只读 `settings_nav_width`**，不读固定 `SETTINGS_NAV_WIDTH`，也不读后续 `app.sidebar_width`；
  退出不写回主侧栏宽度/配置，返回后主侧栏仍用自身 `app.sidebar_width`。
- 落点：
  - 左导航外层 `w(settings_nav_width * presence_share)`、内层 `w(settings_nav_width)`（设置页内
    手动侧栏开关的收展做法不变）。
  - 返回入口（左下）`w(settings_nav_width - NAV_PAD_X * 2)`，`left(NAV_PAD_X)` 不变；默认 280 时
    仍为 252，与 `sidebar_standard` 测试锁定现行标准一致。
  - 内容列仍 `SETTINGS_CONTENT_WIDTH = 720` 居中、`24/40/60` 内边距、顶部行 `pl(12 / 80)` 不变。
  - 左导航显隐改用 `settings_nav_visible(window_width)`：与 `sidebar_visible` 同结构，仅宽度项换
    `settings_nav_width`（`sidebar_open && !sidebar_auto_hidden && window_width >=
    settings_nav_width + SIDEBAR_MIN_MAIN`）。
- 进入时主侧栏不可见（用户关闭侧栏 / 窄窗自动收起）：快照仍取 `app.sidebar_width`；设置页左导航
  按 `settings_nav_visible` 隐藏、返回入口仍在左下（现状）；若在设置页内用左上侧栏开关打开，
  导航以快照宽度展开（不是 280）。窗口缩放越阈值仍按现有 `settings-nav` Presence 收展。
- 越宽的主侧栏会让设置导航同步变宽（直到 800），内容区相应变窄；按所有者口径不另设封顶。
- 删除固定 `SETTINGS_NAV_WIDTH` token（仅此一处使用）；默认值引用 `SIDEBAR_WIDTH_DEFAULT`。
- 与转场的配合：设置页左导航宽度 = 进入前主侧栏宽度，切到设置页时左栏宽度不跳变；实现完成后
  backlog「设置页返回入口宽度自适应」由本条覆盖并移出。

### D3 进出场：接入页面转场骨架（`gallery/transition.rs`）

- **设置页作为可转场视图接入，但不做快照**：
  - `snapshot::view_key`：Settings → `ViewKey::new("settings")`（分区切换不改键，不触发转场）。
  - `snapshot::can_capture`：Settings 维持 `false`；`capture_state` 不为设置页新增分支。
    （设置页状态多、交互多，不做离屏快照；沿用 Q-146 既有降级表。）
  - 移除四处排除：`app::ui` 不再在 Settings 时 `cancel_all`；`title_bar::root` 不再跳过
    Settings 的 `render_over`；`main_column` 的 Settings 分支接入 `live_content_opacity`
    （旧画面不可快照时实时新页淡入）；`snapshot::main_rect` 在 Settings 时按主区口径
    （顶栏以下、主侧栏占位之外/页面主区）计算，供返回时新画面快照区域使用。
- **方向与目标**（复用骨架既有算法与降级表，不新增分支档位）：
  - 进入设置：`Dir::Enter`；新画面设置页不可快照。
    - 旧视图可快照（主页 / 资料库根 / 宫格 / 列表）→ `Target::Live`：旧画面快照淡出/缩放，
      盖在实时渲染的设置页上。
    - 旧视图不可快照（文档）→ `Target::Live`（old=None）：实时设置页内容按
      `live_content_opacity` 淡入。
  - 返回原视图：`Dir::Exit`；旧画面设置页不可快照。
    - 返回视图可快照（主页 / 资料库根 / 宫格 / 列表）→ `Target::Snapshot`（old=None）：
      新画面快照单向进场（Exit 档缩放 1.09→1），盖在主题底色/主区上。
    - 返回视图不可快照（文档）→ `Target::Live`（old=None）：返回页实时内容淡入。
  - 时长/曲线/透明度错峰/失败降级/连点接棒全部沿用骨架现值（Enter 360 / Exit 340ms，
    ease_out_cubic / `spring_curve` / smoothstep），`reduce_motion` 直接切页；不新增时长档、
    不新写状态机、不改 `third_party/cpui`。
- **转场启动**：设置页入口/返回是离散动作（点击/键盘快捷键），在改变 `main_view` 前由
  `snapshot.rs` 统一 helper 完成骨架的“捕获旧画面 → 武装 `Transition`”一步（等价于现有
  press 意图在 poll 的捕获动作，目标类型按上面的表选定、锚点用主区中心；旧页不可捕获时
  old=None 仍武装），随后执行 `open_settings/close_settings` 并调用 `transition::start`。
  统一 helper 覆盖：侧栏底部设置行、设置页返回入口、空态/菜单引导按钮、Settings 快捷键
  （`snapshot::{toggle,open,close}_settings_with_transition`，原 `toggle_settings` 并入 helper）；
  启动路径（`boot::offscreen`/初始直接 `open_settings`）不播转场；`reduce_motion` 直接切页、
  不捕获快照。
  在途转场按骨架现有接棒/取消规则处理；Settings 时不再调用 `cancel_all`。
- **不再保留旧的占位联动侧滑**：Settings 覆盖层脱离侧栏占位布局（见 D4），进入/返回的主区动效
  由页面转场承担；主侧栏的 `presence("sidebar")` 在设置页打开期间不再翻为 false，
  不播“侧栏收起→设置页滑动”的旧效果，返回后也不播侧栏滑入（避免与页面转场叠加）。

### D4 渲染分层（`shell/title_bar.rs` 的 `root`）

- **设置页覆盖层**：`main_view == Settings` 时，设置页（左导航 + 右栏）作为满窗固定绝对层渲染
  （`left 0 top 0 w(width) h(height)`），位置不依赖侧栏占位宽（旧侧滑根因移除）；返回时
  `main_view` 已切回，设置页层立即不再渲染（设置页不可快照，按骨架走返回页进场/淡入）。
- 绘制顺序（后画在上）：底层壳（主侧栏占位 + `main_column`）→ **设置页覆盖层**（仅 Settings）→
  页面转场位图层 `render_over`（Settings 期间也绘制）→ 主侧栏浮层面板（仅非 Settings）→
  `left_actions`（侧栏开关保持最上）→ 对话框 / 菜单 / toast 等根层覆盖物。
- **主侧栏与占位**：
  - `sidebar` Presence 的 present 只按 `sidebar_visible(width)` 判定，不再乘
    `main_view != Settings`；在 Settings 期间保持原状态（可见则留在 1），只在非 Settings 渲染
    占位/浮层面板。这样返回后主侧栏直接在原位，不播旧的滑入；设置页左导航宽度 = 进入时主侧栏宽度，
    左栏视觉不跳宽。
  - 进入转场（Settings 且转场在途）：设置页覆盖层已满窗；旧画面快照在主区淡出（Live）；底层壳
    可不渲染（被覆盖层遮住），但 `sidebar` Presence 仍每帧声明，保持状态。
  - 返回转场（`main_view != Settings` 且转场在途）：底层壳按返回视图正常渲染；`render_active`
    （Snapshot）时 `main_column` 跳过实时内容由 `render_over` 画新画面位图；`Target::Live`
    old=None 时返回页实时内容用 `live_content_opacity` 淡入；主侧栏在原位显示。
- `live_content_opacity` 需包到 Settings 的 `settings::render` 输出（改动前 Settings 分支在
  `main_column` 早返回跳过了透明度包裹）；实时淡入外层另铺不透明主题底色，避免暗色主题首帧
  露出窗口清屏白。`main_column` / `bar` / `breadcrumb` 继续只读逻辑 `main_view` 与
  `active_surface()`，不引入渲染期状态改写。
- 输入：转场在途时沿用现有根层规则（`render_over` 是绘制层不拦输入；Layer 切换期间的点击由逻辑
  `main_view` 决定）。设置页覆盖层在场时拦截底层壳输入；返回后覆盖层移除、底层按返回视图响应。

## 3. 落点清单

| 文件 | 改动 |
|---|---|
| `crates/aimio-app/src/app.rs` / `app_init.rs` | 新增 `settings_nav_width: f32`（初值 `SIDEBAR_WIDTH_DEFAULT`）；不新增动效状态字段 |
| `crates/aimio-app/src/workspace/section.rs` | `open_settings()` 记录 `settings_nav_width = clamp_sidebar_width(sidebar_width)`；`settings_nav_visible(window_width)`；`close_settings` 语义保持；`toggle_settings` 并入 snapshot helper |
| `crates/aimio-app/src/ui/tokens.rs` | 删除 `SETTINGS_NAV_WIDTH` 固定 token，注释指向快照口径 |
| `crates/aimio-app/src/settings/mod.rs` | 导航外/内层宽度、返回入口宽度、导航显隐改读 `app.settings_nav_width` / `settings_nav_visible`；布局其他常量与分区不动 |
| `crates/aimio-app/src/gallery/snapshot.rs` | `view_key` 增加 Settings → `"settings"`；`can_capture` 保持 Settings=false；`main_rect` Settings 主区口径；新增统一导航 helper（旧画面捕获 + 武装 Transition + 执行导航 + `start`；目标按 D3 表） |
| `crates/aimio-app/src/gallery/transition.rs` | 骨架算法不变（必要时仅暴露 helper 所需字段/锚点入口）；`cancel_all` 不再被 Settings 调用 |
| `crates/aimio-app/src/app.rs`（`ui`） | 移除 `active_surface()==Settings` 时的 `transition::cancel_all` |
| `crates/aimio-app/src/shell/title_bar.rs` | Settings 满窗覆盖层独立于侧栏占位（实时淡入外层铺主题底色）；`render_over` 在 Settings 也绘制；`sidebar` Presence 只看 `sidebar_visible`、Settings 不渲染占位/面板；`main_column` Settings 分支早返回（覆盖层由 root 渲染） |
| 设置入口调用点（`workspace/sidebar/mod.rs`、`settings/mod.rs::back_entry`、`gallery/mod.rs` 空态引导、`workspace/sidebar/tree.rs` FormatEmpty、`shell/shortcuts.rs` Settings 快捷键） | 通过统一 helper 发起带页面转场的进入/返回；启动路径保持直接调用不播转场 |
| 测试 | `tests/sidebar_standard.rs` 保留默认 280→252 断言；新增 `src/gallery/settings_transition_tests.rs` 覆盖 §4 用例（沿用进程级快照串行锁/帧推进） |

## 4. 验收与自验

自动测试（已落地：`src/gallery/settings_transition_tests.rs` + 既有 `sidebar_standard` /
`display_filter`；2026-12-23 所有者实机验收通过）：

1. **宽度快照**：
   - 默认主侧栏 280 进入设置：导航项宽 252、返回入口宽 252（既有
     `sidebar_rows_footer_and_back_follow_settings_nav_standard` 保持通过）。
   - `sidebar_width = 420` 后进入（settle）：导航项/返回入口宽 392（`420 - 28`），左缘 14、
     内边距不变，内容列仍居中；会话内再改 `app.sidebar_width` 导航宽度不变；返回后设
     `sidebar_width = 320` 再进入 → 宽 320；返回转场中仍用旧快照。
   - 侧栏关闭时进入：快照仍为 `sidebar_width`；设置页内点左上侧栏开关打开 → 导航以快照宽度展开。
2. **页面转场接入**：
   - 进入设置：`main_view == Settings` 当帧/下一帧 `transition.running` 在途；从主页/资料库根/宫格/列表
     进入为 `Dir::Enter` + `Target::Live` 且 `old.is_some()`（走 `render_over` 位图层）；从文档进入
     `old.is_none()`、设置页实时内容透明度随 `live_content_opacity` 收敛到 1；推进到合同到期后
     `running == None`、设置页完整可用。
   - 返回：`main_view` 立即恢复 `settings_return`；返回主页/资料库根/宫格/列表时
     `Dir::Exit` + `Target::Snapshot`（`render_active` 期间实时返回内容跳过，新画面快照进场后恢复）；
     返回文档时 `Target::Live` old=None，返回页实时内容淡入；全程结束后 `running == None`。
   - 主侧栏在设置页打开/返回期间不再播放占位收缩/滑入（`sidebar` Presence 保持 1，返回后主区
     不发生旧侧滑）；设置页覆盖层固定在满窗位置、`x==0`。
   - `reduce_motion`：进入/返回不捕获快照、不起转场帧，直接切页；快速连点/在途再点走现有
     接棒/降级不白屏；启动即设置页（`offscreen("settings/...")`）不播转场。
3. **交互 / 逻辑**：
   - 转场在途时点击返回/再次 Settings 快捷键按逻辑视图生效；返回后底层返回视图可点、快捷键生效。
   - 窗口拉窄到 `settings_nav_width + SIDEBAR_MIN_MAIN` 以下时设置导航按既有收展规则隐藏，
     拉宽恢复（阈值用快照宽）。
4. **门禁与实机**：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
   `cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets`；
   所有者实机目测进入（宫格页同款 Enter 转场）/返回（同款 Exit 转场）、拖宽主侧栏后进入设置
   左导航等宽衔接、返回入口宽度、文档↔设置、窄窗与减少动效、快速往返。

## 5. 风险与边界

- **设置页不可快照**：进入用旧画面快照淡出（Live）或实时淡入；返回用返回页快照进场（Snapshot）
  或实时淡入（Live）；不要求设置页自身有退出位图（沿用 Q-146 对不可快照页的口径）。如果所有者
  实机要求“设置页本身也缩退/滑出”，需要新增设置页静态快照来源（另评体量与状态克隆成本），不在
  本轮顺手做。
- **页面转场的位图层只覆盖主区矩形（骨架口径）**：设置页左导航/顶栏不进快照；靠 D2 宽度快照让
  左栏宽度衔接不跳；不在本仓库改快照为整窗。
- **统一转场 helper 捕获时机**：必须在改变 `main_view` 之前捕获旧画面；helper 内完成捕获、武装、
  导航、`start` 原子顺序；启动路径直接 `open_settings` 不触发。
- **原占位联动移除**：`sidebar` Presence 不再随 Settings 翻 false，需检查所有依赖
   `main_view != Settings` 的占位/面板/`left_actions` 判定，避免设置页期间画出主侧栏或在返回时
   `ui.local` 路径重置（始终声明容器，参考 P-032）。
- **在途页面转场与设置页转场叠加**：helper 武装前经 `arm_now` 取消在途状态，快速往返按新方向
  重新起表；Settings 期间不再 `cancel_all`，快速连点不白屏、旧位图不盖住新页。
- **极宽主侧栏**：继承 240..=800 真实宽度（含 800 档），内容区随之变窄；按所有者口径不额外封顶、不加配置项。
- 不改 `third_party/cpui`、不加依赖、不升版本号。

## 6. 待决问题

无阻塞。转场参数完全沿用页面转场骨架（Enter/Exit/Switch 现有档位与降级表）；实机观感反馈若需
调整，先改 `ui/motion` 规格或本设计再改码。

## 7. 实机验收反馈修正（2026-12-23）

- **反馈**：宫格切到列表后，从设置页返回列表仍播放宫格卡片快照，随后瞬间变列表；列表视图进入
  下一层 / 退回上一层也有同类宫格快照。
- **根因**：`gallery/snapshot.rs::capture_state` 的资料库根视图分支自 Q-187 起写死取
  `roots_cards` + `list:false`，未走当前视图模式判定；工作区已经由 `data::snapshot_state`
  按 `is_list(app)` 取列表行。另宫格快照 `scroll_off` 原固定 0，滚动后快照跳回顶部。
- **修正**：
  - `data::snapshot_state` 统一覆盖资料库根视图与工作区：按当前 `is_list(app)` 取
    `roots_rows` / `rows_for`（列表）或 `roots_entries` / `entries_for`（宫格），排序分别取
    `roots_sort` / `sort_spec`；`capture_state` 两分支共用它。
  - 宫格快照按当前滚动偏移取可见首行窗口，`render_grid` 改按绝对行位与视口裁剪绘制；
    列表快照原有 `scroll_off` 保持。排序、时间列、缩略图、行内容仍复用实时渲染同一份函数。
- **回归测试**（`gallery/settings_transition_tests.rs`）：
  `snapshot_state_follows_current_surface_and_grid_or_list_view`（根视图/工作区 × 宫格/列表）、
  `grid_snapshot_carries_current_scroll_window`、
  `list_page_snapshots_stay_list_for_workspace_and_roots`（列表进入设置再返回，工作区与根视图两种，
  新旧位图逐像素对比）。
- **边界不变**：文档与设置页仍不做离屏快照，走 `Live`/`Snapshot` 既有降级；主页快照未携带
  滚动位置（主页滚动未入 App 状态）。
- **验收**：2026-12-23 所有者实机验收通过；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`
  （7,263,573 B，0.1.0 未升）。
