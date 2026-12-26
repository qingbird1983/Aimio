# 03-动效标准库

- 状态：定稿
- 日期：2026-12-14
- 关联：[02-app-modules](02-app-modules.md)（动效层摘要） · [research/09](../design/research/09-app-backend-layering.md) ·
  [gallery-cards](../design/ui/gallery-cards.md)（宫格手感规格） · [crates/aimio-app/AGENTS.md](../../crates/aimio-app/AGENTS.md)
- 何时读：新增或改动任何界面动效、调手感、或判断某个动效该不该抽成通用组件时

## 定位与职责

把已经实现的动效梳理成三层标准库：**驱动原语 → 预设 → 场景**。
能被多个场景调用的，一律归一到前两层；场景定制（姿态、几何、专属参数）留在业务组，不强行抽象。

负范围：不接管 cpui 内建的对话框、浮层、toast、树展开与分段控件动效；不为了统一而统一
（只有一个使用点、且语义绑定场景的，先不抽）。

## 归一判据

1. 被 **≥2 个场景**调用（或明确的第二个场景已排期）→ 归一到标准库。
   归一位置不必都在 `ui/`：只服务同一领域的多场景（如宫格卡片的两个场景），
   归到该领域的组件文件（`gallery` 卡片组件）即可。
2. 只有 1 个场景、且参数/姿态/几何是它独有的 → 留在业务组，记入「场景专属」。
3. 框架内建 → 不接管；只在需要统一时长时用主题 `motion` 对齐。

## 已实现动效盘点（2026-12-14）

| 动效 | 现状实现 | 调用点 | 复用判断 | 目标 |
|---|---|---|---|---|
| 展开 / 收起 | `motion::fold` → cpui `animate_with`（`theme.motion × 5/3`，EaseOut） | 侧栏、目录面板 | 2 场景 | 预设 `fold` |
| 展开途中透明度 | `motion::reveal`（Hermite 0.7→1） | 侧栏、目录面板 | 2 场景 | 预设 `reveal` |
| 悬停反馈 | `motion::hover`（`theme.motion`） | 顶栏拖拽条 | 1 场景、语义通用 | 预设 `hover` |
| 物理弹簧 | `motion::Spring`（一维、4 子步、收敛 snap） | 宫格卡片 | 任意可打断交互 | 原语 `Spring` |
| 解析弹簧曲线 | `transition::spring_curve`（ω = 7.5） | 宫格转场 | 任意进出转场 | 原语 `spring_curve` |
| 出现 / 消失、折叠、淡入淡出 | 官方 `ui.animate_with` 经 `ui::motion` 出口（`fold` / `hover` / `panel` / `reveal` / `scroll_jump` / `scroll_follow` / `snap`）；`reduce_motion` 由 `theme.motion = 0` 到终态 | 侧栏、目录面板、设置导航、quick_open、面板、目录跟随、正文跳转 | 框架内建 | 已统一官方出口（原 `Presence` 自管时钟已删；Q-204-B 起手写 `animate_with` 全收口） |
| 页面转场骨架 | `transition.rs`：意图 + 双位图合成 + 降级（视图键 + 快照渲染函数由场景给） | 宫格（来源在 `snapshot.rs`） | 骨架多场景 | 保持 `gallery/transition.rs`（场景无关） |
| 快照来源 | `gallery::render_grid` + 窄状态克隆 | 宫格 | 场景定制（第二个宫格可复用） | 留 `gallery` |
| 卡片姿态组合 | `CardSpring` + `GALLERY_*` 常数 | 宫格卡片（浏览 + 待实现的宫格选择器） | **多场景**：动效相同 | `gallery` 卡片组件 |
| 悬停按钮浮现 | flap 弹簧值 × 透明度 | 卡片 + / ⋯ | 随卡片组件复用；按钮集合需参数化 | `gallery` 卡片组件 |
| 即时 hover 变色 | `ui.local_mut` + 颜色 mix | 顶栏按钮、窗控 | 简单、多处 | 观察，暂不抽 |
| 流式刷新节流 | `request_repaint_after(150ms)` | 翻译 | 性能，非动效 | 忽略 |
| **网格重排**（窗口拉伸 / 列数断点） | 即时布局（2026-12-23 移除 W3 布局过渡，Q-194） | 宫格（浏览 + 待实现的仓库宫格） | 场景定制 | 留 `gallery`：每帧即时算几何，无过渡动画 |

## 模块划分（现状）

