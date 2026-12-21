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
| 出现 / 消失状态机 | `motion::presence`（`Presence` 自管时钟 + EaseOut；`reduce_motion` 直接到终态） | 侧栏、目录面板、设置导航 | 多场景 | 原语 `Presence`（W1 已交付） |
| 页面转场骨架 | `transition.rs`：意图 + 双位图合成 + 降级（视图键 + 快照渲染函数由场景给） | 宫格（来源在 `snapshot.rs`） | 骨架多场景 | 保持 `gallery/transition.rs`（场景无关） |
| 快照来源 | `gallery::render_grid` + 窄状态克隆 | 宫格 | 场景定制（第二个宫格可复用） | 留 `gallery` |
| 卡片姿态组合 | `CardSpring` + `GALLERY_*` 常数 | 宫格卡片（浏览 + 待实现的宫格选择器） | **多场景**：动效相同 | `gallery` 卡片组件 |
| 悬停按钮浮现 | flap 弹簧值 × 透明度 | 卡片 + / ⋯ | 随卡片组件复用；按钮集合需参数化 | `gallery` 卡片组件 |
| 即时 hover 变色 | `ui.local_mut` + 颜色 mix | 顶栏按钮、窗控 | 简单、多处 | 观察，暂不抽 |
| 流式刷新节流 | `request_repaint_after(150ms)` | 翻译 | 性能，非动效 | 忽略 |
| **网格重排**（窗口拉伸 / 列数断点） | ✅ W3 已接入并通过实机验收（2026-12-15） | 宫格（浏览 + 待实现的仓库宫格） | 多场景通用 | 槽位模型 + 单轴网格弹簧 + `Slide` |

## 模块划分（现状）

```text
ui/motion/
├── mod.rs        规格表（时长档位）+ 预设 fold / hover / reveal / fold_vertical
├── spring.rs     Spring（一维物理，含 snap / step_tol）+ spring_curve
├── presence.rs   Presence（出现 / 消失状态机）+ presence() 场景入口
└── layout.rs     布局过渡原语：LayoutSpec（k / c / 滞后带）+ hysteresis_cols + Slide

examples/motion_lab.rs   布局过渡手感原型（W3 已交付，独立窗口，不接真实宫格）

gallery/
├── layout.rs     宫格槽位状态机（按 (col,row) 存活、网格尺寸弹簧、类型交叉淡化）
├── motion.rs     卡片弹簧常数与 CardSpring（业务）
├── snapshot.rs   宫格快照来源（视图键 + 主区矩形 + 离屏渲染）
└── transition.rs 页面转场骨架（场景无关：意图 / 位图合成 / 降级）
```

W1 已完成 `mod` / `spring` / `presence` 拆分、宫格常数与 `CardSpring` 归位、`Presence` 接入与
`reduce_motion`；W2 已完成卡片悬停按钮 `CardButtons` 参数化（空集不画按钮）与转场骨架解耦
（`ViewKey` + `ViewSource { key, main, capture }`）；W3 已落 `ui/motion/layout.rs` 通用原语与
`gallery/layout.rs` 宫格槽位状态机并接入宫格（2026-12-15 已通过所有者实机验收）。

## 关键设计与约束

1. **两类驱动，不混用**：
   - 时长类（cpui `animate_with`）：首帧直接从目标值开始（离屏截图与布局测试天然稳定）、
     未收敛自动 `request_repaint`、`theme.motion == 0` 时时长为 0（等于关闭动效）。
     适合展开、悬停、淡入淡出、页面转场。
   - 物理类（`Spring`）：保留速度，可中途 retarget / impulse；需自管状态、dt clamp
     （`0.001..0.032`），未收敛时 `request_repaint`。适合悬停姿态、按压回弹等可打断交互。
2. **规格单一真源**：时长档位集中在 `ui/motion/mod.rs`——quick = `theme.motion`、
   reveal = `theme.motion × 5/3`、enter 0.36s、exit 0.34s、switch 0.28s。手感要改先改这张表，
   不在调用点写裸秒数。
3. **动效开关（W1 已交付）**：配置项 `reduce_motion` + 设置·外观页可见开关（2026-12-15 所有者拍板；
   Windows 系统偏好读取留 backlog）。开启时所有标准组件直接到终态——时长类靠 `theme.motion = 0`
   （`app_theme` 统一设置），`Spring::snap` / `Presence`（`reduced`）/ 转场（跳过快照与时钟）显式跳到目标。
