# Phase 2 阶段进度报告（写给非技术读者）

- 日期：2026-12-15
- 本阶段目标（一句话）：把应用里的动效整理成可复用标准库，完成第二场景前置解耦，并给文档库宫格补上「窗口拉伸/列数变化时平滑重排」的无限画布式布局过渡。

## 完成了什么（3~5 条，无行话）

- **动效有了统一标准件（W1）**：弹簧、出现/消失状态机、时长表各自归位；侧栏、目录面板、设置导航共用同一套出现/消失逻辑；设置·外观新增「减少动效」开关，开启后所有动效（含宫格弹簧与转场）直接到终态（Windows 系统偏好读取留待后续）。
- **为第二场景铺路（W2）**：宫格卡片的悬停按钮改为可配置集合（空集合不画按钮）；页面转场的「意图 / 位图合成 / 降级」骨架与宫格快照来源解耦，仓库宫格接入时自备视图键与快照即可复用。
- **宫格布局过渡（W3）**：拉宽/收窄窗口过列数阈值时，既有卡片槽位一起回缩或放大，新槽位从右侧滑入、旧槽位向右侧滑出；卡片内容固定字号直接重排，排序/增删瞬时替换（不按卡片飞行）；仅文件夹卡与文档卡互相切换时做 0.18 秒交叉淡化；默认手感为 `k=300 / c=40 / 滞后带 24px`，由独立原型实机定稿。
- **债务清理（W4）**：界面语言下拉与模型商文案走统一文案表；删除无调用方的旧解析接口；免费翻译源出错时显示响应体里的原因。
- **自检与文档**：新增槽位状态机单测 4 例、真实宫格 4→2→4 列离屏集成测试 1 例；架构、目录树、设置页表、CHANGELOG、CONTEXT 与阶段报告同步。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1（一票否决）门禁 | 通过 | `fmt --check` / `clippy --workspace --all-targets -D warnings` / `check --workspace --all-targets` / `test --workspace --locked` 全绿；`check-size` 仅既有 briefs/tmp 软提醒；`check-secrets` 通过。 |
| A2 W1 结构 | 通过 | `ui/motion/` 为 `mod/spring/presence/layout`；规格表唯一真源；宫格常数与 `CardSpring` 在 `gallery/motion.rs`；侧栏/目录/设置导航走 `Presence`。 |
| A3 W1 开关 | 通过 | 配置 `reduce_motion` + 外观页开关 + 重启保持单测通过；2026-12-15 所有者实机测试「减少动效」有效（关闭动效生效）。 |
| A4 W2 前置 | 通过 | `CardButtons` 空集仍可点击；转场骨架 `ViewKey` + `ViewSource`；既有 Enter/Exit/Switch、连点与降级集成测试全绿。 |
| A5 W3 原型 | 通过 | `examples/motion_lab.rs` 可运行并通过 `--shot` 自检；2026-12-15 所有者实机确认「感觉对了」并定稿 `k=300 / c=40 / 滞后带=24px` 与槽位模型，记入 `architecture/03`。 |
| A6（一票否决）W3 宫格接入 | 通过 | 列数 2↔3↔4、平滑/反向、槽位回缩/滑入/滑出、内容直排瞬切、文件夹↔文档淡化、`reduce_motion` 即终态已接入；槽位状态机单测 4 例 + `gallery_resize_across_columns_reflows_and_returns` 离屏集成测试 + 既有布局/转场/悬停测试全绿；**2026-12-15 所有者实机验收通过（手感很好）：拖窗 2↔3↔4、反向与滚动锚定正常，A6 已勾选**。 |
| A7 W4 债务 | 通过 | Q-115/Q-116/Q-117 各有复现/回归测试，无静默跳过项。 |
| A8（一票否决）回归 | 通过 | 既有宫格动效（Q-087/Q-088）、设置/翻译/文件链路测试零回归；W3 宫格手感 2026-12-15 所有者实机确认；Phase-1 §1~§10 所有者验收通过，仅 §10「卸载式清理」blocked（未安装过，暂缓）。 |
| A9 文档同步 | 通过 | `architecture/03`、`architecture/02`、`pages.md`、`phase-2-motion-kit.md`、roadmap、CHANGELOG、CONTEXT、本报告均已更新。 |

## UI 走查（仅启用 standards/10 且本阶段含 UI 交付时必填；其余写"不适用"）