```text
ui/motion/
├── mod.rs        规格表（时长档位）+ 预设 fold / hover / panel / reveal / fold_vertical / glide / scroll_jump / scroll_follow / snap
├── spring.rs     Spring（一维物理，含 snap / step_tol）+ spring_curve

examples/motion_lab.rs   已撤销的 W3 布局过渡原型（历史留档，不接真实宫格）

gallery/
├── layout.rs     宫格即时布局（每帧按可用宽算列数/卡宽/行高 + 可见行窗口化）
├── motion.rs     卡片弹簧常数与 CardSpring（业务）
├── snapshot.rs   宫格快照来源（视图键 + 主区矩形 + 离屏渲染）
└── transition.rs 页面转场骨架（场景无关：意图 / 位图合成 / 降级）
```

W1 已完成 `mod` / `spring` 拆分、宫格常数与 `CardSpring` 归位、`Presence` 接入与
`reduce_motion`；W2 已完成卡片悬停按钮 `CardButtons` 参数化（空集不画按钮）与转场骨架解耦
（`ViewKey` + `ViewSource { key, main, capture }`）；W3 原布局过渡（`ui/motion/layout.rs` 原语 +
`gallery/layout.rs` 槽位状态机）已于 2026-12-23 按所有者反馈移除（Q-194），`gallery/layout.rs`
改为即时布局。2026-12-24 按 Q-197 基础层语法对齐：删除 `presence.rs` 自管时钟，侧栏/目录/设置导航/
quick_open/目录跟随/正文跳转统一走官方 `ui.animate_with`（进度 0→1，像素值先归一化再映射）。
2026-12-26 Q-204-B：侧栏树折叠、大纲跟随、阅读滚动的遗留手写 `animate_with` 全部收口到
`ui::motion` 出口（`fold` / `scroll_follow` / `scroll_jump` / `snap`），结构守卫白名单收紧为
`ui/motion/mod.rs` 自身。

## 关键设计与约束

1. **两类驱动，不混用**：
   - 时长类（cpui `animate_with`）：新 key 首帧直接从目标值开始（离屏截图与布局测试天然稳定）、
     未收敛自动 `request_repaint`、`theme.motion == 0` 时时长为 0（等于关闭动效）。
     需要从当前值过渡时先用 `Motion::new(0.0)` 对齐起始值；**时长按数值跨度缩放**
     （0→1 才是 `motion.seconds`），像素动画必须先归一化 0→1 再映射。适合展开、悬停、淡入淡出、页面转场。
   - 物理类（`Spring`）：保留速度，可中途 retarget / impulse；需自管状态、dt clamp
     （`0.001..0.032`），未收敛时 `request_repaint`。适合悬停姿态、按压回弹等可打断交互。
2. **规格单一真源**：时长档位集中在 `ui/motion/mod.rs`——quick = `theme.motion`、
   reveal = `theme.motion × 5/3`、enter 0.36s、exit 0.34s、switch 0.28s。手感要改先改这张表，
   不在调用点写裸秒数。
3. **动效开关（W1 已交付）**：配置项 `reduce_motion` + 设置·外观页可见开关（2026-12-15 所有者拍板；
   Windows 系统偏好读取留 backlog）。开启时所有标准组件直接到终态——时长类靠 `theme.motion = 0`
   （`app_theme` 统一设置），`Spring::snap` / 转场（跳过快照与时钟）显式跳到目标。
4. **状态归属**：时长动画状态由 cpui 按 `(key, slot)` 管理；弹簧、转场用 `App` 字段，
   禁放全局 `static`（转场快照槽是受 `App: 'static` 约束的例外）。
5. **key 命名**：`(场景, 实体)` 组合，例如 `("sidebar",)`、`("gallery-spring", &path)`；
   同一 key 被两处复用会串值。
6. **重绘协议**：标准组件负责「未收敛即请求重绘」，调用方不需要记；弹簧类若由场景手动 `step`，
   场景必须把 `moving` 汇总后请求一次重绘。
7. **中途反向与连点**：时长类从当前值继续（cpui 原生支持）；转场连点走降级路径（已有）。
8. **测试**：原语纯数学单测（现有 4 个弹簧测试）；手感特性用守门测试（宫格过冲 < -0.15）；
   布局测试锁终态数值（`tests/layout.rs`）。

## 对外接口（W1 实现）

