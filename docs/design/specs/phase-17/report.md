# Phase 17 阶段进度报告：主页重设计与快速打开

- 日期：2026-12-23
- 本阶段目标（一句话）：把简版主页重做为阅读起点（应用图标 logo + 名称 + 版本、开始动作、最近文档/工作区混排、最近区下方的快速打开入口），并新增 `Ctrl+P` 快速打开弹层在已添加资料库内按名称/路径查找文档与工作区。
- 状态：已完成，所有者验收通过（2026-12-23，含主页重排版）；验收后已重建安装版（未升版本号）。

## 完成了什么（3~5 条，无行话）

- 主页重做（2026-12-23 按所有者反馈对照 `briefs/222`（Winc/Plinth 起始页）重排版）：窄列 420 左对齐、居中偏上；标识区 = 应用图标 logo 44 + `Aimio-MD` 20 + 版本 11 灰（无副标题）；「开始」分组四行动作（新建文档 / 打开文件 / 添加文件夹 / 设置，行高 32、图标 16 居中 x=18、文字 x=36、右侧快捷键胶囊）；「最近」分组文档与工作区混排（最多 8 条、行高 32、图标区分、路径 11 灰紧随名称间隔 10、组头「清空」即时清空两类最近、空态），过滤失效文档与已移除工作区；快速打开入口行移至最近区下方（Search 图标 + 「快速打开…」13 灰 + `Ctrl+P` 胶囊）；点击工作区进其宫格、点击文档沿用原链路；亮暗同口径，页面转场与主页快照同步。
- 新建文档无目录兜底：主页动作与 `Ctrl+N` 共用一套解析——活动工作区 → 当前文档所在目录（旧行为保留）→ 最近使用的工作区 → 弹选文件夹并自动加入资料库再创建 `未命名.md`；取消无动作。
- 最近工作区数据：配置新增 `recent_workspaces`（上限 20、路径归一去重、旧配置默认空、不升格式版本）；添加工作区、进入工作区宫格/其下目录、打开工作区内文档时记录，移除工作区时清理；`aimio-workspace::recent` 负责合并/过滤/排序装配。
- 快速打开弹层：新动作 `quick_open` 默认 `Ctrl+P`（设置 › 快捷键 App 分组可录制）+ 主页入口；范围 = 已添加资料库的 `.md`/`.markdown` 文档 + 工作区根（零 IO 读内存扫描树）；空查询显示与主页同源的「最近」分组（≤8）；非空查询空格分词 AND、大小写不敏感、文件名连续优先、限 50 条 + 截断提示、命中字符 accent 着色；居中偏上浮层（`theme.scrim` 遮罩、120ms 淡入、`reduce_motion` 直显）、↑↓/Enter/Esc/遮罩点击/行点击、选中滚入可见、IME 组合期 Enter 不触发；设置页与模态挂起时不响应，弹层打开期间阻断其它全局快捷键。
- 测试与文档：`aimio-config` / `aimio-workspace` 新增单测与 50k 性能守卫；新增 11 条 Harness 行为测试 + 主页布局锁定测试（`home_layout_matches_reference_column_and_row_grid`：420 列宽、左对齐 x=10/x=36、logo 偏移 66、行高 32、组间距 20/组头 28、入口行紧接最近行、清空右缘内缩 4）；`shot --page home` / `shot --page quick-open` 亮暗与窄窗离屏自查；i18n 中英、pages、roadmap、CHANGELOG、CONTEXT、crate README、术语表同步。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 门禁 | 通过 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets` 全绿（全仓测试首跑一条既有快照像素对比测试偶发失败，单跑与全量复跑均通过） |
| A2 主页视觉 | 通过（AI 自测） | 离屏 `home` 亮/暗 1400×900 与窄窗 900×620 对照 `briefs/222` 与设计稿 §3：logo 44 + 名称/版本、分组题、行高 32、图标/文字左缘 x=18/x=36 对齐、快捷键胶囊、路径紧随名称、快速打开入口在最近区下方；布局锁定测试通过；页面转场与快照沿用既有测试（全绿） |
| A3 最近区 | 通过（AI 自测） | 文档+工作区混排与失效过滤（`aimio-workspace::recent` 单测）；点击工作区进宫格、点击文档打开、清空清零并显示空态（Harness 测试） |
| A4 动作与新建兜底 | 通过（AI 自测） | 四行动作触发对应流程；无工作区点新建文档 / `Ctrl+N` 请求 `new-document-in`，选目录后自动添加工作区并创建打开 `未命名.md`；有活动工作区直接创建 |
| A5 快速打开 | 通过（AI 自测） | 匹配/排序/截断/命中区间/中文单测；Harness 覆盖入口、空查询最近、过滤、↑↓ 边界、Enter 打开文档/工作区、Esc / 再次 `Ctrl+P` / 遮罩关闭、行点击、空态、截断提示、设置页屏蔽、弹层阻断其它快捷键、IME 组合 Enter 不提交 |
| A6 边界与性能 | 通过（AI 自测，有保留） | 工作区打开走 `gallery::open` 与既有转场；50k 条目实测见下（预算边缘）；未保存确认路径复用 `open_document` 既有逻辑（未单独 Harness 断言） |
| A7 文档同步 | 通过 | 设计稿/方案/报告、pages、roadmap、CHANGELOG、CONTEXT、crate README、术语表已更新 |
| 所有者验收 | 通过 | 2026-12-23 所有者实机验收通过；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（未升版本号） |

### 性能实测（`aimio-workspace::quick_open::tests::search_50k`）

- 样本：50,000 条条目（文档条目 50k，查询 `file-4999`，单次取前 50）。
- release（opt-level 2 + LTO）：5 次采样 **best 7.79ms / avg 8.10ms**（41 命中）；dev 测试 profile（opt-level 1）：best 8.95ms / avg 9.13ms。
- 结论：处于 8ms 目标边缘（最坏上限规模；ASCII 快路径已零分配）。常规工作区规模远低于预算；若后续实测影响输入，按设计风险预案做扁平预计算索引或改后台线程（不预建）。

## UI 走查

| 页面/视图 | 目标等级 | 达成等级 | 走查清单（10 §6） | 所有者目测 |
|---|---|---|---|---|
| 主页 | L2 | L2 | 离屏亮/暗/窄窗/悬停/空态与 Harness 行为测试通过；`tmp/shots/phase17-home-*.png` | 通过（2026-12-23） |
| 快速打开弹层 | L2 | L2 | 离屏亮/暗/窄窗与 Harness 行为测试通过；`tmp/shots/phase17-quick-open-*.png` | 通过（2026-12-23） |

## 架构接缝核对

- 后端归属（ADR-0016）：最近工作区配置/上限/去重/清空归 `aimio-config`；最近条目合并装配、新建文档落点、快速打开条目收集/匹配/排序/命中区间归 `aimio-workspace`（新模块 `recent`、`quick_open`，零 UI，依赖守卫通过）；`aimio-app` 只留弹层状态、渲染与编排（`workspace/home.rs`、`shell/quick_open.rs`）。
- 共用接缝：主页最近与快速打开「最近」分组共用 `recent_entries`；`Ctrl+N` 与主页「新建文档」共用 `App::new_document_flow`；打开文档/工作区复用 `open_document` / `gallery::open`（转场与侧栏分档联动继承）；弹层挂根层 `title_bar::root` 末尾（Q-189 根层纪律）。
- 配置兼容：`recent_workspaces` 走 `serde(default)`，`FORMAT_VERSION` 未升；`normalize_config_paths` 同步规范化为去重。

## 体量核对（standards/04 §7）

- 活文档：新增 1 篇（Phase-17 报告）→ 总数以 `check-size` 为准（软上限 150）；超限篇目：无
- 账本：ADR 新增 0；research 新增 0
- `.agents/`：工作文件 2/10；CONTEXT ≤150 行
- 代码：新增 >600 行源码文件：无（`shell/quick_open.rs` 504、`workspace/home.rs` 重排后 ≤600、`aimio-workspace/src/quick_open.rs` 拆出单测后 ≤600、`aimio-config` 拆出 `recent.rs` 守线）
- 依赖：新增 0
- `tmp/`：本地自检截图 8 张（Phase-17，本地不入库）

## 规范复查（standards/09 四问）

- 有漏洞吗：50k 最坏规模匹配处于预算边缘（已登记风险）；弹层遮罩对底层滚轮是否完全隔离未单独断言（遮罩覆盖指针，实机确认）；未保存确认路径复用既有 `open_document`，未单独 Harness 断言。
- 过严吗：无发现。
- 过松吗：IME 仅 Harness preedit 组合模拟，未真机输入法手测；主页行/弹层行沿用既有 canvas 行（无 Tab 焦点环，与侧栏/卡片口径一致）。
- 冗余或矛盾吗：新建文档兜底保留「当前文档所在目录」旧行为，已回写设计稿 00 §2.3；其余实现与设计稿一致。

## 已知问题与风险

- 50k 条目最坏规模匹配 ~8.1ms（release）处于目标边缘；常规规模无影响。
- 清空最近同时清空宫格/列表「最近访问」排序值（设计已知影响，语义一致）。
- 快速打开「最近」可能含单独打开、未添加工作区的外部文档（与主页同源，设计已说明）。
- 弹层遮罩下滚轮隔离、极矮窗口主页滚动、真实微软拼音组合输入 Enter 行为已随 2026-12-23 实机验收走查确认通过。
- 已重建安装版 `dist/aimio-md-0.1.0-setup.exe`（2026-12-23，未升版本号）；未推送。

## 对下阶段的影响

- 收藏可复用「最近」分组的组头/行几何与 `aimio-workspace` 条目装配先例；快速打开后续扩展（全文搜索/命令面板/扁平索引）按 backlog/风险触发再立项。

## 文档更新清单

- 新增：`docs/design/specs/phase-17/report.md`
- 修订：`docs/design/plans/phase-17-home-and-quick-open.md`、`docs/design/specs/phase-17/00-home.md`、`docs/design/specs/phase-17/01-quick-open.md`、`docs/design/ui/pages.md`、`docs/design/roadmap/00-roadmap.md`、`CHANGELOG.md`、`.agents/CONTEXT.md`、`docs/glossary.md`、`crates/aimio-workspace/README.md`、`crates/aimio-config/README.md`