| 页面/视图 | 目标等级 | 达成等级 | 走查清单（10 §6） | 所有者目测 |
|---|---|---|---|---|
| 文档库宫格（W3 布局过渡） | L2 | L1（既有） | 自动化布局/状态测试通过；拖窗 2↔3↔4、反向与滚动锚定走查正常 | 2026-12-15 通过（手感很好） |
| 设置·外观（减少动效开关，W1） | L2 | L1（既有） | 开关行为与持久化单测通过 | 2026-12-15 通过（关闭动效有效） |

> 宣称 L3 的页面：目标等级未达成或走查未全过 = 一票否决，不得打 `phase-N.end`。

## 架构接缝核对

- 动效原语在 `ui/motion/layout.rs`（不读 `App` / `Card`），宫格槽位状态机在 `gallery/layout.rs`，渲染接入在 `gallery/mod.rs`；与 `architecture/02` 目录分区及 `architecture/03` 接缝一致。
- `gallery/layout.rs` 使用单轴 `Spring` 驱动卡宽，纸高/行高按比例派生，未引入 `Spring<N>` 多轴泛化；`reduce_motion` 由场景传入，`ui/` 仍不读 `App`。
- 未改动 `motion_lab` 以外的组件内部接口；第二调用者（仓库宫格）后续接入复用同一套页面转场 `ViewSource`、`CardButtons` 与布局原语。

## 体量核对（standards/04 §7）

- 活文档：总数 29 篇（软上限 150）；本阶段新增 1 篇（本报告）；超限篇目：无。
- 账本：ADR 新增 0 篇 / research 新增 0 篇（W1~W4 未达 ADR 门槛）。
- .agents/：工作文件 2（上限 10）；CONTEXT 行数：≤150。
- 代码：新增 >600 行文件：无。
- 依赖：新增 0 个（准入表无需更新）。
- tmp/：文件数 57（>20 既有提醒，待单独清理）。
- 豁免登记：govern verify 的 .zcode 目录豁免沿用既有登记。

## 规范复查（standards/09 四问，逐篇结论）

- 有漏洞吗：`architecture/03` 已补布局过渡实现落位与滚动锚定说明；`gallery-cards.md` 未重复登记 W3 网格过渡（归 architecture/03，避免两份真源）。
- 过严吗：无新发现。
- 过松吗：`tests/layout.rs` 已补真实宫格跨列重排测试；滚动锚定暂无专门自动化断言，纳入所有者实机目测项。
- 冗余或矛盾吗：`pages.md` 宫格与设置页行已同步 W1/W3 备注；`phase-2-motion-kit.md` W3 行已按实际文件落位修订。

## 已知问题与风险

- **Phase-1 卸载式清理未验（blocked）**：本项目尚未安装过，缺少卸载场景；待首次安装后补验，暂不阻塞。
- **滚动锚定**：W3 实机验收未发现跳动；后续回归若出现视口跳动，再补显式锚定。
- `check-size` 既有提醒：briefs 95 > 30、tmp 57 > 20（非本阶段引入）。
- Q-098 外部条件（CI cpui 路径、更新源指向原项目）仍为发布前阻塞；i18n 宏级 CI 消费检查仍在 backlog。

## 对下阶段的影响

- Phase-2 A1~A9 全部通过（A3 减少动效开关与 Phase-1 §1~§10 已由所有者实机确认；仅卸载式清理 blocked 暂缓）；Phase-2 可结项。功能面已具备进入 Phase-3 规划的条件；发布仍需 Q-098 外部条件由所有者决策。
- 仓库宫格（第二场景）实现时可直接复用 `Card` 绘制、`CardButtons`、`ViewSource` 转场与 `ui/motion/layout.rs` 原语；无需改动布局过渡内部。

## 文档更新清单

- `docs/architecture/03-motion-library.md`：W3 实现落位/参数/交付验证状态/风险更新。
- `docs/architecture/02-app-modules.md`：`ui/motion/layout.rs`、`gallery/layout.rs` 目录树与说明。
- `docs/design/ui/pages.md`：宫格 W3 布局过渡备注、设置·外观减少动效开关。
- `docs/design/plans/phase-2-motion-kit.md`：W3 实际落位、A5/A6 与 A3/A8 验收记录、风险已定。
- `docs/design/roadmap/00-roadmap.md`：Phase-2 行状态更新。
- `docs/design/specs/phase-2/report.md`：本报告。
- `CHANGELOG.md`：W3 布局过渡条目。
- `.agents/CONTEXT.md`：交接卡重写。
- `docs/design/specs/phase-1/acceptance.md`：记录 2026-12-15 所有者 §1~§10 验收通过与卸载式清理 blocked。
- `docs/design/specs/phase-1/report.md`：Phase-1 阶段报告（验收通过收尾）。
