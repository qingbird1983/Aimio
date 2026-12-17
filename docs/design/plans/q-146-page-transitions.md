# 方案：Q-146 页面切换转场（主页/资料库、侧栏点击、面包屑回退）

- 状态：待验收（2026-12-17 已实施，AI 自检 passed；**待所有者实机目测观感/流畅度**）
- 日期：2026-12-17
- 关联：[Phase-8 侧栏分组](phase-8-sidebar-sections.md) · [Phase-8 设计稿](../specs/phase-8/00-sidebar-sections.md) · [gallery-cards §7](../ui/gallery-cards.md) · [ADR-0010](../adr/ADR-0010-sidebar-sections-and-custom-tree.md)
- 何时读：改页面切换、侧栏行点击、面包屑导航、转场快照/动画参数或取消条件之前

## 1. 需求与现状

所有者 2026-12-17 要求：**主页/资料库切换、侧栏点击导致右栏切换不同页面、面包屑回退，都要有转场动效**。

现状：
- 宫格目录下钻、返回（宫格面包屑）、打开文档已有快照转场（Enter 360 / Exit 340 / Switch 280ms，
  `Target::Live` 只旧画面淡出覆盖实时新页）。
- 主页/资料库概览/资料库内容（宫格·文档）之间的 surface 切换直接硬切；侧栏自研树行点击未登记
  press 意图（旧注释仍写「Sidebar tree press 不可达」）；文档面包屑点目录进也宫格无意图；
  `enter_home`/`enter_library_overview` 主动 `cancel_all` 清掉在途转场。
- 原 Phase-8 设计稿 §2.3.6「切换 surface 不走转场」——本轮按所有者新要求取代。

## 2. 转场策略（统一走现有骨架 `gallery/transition.rs`）

| 旧表面 | 新表面 | 方向 | 目标类型 | 表现 |
|---|---|---|---|---|
| 主页 / 资料库概览 / 宫格（可快照） | 任意（含文档） | Switch（侧栏/最近打开） | `Live` | 旧画面位图缩放淡出（Switch：1→0.97），新页实时渲染在下 |
| 文档（不可快照） | 主页 / 资料库概览 / 宫格（可快照） | Switch（侧栏）/ Exit（面包屑） | `Snapshot`（old=None） | 新画面位图由主题底色上淡入/缩放进场（Switch：0.96→1 + 下移 14→0 + 圆角 10→0；Exit：1.09→1） |
| 文档（不可快照） | 文档（不可快照） | Switch（侧栏/最近打开） | `Live`（old=None） | 新页实时内容按曲线淡入（`live_content_opacity`），无离屏快照 |
| 宫格 | 父目录（宫格面包屑） | Exit | `Live`（既有） | 保持不变 |

- **文档正文不做离屏快照**：正文渲染态重（解析树、代码/公式/Mermaid/图片缓存、译文视图），
  复用窄状态克隆成本高且易与实时页不一致；离开文档采用「新画面进场」，成本只落在可快照的轻表面。
- **可快照表面扩展**（`gallery/snapshot.rs`）：`SnapshotView` 枚举覆盖 `Home(Vec<RecentItem>)` /
  `LibraryOverview` / `Gallery(SnapshotState)`；Home 仅克隆最近打开条目（≤8），概览为静态渲染；
  复用现有离屏 target（保留字形缓存）与 `ThumbStore` Rc。
- **参数沿用 gallery-cards §7.2**：Switch 280ms（旧 1→0.97；新 0.96→1、dy 14→0、radius 10→0）、
  Exit 340ms（新 1.09→1）；`reduce_motion` 折线直接终态（不捕获、不播动画）。
- **快照失败降级**：旧画面捕获失败仍进入 armed（old=None）；新画面捕获失败时 Snapshot 转
  `Live` old=None（实时内容淡入），不再出现白屏或硬切。

## 3. 触发与取消

- **press 观测**：侧栏自研行 `Response::pressed()`（与既有点击同一 `canvas` 响应，排除资料库行尾 `+`）、
  文档面包屑可点目录段 `Response::pressed()`、主页最近打开行 `pressed()`；均调用
  `snapshot::press_nav(app, ui, dir, new_snapshotable)`：
  - 旧表面可快照 → `Target::Live`；旧表面不可快照且新表面可快照 → `Target::Snapshot`；
    旧表面不可快照且新表面不可快照（文档→文档）→ `Target::Live`（old=None 淡入）。
  - 锚点 = 主区中心（Switch/Exit 口径）；侧栏等点击不依赖具体卡片锚点。