4. **状态归属**：时长动画状态由 cpui 按 `(key, slot)` 管理；弹簧、转场、Presence 用
   `ui.local_mut` 或 `App` 字段，禁放全局 `static`（转场快照槽是受 `App: 'static` 约束的例外）。
5. **key 命名**：`(场景, 实体)` 组合，例如 `("sidebar",)`、`("gallery-spring", &path)`；
   同一 key 被两处复用会串值。
6. **重绘协议**：标准组件负责「未收敛即请求重绘」，调用方不需要记；弹簧类若由场景手动 `step`，
   场景必须把 `moving` 汇总后请求一次重绘。
7. **中途反向与连点**：时长类从当前值继续（cpui 原生支持）；Presence 需支持出现/消失中途反向；
   转场连点走降级路径（已有）。
8. **测试**：原语纯数学单测（现有 4 个弹簧测试）；手感特性用守门测试（宫格过冲 < -0.15）；
   布局测试锁终态数值（`tests/layout.rs`）。

## 对外接口（W1 实现）

```rust
// ui/motion/mod.rs —— 规格与预设（供所有场景）
pub(crate) fn fold(ui: &mut Ui<'_>, key: impl Hash, open: bool) -> f32;
pub(crate) fn hover(ui: &mut Ui<'_>, key: impl Hash, hovered: bool) -> f32;
pub(crate) fn reveal(progress: f32) -> f32;
pub(crate) fn fold_vertical(ui, key, open, height, gap, content) -> f32;
pub(crate) fn quick_seconds(motion: f32) -> f32;
pub(crate) fn fold_seconds(motion: f32) -> f32;
pub(crate) const ENTER_SECONDS / EXIT_SECONDS / SWITCH_SECONDS: f32;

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

// ui/motion/presence.rs —— 出现 / 消失（自管时钟 ui.elapsed，EaseOut）
pub(crate) struct Presence { /* from, to, progress, shown, last */ }
impl Presence {
    pub(crate) fn update(
        &mut self, now: Duration, motion: f32, reduced: bool, present: bool,
    ) -> PresenceValue;
}
pub(crate) struct PresenceValue { pub share: f32, pub opacity: f32, pub animating: bool }
// 场景入口（用法同 fold；动画中自动 request_repaint）：
pub(crate) fn presence(ui, key, present: bool, reduced: bool) -> PresenceValue;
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

## 布局过渡：网格重排（W3 已落地，2026-12-15 实机验收通过）

宫格卡片数量变化时（2×2 → 3×3 → 4×4 及反向），卡片位置与尺寸都会变，需要平滑过渡。
这是当前唯一缺失的动效形态，也是验证「先原型、后归一」是否跑通的试点。

**性质**：不是出现/消失，也不是整页转场，而是**无限画布式的槽位重排（layout transition）**——
槽位按 `(col, row)` 存活，不按卡片 id 在网格里飞越重排；卡片内容在槽位内直接替换。

**技术要点（2026-12-15 所有者定调）：**

1. **槽位模型**：槽位以 `(col, row)` 为键跨帧存活。窗口拉宽 / 列数断点时，既有槽位共用同一份
   网格卡宽/卡高弹簧 → 整体一起回缩/放大；新出现的槽位从右侧滑入；不再需要的槽位向右侧滑出。
2. **内容直排、不做整卡缩放**：卡片内容按当前槽位矩形直接重排绘制（固定字号，不缩放字形）；
   拉大拉小观感近乎瞬时替换。排序 / 内容变更在槽位内瞬时替换，不播卡片飞行或淡入淡出。
3. **唯一的类型切换淡化**：同一槽位内容从「文件夹卡」切到「文档卡」（或反向）时做约 0.18s
   交叉淡化，缓和卡片形态割裂感（例：2 列 → 3 列、前 3 张为文件夹卡时槽位 `(0,1)` 由文件夹卡
   变文档卡）。旧卡外观按自身卡型（文件夹更高、行内底对齐）叠在当前卡上淡出。
4. 反向（3×3 → 2×2）由网格与滑入/滑出弹簧 retarget 天然支持，不重启动画。
5. 网格总高度随动画卡宽变化；滚动容器偏移由 cpui scroll 持有，窗口化按上一帧 `gallery_scroll`
   维护可见行附近槽位，重排不重置滚动偏移（reduce_motion 时直接到终态）。

**连续过渡的驱动模型（窗口拉伸场景）：**

1. 目标每帧重算：窗口宽度变化 → 列数与每卡目标矩形随之变；动画只追当前目标，
   拖窗口期间不暂停、不播固定时长动画。
2. 当前布局只有**宽度**参与列数与卡宽（gallery-cards §1）；纵向拉伸只改变可见行数与滚动范围，
   卡片矩形与内容**恒定不变**（不重排、不缩放），因此不触发任何卡片过渡动画。对角拉伸 = 两者叠加：
   宽度触发重排，高度改可见范围，弹簧按四轴同时追。若将来希望纵向也缩放卡片，属布局策略变更
   （把高度纳入列数/卡宽），不是动画层的事。
3. 列数切换用滞后带：加宽到 W3 切 3 列，缩窄到 W2 < W3 才回 2 列，避免临界抖动。
4. 尺寸台阶由动画吃掉：2 列卡宽与 3 列卡宽在切换点相差约半张卡宽，显示矩形插值消化。
5. 同一列数下的排序 / 新增 / 移除卡片不播出现或消失动画：内容瞬时切换（见要点 2）；跨列数时
   进入 / 滑出的是按 `(col,row)` 存的槽位，不是跟随卡片 id 的飞行。
6. 反向：弹簧 retarget 天然倒放（保留速度）；若需严格时间对称，改用 tween。

**实现落位（2026-12-15 定稿）：**

```rust
// ui/motion/layout.rs —— 通用原语（不读 App / Card）
pub(crate) struct LayoutSpec { stiffness: 1200., damping: 60., hysteresis: 24. }
pub(crate) fn hysteresis_cols(current: Option<usize>, natural: usize, narrow: usize) -> usize;
pub(crate) struct Slide(Spring); // entering / in_place / retarget / snap / step / value / offset / removed

