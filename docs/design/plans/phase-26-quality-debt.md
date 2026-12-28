# 方案：Phase 26 质量债轮——测试并行恢复与长函数清理

- 状态：Q-223 已验收（2026-12-28）；Q-224 已验收（2026-12-28）；Phase-26 质量债轮收口
- 日期：2026-12-28
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3.1/§4 · [调研 33](../research/33-ponytail-audit-2026-12-24.md) · [standards/07 测试](../standards/07-testing.md) · [ci.yml](../../../.github/workflows/ci.yml)
- 何时读：接手 Q-223（测试并行恢复）或 Q-224（长函数清理）的实现、验收，或查本轮口径时

## 1. 目标

本轮收口两笔质量债：恢复全仓测试默认并行（本地标准全量命令与 CI 去掉 `--test-threads=1`），并按「一个函数一提」清理长函数与贴 600 行门禁顶的文件，去掉后续迭代的固定验证成本与门禁贴顶压力。

- 给谁用：开发者与协作者（更快的全量验证、更易读改的代码）；用户间接受益于更稳的回归与更快的发布。
- 解决什么问题：CI 全量测试串行约 10~16 分钟；并行下曾多轮出现偶发失败（缩略图点击、列表快照、宫格面包屑转场、layout 多条、IME、workspace 链接、图片缓存等，单跑均通过），根因指向进程级共享状态与异步加载时序；非测试 200 行以上长函数约 22~28 个（调研 33 记 28 个，roadmap 旧记约 22 个，开工先重扫核定），4 个文件贴 600 行门禁顶（`gallery/transition.rs` 599、`aimio-editor/src/model.rs` 599、`scene/build.rs` 596、`boot.rs` 593），再往里加功能就会破闸。

## 2. 范围

### 做

- **Q-223 测试并行恢复**：定位并根治测试共享状态 / 异步加载时序类串扰；`.github/workflows/ci.yml` 与本地标准全量测试命令去掉 `--test-threads=1`，恢复默认并行；连续多次全量并行全绿；补齐必要的隔离/回归测试防复发。
- **Q-224 长函数清理**：开工重扫（2026-12-28，修正 raw string 扫描误报）勘误——非测试 `fn` ≥200 行 **27 个**；≥300 行 **7 个**：`tex/table.rs lookup` 488（既有长度豁免：纯字面查表 match，保留不拆）、`richtext/mod.rs render` 412、`richtext/context_menu.rs render` 398、`reading_base/overlay.rs layers` 378、`richtext/input.rs handle_input` 377、`typeset/code.rs layout_code` 337、`typeset/blocks_table.rs layout_table` 323（首扫误报的 `workspace/path.rs plain` 349 实为 8 行，非长函数；调研 33 旧列的 `scene/build.rs build`、`flow/graph.rs build` 已 <200）；文件 ≥590 行 **9 个**：`app.rs` 600、`workspace/dir_view.rs` 599、`query/mod.rs` 595、`ui/menu_system.rs` 595、`document/history/mod.rs` 594、`richtext/input.rs` 593、`typeset/blocks_table.rs` 592、`document/model.rs` 592、`richtext/mod.rs` 591。
  **本轮处理结果**：6 个 ≥300 函数全部拆分（`layout_code` → 行循环/卡底/胶囊/按钮；`layout_table` → 单元格/行背景/单元格内容/复制按钮；`richtext render` → preedit/布局/画布收尾/覆盖层；`context_menu render` → 状态收集/菜单构建/命令执行；`overlay layers` → 命中区/选择复制；`input handle_input` → 指针/IME/按键）；9 个贴顶文件全部外移留余量（`app.rs`→`app_runner.rs`、`dir_view.rs`→`dir_view/cache.rs`、`query/mod.rs`→`query/page.rs`、`menu_system.rs`→`menu_system_render.rs`、`history/mod.rs`→`history/store.rs`、`blocks_table.rs`→`typeset/table_layout.rs`、`model.rs`→`document/model/rich_doc.rs`、`richtext/mod.rs`→`richtext/render.rs`、`richtext/input.rs`→`richtext/input/keys.rs`）；余量另拆 4 个 200+（`inline_spans.rs build_spans`、`flow/list.rs outdent_item`、`document/edit/ops.rs apply_link`、`tex/parser/command.rs command_node`）。剩余 17 个 200~299 函数未清，去向见 roadmap §3.1 代码卫生行。

### 不做（明确排除）