- **点击导航**：`enter_home`/`enter_library_overview`/侧栏 `activate` 文件/主页最近打开在导航后调用
  `transition::start`；`gallery::open` 已有 `start`；未保存确认挂起时不 start（避免旧画面盖住确认框）。
- **视图键**（`snapshot::view_key`）：主页 / 资料库概览 / `gallery:{栈顶或 empty}` /
  `document:{路径或 none}` / 设置无键。press 期间键不变才捕获旧画面；Snapshot 转场记录捕获新画面时的
  视图键，`poll` 发现视图已变化则 `cancel_snapshot`（防转场中再次导航后位图盖住新页）。
- **设置页**：`active_surface == Settings` 时 `cancel_all`（整页替换不参与本套转场）。
- **取消位图覆盖范围**：`root` 的 `render_over` 从仅 `LibraryContent` 放宽到除 Settings 外的所有表面；
  `main_column` 仅 `render_active`（Snapshot）时跳过真实内容，`Live` 保留实时新页。
- **快速连点**：沿用既有接棒槽；单旧画面淡出的 Live 转场进行中再次导航由新一轮 `press_nav` 重新武装，
  不做额外状态机。

## 4. 落点

| 文件 | 改动 |
|---|---|
| `gallery/transition.rs` | 旧画面捕获失败也 arm；`Transition.new_key`；新画面捕获失败的 Live 降级；`live_content_opacity`；`cancel_snapshot` 在视图键失配时调用 |
| `gallery/snapshot.rs` | `ViewKey` 覆盖全部表面；`SnapshotView` 覆盖 Home/Overview/Gallery（`Gallery(Box<SnapshotState>)`）；`press_nav`/`main_center`/`can_capture`；`capture` 对不可快照表面提前返回 None |
| `workspace/home.rs` | 拆 `view(items, ui)` 供渲染/快照共用；最近行登记 press；点击打开文档后 `start` |
| `workspace/section.rs` | `enter_home`/`enter_library_overview` 不再 `cancel_all` |
| `workspace/sidebar/tree.rs` | 行 `pressed()` 登记 Switch 意图（排除 `+`）；`Home`/`LibraryHeader` 导航后 `start`；文件 `activate` 后 `start`；测试拆到 `tree_tests.rs` 保 600 行上限 |
| `shell/title_bar.rs` | `render_over` 放宽到非 Settings（固定定位容器始终包裹调用、内部条件跳过，避免条件层改变父级隐式 ID 计数致 `local_mut` Presence 重置；见 P-032）；`render_over` 主区底色仅在 `Target::Snapshot` 绘制；主区内容 `<opacity>` 包实时淡入；文档面包屑目录段登记 Exit press |
| `app.rs` | 帧首取消守卫改为 Settings 才 `cancel_all`（不增行数，app.rs 保持 ≤600） |

## 5. 验收与自检

- 单元/集成（layout.rs 复用 `TRANSITION_LOCK`）：
  - 主页 ↔ 资料库概览切换（侧栏点击）有转场并落定；
  - 侧栏点击工作区/文件切换右栏有转场并落定（含从文档离开的单向下场、文档→文档实时淡入）；
  - 文档面包屑点目录回退宫格有单向下场转场并落定；
  - `reduce_motion` 下直接切页；既有宫格 Enter/Exit/接棒/位图守门测试不回归。
- 已补测试：`layout.rs` 新增 `sidebar_surface_switch_and_back_play_transitions`（旧主页位图保持+落定）、
  `document_breadcrumb_back_plays_incoming_transition_and_settles`、
  `sidebar_click_from_document_to_home_plays_incoming_transition`、
  `sidebar_folder_click_plays_incoming_transition_and_settles`、
  `gallery_breadcrumb_back_plays_exit_transition`；`transition_tests.rs` 新增
  `live_fade_only_applies_to_fresh_live_enter`；`tree_tests.rs` 拆出侧栏行测试。
- 门禁：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets`。
- 实机：所有者目测侧栏/主页/资料库/面包屑切换的观感与流畅度（尤其含文档页切换）。

## 6. 不做

- 设置页进出的转场（整页替换，保持直切）。
- 文档正文离屏快照（改为新表面进场/实时淡入）。
- 未保存确认挂起时的转场（保持直切以免遮挡对话框）。