```rust
// ui/motion/mod.rs —— 规格与预设（供所有场景）
pub(crate) fn fold(ui: &mut Ui<'_>, key: impl Hash, open: bool) -> f32;
pub(crate) fn hover(ui: &mut Ui<'_>, key: impl Hash, hovered: bool) -> f32;
pub(crate) fn reveal(progress: f32) -> f32;
pub(crate) fn slot(progress: f32, distance: f32) -> f32;
pub(crate) fn fold_vertical(ui, key, open, height, gap, content) -> f32;
pub(crate) fn scroll(ui: &mut Ui<'_>, key: impl Hash, follow: bool) -> f32;
pub(crate) fn snap(ui: &mut Ui<'_>, key: impl Hash, value: f32);
pub(crate) fn fold_seconds(motion: f32) -> f32;
pub(crate) const REVEAL_FROM: f32;
pub(crate) const ENTER_SECONDS / EXIT_SECONDS / SWITCH_SECONDS: f32;
pub(crate) const SCROLL_SECONDS / SCROLL_FOLLOW_SECONDS: f32;

// ui/motion/spring.rs —— 物理驱动
pub(crate) struct Spring { /* p, to, v, k, c */ }
impl Spring {
    pub(crate) fn settled(to: f32, constants: (f32, f32)) -> Self;
    pub(crate) fn retarget(&mut self, to: f32);
    pub(crate) fn snap(&mut self, to: f32); // reduce_motion:立即到目标
    pub(crate) fn impulse(&mut self, dv: f32);
    pub(crate) fn step(&mut self, dt: f32) -> bool; // 归一化量收敛 |Δp|<0.002
    pub(crate) fn step_tol(&mut self, dt: f32, eps_p: f32, eps_v: f32) -> bool; // 像素量布局弹簧
}
pub(crate) fn spring_curve(t: f32, omega: f32) -> f32;
```

`reduced` 由调用场景从 `App.config.reduce_motion` 传入（`ui/` 不读 `App`）；`gallery/motion.rs`
的 `CardSpring::snap` 与 `transition.rs` 的 reduce 分支同款。

## 与其他模块的关系

- `ui/` 不读 `App`；场景组调用标准库。
- 转场骨架已场景无关（`poll(app, ui, view: &ViewSource)`）；宫格场景在 `snapshot.rs` 提供
  `view_key` / `main` / `capture`，第二场景接入时自备同款 `ViewSource` 即可。
- cpui 内建动效（对话框、浮层、toast、树、分段）不接管，但时长对齐 `theme.motion`。

## 第二场景：项目仓库管理（后期规划，尚未实现）

第二个宫格场景 = 项目仓库管理：文件夹卡代表一个仓库，点击进入仓库的简介 / Git 管理 / 代码视图。
**完整动效与浏览宫格相同**——悬停、按下、三纸姿态、Enter / Exit 转场全部复用；
差异只在卡片数据来源、点击后进入的视图、按钮与空态。

| 部分 | 复用 | 说明 |
|---|---|---|
| 网格布局 / 滚动 | ✅ | 同一套行列与窗口化 |
| 文件夹卡绘制 | ✅ | `Card` 数据由场景构造 |
| 三纸 / flap / dip 动效 | ✅ | `CardSpring` 不变；文件数 ≥3 时纸堆满 3 层（现有 `take(3)` 已覆盖） |
| Enter / Exit 转场 | ✅ | 骨架已场景无关（W2）：场景提供 `ViewKey` + `ViewSource`（视图键 + 快照渲染函数） |
| 卡片数据 | ⚠ 场景自备 | 纸源改为仓库内文件 / README；`FolderDoc` 可复用为 `Paper { title, path }`；`PreviewLine` 已支持 `LineKind::Code` |
| 点击动作 | ❌ 场景自备 | 进入仓库详情（不是目录下钻），由场景解释 `CardHit` |
| 悬停按钮（新建 / 更多） | ⚠ 需参数化 | 仓库卡可能不需要，或换成「打开终端」等 |
| 空态 / 返回 / 取消 | ❌ 场景自备 | 文案与行为不同 |

关键结论：**转场是场景无关的部件**（W2 已落实）。骨架 `transition::poll(app, ui, &ViewSource)`
只做意图 / 位图合成 / 降级；`ViewSource` = 视图键（`ViewKey`）+ 主区矩形 + 快照渲染函数，
宫格的实现在 `gallery/snapshot.rs`，仓库详情页届时提供自己的 `ViewSource`。

落位：仓库管理的业务文件未来可以独立成组（`repo/`；涉及 Git 集成时先走 ADR），但**卡片、动效、
转场仍属 `gallery` 组件层**；现在不预建，等实现时按本表落位。

## 网格重排：即时布局（2026-12-23 起；W3 布局过渡已移除）

宫格对窗口拉伸 / 侧栏拖宽 / 列数断点**不做布局过渡动画**，改为参照 quiet-md 文件夹页
（`folder_page::page_grid`）的即时布局：

1. **每帧即时几何**：由当前可用宽直接算列数 / 卡宽 / 行高（`gallery::grid_geometry`），当帧
   绝对定位重排；不做卡宽弹簧、不做列数滞后带。