- 不改任何用户可见行为、UI、CLI 契约；不新增依赖；不做功能/优化类 backlog。
- 不顺手做其它 backlog 项（roundtrip 长尾、行内公式 CJK、多格式查看、主页收藏、翻译质量等）。
- 长函数清理只做函数级拆分与外移，不做设计重写或模块重组。
- 不通过删除测试、放宽断言、`ignore` 或新增串行开关来回避 flaky。
- 不改 CI 五门禁组合（除 test 步骤去掉串行参数）。
- 验收后不重建安装版（两项均不改 exe 行为）。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 拆两轮顺序：Q-223 先行、Q-224 随后 | 两个 Q 各自独立验收，方案共用一个 phase-26 文档 | 两项互不相干；并行恢复收益立即（后续每轮回归都省时），且需多轮并行观察稳定性，先做它 |
| 并行 flaky 按共享状态类别逐类定位根因 | 排查进程级静态状态（i18n locale、转场快照、SVG/图片缓存、字体/渲染全局）与异步加载/虚拟时钟类测试，修成独立实例或明确同步判据 | 历史 flaky 单跑通过、并行或慢机失败，指向共享状态与竞态；只修表象会复发 |
| 验收看重复全量，不只看单次 | 本地与 CI 默认并行；本地连续 3 次全量并行全绿，CI 流水线以并行方式验证 | flaky 是偶发问题，一次通过不证明修好 |
| 长函数冒头优先 + 一个函数一提 | 先重扫勘误，再拆 ≥300 的 8 个函数与 ≥590 行贴顶文件外移；余量分批，行为等价 | 先消除 600 行门禁贴顶与最大阅读成本；机械拆分便于审 diff、不引入行为变化 |
| 纯内部改动，不重建安装版 | 验收只凭代码门禁与测试证据 | 无用户可见变化，重建无收益 |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Q-223 测试并行恢复 | CI 与本地标准全量测试默认并行；共享状态隔离修复与防复发测试 | 并行全量连续 3 次全绿；fmt / clippy -D warnings / check-size / check-secrets 通过 | [roadmap §1](../roadmap/00-roadmap.md) |
| Q-224 长函数清理 | 重扫勘误 + ≥300 的 6 个函数拆分（`lookup` 豁免）与 ≥590 行贴顶文件 9 个外移 + 余量 200+ 分批拆；未清 17 个登记去向 | 行为不变；全量测试通过；贴顶文件低于 600 闸；门禁全绿 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

> 逐条可执行；验收结果如实记录（passed / failed / skipped / not run，不混用）。

- [x] A1 Q-223：基础工作流 `ci.yml` 与本地标准全量测试命令不再带 `--test-threads=1`，默认并行。
- [x] A2 Q-223：本地并行全量测试连续 3 次全绿（实际连续 10 轮 1312 passed / 0 failed / 1 ignored，无偶发失败；`tmp/q223-full-final-r1..10.log`）。
- [x] A3 Q-223：CI 并行全量测试流水线通过（2026-12-28 v0.1.1 发布时 main CI run `52210815813` 全绿，首次验证默认并行 test；验收当时未 push 曾记 not run）。
- [x] A4 Q-224：开工重扫结果已回写勘误 roadmap §3.1 长函数数字与贴顶文件清单。
- [x] A5 Q-224：≥300 的 7 个函数（`lookup` 保留既有查表豁免）已处理、≥590 行贴顶文件 9 个已外移留余量；余量另拆 4 个、剩余 17 个 200~299 函数的去向已写入 roadmap §3.1 / CHANGELOG。
- [x] A6 两项：fmt / clippy -D warnings / check-size / check-secrets 全绿；无新增依赖、无用户可见行为变化。

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| flaky 根因分散在多个共享状态与异步测试，可能一次收不完 | 风险 | 开工先重扫并并行跑定位失败清单，按类修；仍不能全部消除时逐条登记去向并如实报所有者，不静默保留串行 |
| 本轮可能不推送，CI 并行验证需等下次 push | 风险 | 本地连续 3 次并行全量作证据；CI 侧标 not run，由下次正常 push 验证 |
| 长函数清理跨 app / markdown 多文件，可能引入回归 | 风险 | 一个函数一提、行为等价、每批后全量测试；余量收不完即登记去向 |
| 调研 33 数字与当前实际可能漂移 | 待定 | 开工第一步重扫核实并勘误看板；不阻塞立项 |