// gallery/layout.rs —— 宫格槽位状态机（挂在 App::gallery_layout，切目录自动重置）
State::update(now, dir, body, cards, has_folders, scroll_offset, viewport_h, reduced)
    -> FrameGeometry { card_w, paper_h, row_h, gap, content_h, moving }
// 槽位按 (col,row) 存活；网格卡宽用一根 Spring（k=1200、c=60）驱动，卡高/行高按比例派生；
// 同槽位内容替换瞬时生效，仅 folder ↔ document 类型变化记 fade_from（0.18s 交叉淡化）；
// 跨列数：新槽位 Slide::entering（右侧一格滑入），不再需要的槽位 exiting 滑出后在收敛时回收；
// reduced = true：col 切换/内容替换/淡入淡出全部直接到终态，返回 moving=false。
// 不用 Spring<N> 多轴：高度只由卡宽派生，一根横向弹簧即可。
```

**交付与验证：**

1. ✅ 独立原型窗口 `examples/motion_lab.rs`（W3 已交付，2026-12-15 按所有者两轮反馈重做）：
   用 cpui 直接起窗口，固定 9 张简化卡片（前 3 张文件夹卡，其余文档卡）；**与宫格同一套列数公式**
   （宽度决定列数/卡宽，高度只影响可见行数与滚动）。窗口拉宽：同列数内卡片持续放大；跨列数阈值时
   既有槽位整体回缩/放大、新列槽位从右侧滑入、旧槽位向右侧滑出；内容按当前矩形直接重排
   （固定字号），排序变化瞬时替换，文件夹↔文档切换做 0.18s 交叉淡化；列数切换带滞后带
   （滑杆可调）。另有「第二调用者（仓库卡）」、k / c / 滞后带滑杆、慢放 ×0.25、滚轮滚动。
   当前手感参数：`k=1200`、`c=60`（2026-12-21 修订：先 c 40→30，再整体提速一倍 k 300→1200、c 30→60，
   阻尼比 ζ≈0.866 与轻微过冲不变；k 是弹簧刚度、时间尺度 ∝ 1/√k，快一倍需 k×4）、`滞后带=24px`。
   2026-12-15 原定稿 `k=300 / c=40` 已取代。
   原型允许写死数据，不接真实宫格。
   自检：`cargo run --release -p aimio-app --example motion_lab -- --shot tmp/shots/motion_lab.png`
   （shot 断言 520→2 列、700→3 列含滑入/滑出与文件夹→文档交叉淡化、950→4 列、
   滞后带内 545 保持 3 列、505 回 2 列）。
2. ✅ 手感定稿（2026-12-15 首次确认 c=40；2026-12-21 c=30 后整体提速一倍 k=1200 / c=60）：参数与滑动原语落
   `ui/motion/layout.rs`，宫格槽位状态机落 `gallery/layout.rs`，宫格渲染改绝对定位槽位。
3. ✅ 宫格接入与自检：`gallery/layout.rs` 单测 4 例（2→3 列滑入/滑出/文件夹→文档淡化、收敛、
   滞后带、reduced 即时终态、同列排序瞬时替换）；`tests/layout.rs` 离屏集成测试
   `gallery_resize_across_columns_reflows_and_returns`（1440 4 列 → 800 2 列 → 回 4 列）；
   既有宫格布局/转场/悬停测试全绿。**2026-12-15 所有者实机验收通过（手感很好）。**

**验证标准（组件化跑通判据）**：仓库宫格接入时，只提供槽位数据与 `LayoutSpec`，不改
`ui/motion/layout.rs` 与 `gallery/layout.rs` 的通用槽位逻辑；若需要改，说明接口抽象错了，回到原型修正。
本轮 `motion_lab` 以「第二调用者（仓库卡）」数据 / 几何配置切换验证接口，不依赖真实仓库场景。

## 迁移顺序

1. ✅ `motion.rs` → `ui/motion.rs`（Q-100 目录分区）。
2. ✅ W1：拆 `spring.rs`、`presence.rs`；规格表进 `mod.rs`；宫格常数与 `CardSpring` 归 `gallery/motion.rs`。
3. ✅ W1：侧栏、目录面板、设置导航改用 `Presence`，删手拼逻辑。
4. ✅ W1：接入 `reduce_motion`（配置 + 外观页开关 + `Spring::snap` / `Presence` / 转场显式判断）。
5. ✅ W2：卡片悬停按钮参数化（`CardButtons { new, more }`，空集不画按钮），再复用 `card_view`。
6. ✅ W2：转场骨架与快照来源解耦（`ViewKey` + `ViewSource`「视图键 + 主区矩形 + 快照渲染函数」）。
7. ✅ W3：`examples/motion_lab.rs` 原型与参数定稿（当前 k=1200 / c=60 / 滞后带 24px；2026-12-21 由 300/30 提速一倍）→
   `ui/motion/layout.rs`（LayoutSpec / hysteresis_cols / Slide）+ `gallery/layout.rs` 槽位状态机
   + 真实宫格接入 + 单测/离屏集成测试 → **2026-12-15 所有者实机验收通过（A6 已勾选）**。

## 风险与待决

- **动效开关**：已拍板（2026-12-15）做应用内可见开关并随 W1 交付；系统偏好读取（Win32
  `SPI_GETCLIENTAREAANIMATION`）记 backlog 顺延。
- **两套进度源**：Presence 自管时钟（`ui.elapsed`）与 cpui `animate_with` 的进度可能不同步；
  W1 实现统一以 `ui.elapsed` 为准（EaseOut 同款曲线），边缘场景若出现抖动再归一。
- **多轴弹簧**：已定不走 `Spring<N>`——布局过渡高度由卡宽按比例派生，一根 `Spring` 驱动卡宽即可。
- **布局过渡的缩放策略**：已定（2026-12-15 所有者定调）——不做整卡缩放，内容固定字号按当前槽位
  直接重排；仅文件夹↔文档切换做 0.18s 交叉淡化。
- **滚动锚定**：网格总高度随动画卡宽变化，滚动偏移由 cpui scroll 持有、窗口化按上一帧偏移维护
  可见槽位；2026-12-15 所有者实机验收未发现跳动，后续回归若出现再补显式锚定。
- **转场骨架泛化**：W2 已完成（`ViewKey` + `ViewSource`）；第二场景（项目仓库管理）接入时
  自备快照来源即可。Git 集成（新依赖 / 网络）届时另行走 ADR。