2. **槽位按 `(row, col)` 声明**：不做槽位滑入/滑出、不做文件夹↔文档交叉淡化；卡片内容瞬时替换，
   声明顺序稳定（卡片悬停弹簧等 `ui.local` 状态不随滚动/重排重置）。
3. **窗口化保留**：只维护可见行附近的槽位；滚动偏移仍由 cpui scroll 持有，重排不重置滚动。
4. **不动的动效**：卡片自身的悬停 / 按压姿态弹簧（`card/mod.rs`、`gallery/motion.rs`）与页面转场
   （`gallery/transition.rs`）保留；`reduce_motion` 照旧对它们生效。

**为什么移除**：所有者实机反馈宫格在窗口/侧栏拉宽拉窄时「慢半拍」、拖侧栏时「一跳一跳」——
卡宽弹簧每帧追赶连续变化的目标必然滞后，跨列断点时又叠加槽位滑入滑出与交叉淡化造成跳动。
即时布局下输入宽度当帧到达卡片几何，不做平滑过渡。

**实现落位：**

```rust
// gallery/layout.rs —— 宫格即时布局状态（挂在 App::gallery_layout，切目录自动重置槽位）
State::update(dir, body, cards, has_folders, scroll_offset, viewport_h)
    -> FrameGeometry { card_w, paper_h, row_h, gap, content_h }
// 几何来自 gallery::grid_geometry(body, has_folders)；可见行窗口化按 (row, col) 顺序生成槽位。
```

**测试**：`gallery/layout.rs` 单测（即时切列与内容替换、缩窄立即回列、可见行窗口化与
`(row, col)` 顺序、切目录重置）；集成测试 `tests/layout.rs` 的
`gallery_layout_follows_resize_and_sidebar_drag_within_one_frame` 锁定 resize 与侧栏拖宽一帧到位，
`gallery_resize_across_columns_reflows_and_returns` 锁定跨列往返重排。

## 迁移顺序

1. ✅ `motion.rs` → `ui/motion.rs`（Q-100 目录分区）。
2. ✅ W1：拆 `spring.rs`、`presence.rs`；规格表进 `mod.rs`；宫格常数与 `CardSpring` 归 `gallery/motion.rs`。
3. ✅ W1：侧栏、目录面板、设置导航改用 `Presence`，删手拼逻辑；2026-12-24 删除 `Presence`，统一改官方 `animate_with`（Q-197）。
4. ✅ W1：接入 `reduce_motion`（配置 + 外观页开关 + `Spring::snap` / 转场显式判断；时长类靠 `theme.motion = 0`）。
5. ✅ W2：卡片悬停按钮参数化（`CardButtons { new, more }`，空集不画按钮），再复用 `card_view`。
6. ✅ W2：转场骨架与快照来源解耦（`ViewKey` + `ViewSource`「视图键 + 主区矩形 + 快照渲染函数」）。
7. ✅（历史）W3：`examples/motion_lab.rs` 原型与 `ui/motion/layout.rs` + `gallery/layout.rs` 槽位状态机
   曾于 2026-12-15 验收通过；**2026-12-23 按所有者反馈移除布局过渡**（Q-194，`ui/motion/layout.rs`
   已删除），改为 `gallery/layout.rs` 即时布局；`motion_lab` 仅作历史原型留档。

## 风险与待决

- **动效开关**：已拍板（2026-12-15）做应用内可见开关并随 W1 交付；系统偏好读取（Win32
  `SPI_GETCLIENTAREAANIMATION`）记 backlog 顺延。
- **进度源已统一**：自管 `Presence` 时钟已删除（2026-12-24），折叠/淡入/目录跟随/正文跳转统一由
  cpui `animate_with` 持有进度；仅卡片弹簧（`gallery/motion.rs`）与页面转场仍用帧时钟/快照。
- **布局过渡已撤销**：W3 网格布局弹簧 / 槽位滑入滑出 / 交叉淡化 / 滞后带已于 2026-12-23 移除
  （Q-194），宫格改即时布局；旧参数与原型 `motion_lab` 仅作历史留档，不再回归。
- **滚动锚定**：网格总高度随可用宽即时变化，滚动偏移由 cpui scroll 持有、窗口化按上一帧偏移维护
  可见槽位；即时布局后滚动内容高当帧到位，回归若出现跳动再补显式锚定。
- **转场骨架泛化**：W2 已完成（`ViewKey` + `ViewSource`）；第二场景（项目仓库管理）接入时
  自备快照来源即可。Git 集成（新依赖 / 网络）届时另行走 ADR。
