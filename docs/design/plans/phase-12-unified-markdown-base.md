# Phase 12：统一 Markdown 排版基座

- 状态：定稿（2026-12-20 所有者评审后确认「开始实现」；设计稿 §9 四项按推荐口径确认）；2026-12-21 所有者确认架构收口方向：Markdown 后端核心独立为总分组/总后端 crate `aimio-markdown`（内含 `parse`/`document` 等类）+ 分层分类覆盖，先立设计（[ADR-0015](../adr/ADR-0015-independent-markdown-core.md) / [后端分层](../specs/phase-12/01-md-backend-layering.md) / [覆盖矩阵](../specs/phase-12/02-syntax-coverage-matrix.md) / [app 可独立后端清单](../specs/phase-12/03-app-backend-extraction-inventory.md)），评审后按 M1~M4 迁移，再进 W4/W5
- 日期：2026-12-20（2026-12-21 架构修订）
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1 ·
  [ADR-0014](../adr/ADR-0014-unified-markdown-base.md)（部分被取代） ·
  [ADR-0015](../adr/ADR-0015-independent-markdown-core.md) ·
  [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [设计稿](../specs/phase-12/00-unified-markdown-base.md) ·
  [后端分层设计](../specs/phase-12/01-md-backend-layering.md) ·
  [语法覆盖矩阵](../specs/phase-12/02-syntax-coverage-matrix.md) ·
  [app 可独立后端清单](../specs/phase-12/03-app-backend-extraction-inventory.md) ·
  [ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md)（部分被取代） ·
  [ADR-0009](../adr/ADR-0009-gallery-vector-thumbnails.md) · [ADR-0011](../adr/ADR-0011-self-built-source-editor.md)

## 1. 目标

把整个软件的 Markdown 解析/渲染/排版收归唯一基座：一份统一文档/块视图（`aimio-richtext::RichDoc`）→
一个排版内核（`md_base/`：整页方框流 `LaidDoc/LaidBlock/Item`、唯一绘制与几何查询、块级缓存/局部
重排/降级）。阅读（预览）、翻译回填/对照/仅译文、编辑、缩略图卡片都是基座之上的覆盖层，只实现各自
特有交互与显示参数。编辑激活时整页所有块同时处于编辑态，块高变化时下方块整体下移；源码符号显隐为
显示设置项。验收通过后删除第二套排版与对齐断言，并以结构守卫防止再生。

## 2. 范围

### 做

- **W0 审计与探针**：`RichDoc` 对预览块/行内/元信息的覆盖度审计；编辑页 vs 预览现状差异基线采集；
  基座垂直切片探针（段落/标题/列表/表格/代码/公式/图片 的 `LaidDoc` + 几何查询 + 绘制）与
  200KB/1MB 性能预估；接口契约定稿（修订设计稿）。
- **W1 统一内核 + 影子对比**：`md_base/` 实现统一块视图输入、全部块排版环节迁入、块级缓存/局部重排/
  降级、几何查询、绘制；旧预览保留为唯一用户路径，新内核并行影子对比。
- **W2 阅读切换**：阅读页默认走基座 `LaidDoc`（链接/任务/脚注/lightbox/选择复制/大纲/滚动/查找/主题），
  内部开关可回退旧预览；稳定后删除旧预览排布与 `BlockWindow`。
- **W3 翻译与缩略图切换**：`translate_view` 与 `gallery/thumb` 接基座，删除 `render_markdown`/`RowWindow`/
  重复缩略渲染分派。
- **架构收口 M0~M3（2026-12-21 插入，先设计后改）**：按 [ADR-0015](../adr/ADR-0015-independent-markdown-core.md) /
  [后端分层设计](../specs/phase-12/01-md-backend-layering.md) / [覆盖矩阵](../specs/phase-12/02-syntax-coverage-matrix.md) /
  [app 可独立后端清单](../specs/phase-12/03-app-backend-extraction-inventory.md)：
  M0 设计评审 → M1 `aimio-markdown` 总后端骨架（`parse` 承接原 `aimio-md`、`document` 承接原 `aimio-richtext`、
  semantic 等类）+ 语义归一 → M2 渲染/排版核心 + app 端口适配并切换
  内部调用 → M3 图片/徽标/HTML 混排入口收口（等价归一 + 既有双路径门禁全绿）。通过后再进 W4/W5；W4/W5 在
  新核心上收口并删除旧 `preview`/`md_base` 残片与双轨；app 内其它可独立后端按 03 清单分批下沉。
- **W4 编辑收编**：编辑页排版/绘制切基座；保留交互覆盖层；落地整页全块编辑态、块高变化下方下移与
  滚动锚定；显示参数：默认隐藏标记 + 设置页「显示 Markdown 标记」全局开关（默认关，落位设置 › 外观），
  复杂块沿用现有显示态（源码框+预览/直接编辑）；删除 `richtext/` 自算 layout/paint/几何与 `tests_align`。
- **W5 清理与固化**：删旧路径/开关/死代码；结构守卫（禁止模式层几何计算、第二套块绘制、排版层直读
  AST）；同步架构文档/ADR/roadmap/CHANGELOG/阶段报告；保留长期回归基线与性能基准。

### 不做（明确排除）

- 不改 `aimio-md` 解析语义/大纲/原文偏移；不改 `aimio-richtext` 往返保真、事务/撤销语义与未编辑块原字节
  保留；不改原文边界（仅保存写回原文；翻译/导出只产出派生内容）。
- 不重写源码编辑器（ADR-0011）与分栏源码侧；不改配置格式以外的既有行为（仅新增显示开关按现有配置
  规则递增）；不改 cpui、不引入外部渲染库、不复制 Winc 代码；新增独立逻辑 crate `aimio-markdown`
  作为 Markdown 总后端（ADR-0015，吸纳 `aimio-md`/`aimio-richtext` 为 `parse`/`document`
  类；零 UI 依赖）；按 ADR-0016 与 [03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md)
  将其它 UI 无关纯逻辑按域归后端分组并暴露入口，app 零纯逻辑；不为每模块造 crate。
- 不做新编辑功能（块拖拽/多选/属性面板等既有顺延项）；首期不做光标接触处 reveal（列为后续显示参数）；
  不主动改视觉基线（统一后外观=现预览视觉，差异限 W0 审计登记项）。

## 3. 交付形态与完成度

| 交付物 | 完成度等级 | 说明 |
|---|---|---|
| 统一排版基座与各覆盖层接入 | 功能完成（默认） | 单测 + Harness 行为测试 + 性能基准 + 结构守卫 |
| 阅读/编辑/翻译/缩略图视觉回归 | **L2**（精修，视觉零变化） | 走 `examples/shot.rs` 亮暗自检，所有者实机走查；不宣称新增视觉 |

## 4. 开工前置条件

- ADR-0014 生效；Phase-12 设计稿定稿；本 Phase 合同定稿（2026-12-20 所有者确认开工，§9 四项按推荐口径）。
- 基线门禁：Phase-10/11、Q-165 已验收，`cargo test --workspace --locked` 与 `xtask selfcheck` 通过。

## 5. 交付物

| 类别 | 清单 |
|---|---|
| 代码 | `crates/aimio-app/src/md_base/`（统一基座）；`aimio-richtext` 覆盖缺口补齐（如需）；`workspace/panes.rs`、`translate/translate_view.rs`、`gallery/thumb/`、`richtext/` 接入/收编；`richtext/` 旧排版删除；结构守卫检查 |
| 文档 | `docs/design/specs/phase-12/`：设计稿、W0 审计/基线/探针记录、阶段报告 `report.md`；ADR/架构文档/roadmap/CHANGELOG 同步 |
| 其他 | 样张/基线数据、200KB/1MB 性能数据、亮暗截图（tmp 不入库）、阶段报告 |

## 6. 验收场景（逐条可执行；结果记入 `report.md`）

- [ ] A1 同一块同外形：同一文档、同宽、同主题下，阅读（锁住）、编辑（解锁）、翻译对照中的同一块（段落/
  标题/列表/表格/代码/callout/公式/图片/脚注）高度、块 top、行基线一致（差 ≤0.01px）；锁↔解锁切换对应块
  不跳动。【一票否决】
- [ ] A2 整页编辑态：解锁后任意块可直接点选/输入，无需先激活某块；跨块拖选/Shift 选择、跨块复制/剪切/
  粘贴/删除/撤销正常。【一票否决】
- [ ] A3 块高变化下移：块内增/删行或改块类型后，该块高度变化、下方所有块整体平移相同距离；未变块复用
  排版缓存；光标与视口不跳。
- [ ] A4 标记显示开关：默认隐藏=渲染外观，编辑仍整页可用；打开「显示 Markdown 标记」后标记以次要色显示，
  光标/选区/删除仍在正确位置；关闭恢复且无残留移位。
- [ ] A5 复杂块显示态：代码/表格单元格/公式/Mermaid/HTML/frontmatter/图片源码框的进出显示态不改块身份、
  由同一基座排版；退出后外观与阅读一致；块高变化时下方块随动。
- [ ] A6 翻译模式：全文回填/逐段对照/仅译文/流式回填/选区翻译/导出正常；译文块与原文块共用基座外观；
  原文文件不被改写。
- [ ] A7 缩略图卡片：卡片与同缩放正文首屏样式/布局一致，亮暗跟随；无第二套块渲染。
- [ ] A8 单一输入边界：`md_base` 不直接读取 `aimio-md` AST；全仓无第二套块排版/绘制。【一票否决】
- [ ] A9 性能：200KB steady/scroll/type p95 ≤16.7ms 且不劣于 Phase-11 基线；1MB 打开/滚动/输入不劣于
  Phase-11 报告值；大文档降级生效且只保留一套策略。
- [ ] A10 零回归矩阵：既有阅读/翻译/编辑 Harness 行为测试全绿；`cargo fmt --all -- --check`、`cargo
  clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo
  xtask selfcheck --perf --shots`、`scripts/check-size`、`scripts/check-secrets` 全通过；亮暗截图经所有者
  走查。【一票否决】
- [ ] A11 结构守卫：全仓只剩一套块排版/绘制实现；模式层无坐标/行盒/折行/列宽/块间距计算；删除的旧代码
  无残留死路径。
- [ ] A12 原文边界：仅保存动作写回原文；翻译/导出/缩略图/阅读只读派生。

## 7. 依赖与风险

- 依赖：[设计稿](../specs/phase-12/00-unified-markdown-base.md) §8 风险表；W0 覆盖度审计与垂直切片探针是
  前置门（不通过先报所有者调整，不静默降级）；每批 W 门禁未过不进入下一批。
- 风险：`RichDoc` 覆盖缺口、阅读从声明式流布局改为自建几何的回归风险、200KB/1MB 性能回退、整页可编辑
  的几何/滚动锚定复杂度、迁移期双轨漂移；缓解见设计稿 §8 与 roadmap 风险簿。
