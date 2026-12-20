# 会话交接接口

> 模板文件：每轮会话末尾**重写**，不追加式累加（不超过 150 行，规则见 `.agents/README.md`）。

- 更新：2026-12-20 · 会话主题：**Phase-12 统一 Markdown 排版基座（立项 + W0 完成）** · 分支 `main`。

## 当前状态（以 roadmap 为准）

- 治理级别：T2（标准）· 模板版本：v2.1；Phase-1~11、Q-154~Q-165 已闭环；当前版本 0.1.0 未升版。
- **Phase-12 已立项开工**（所有者 2026-12-20 确认；设计稿 §9 四项按推荐口径确认）：
  - `docs/design/plans/phase-12-unified-markdown-base.md`（合同定稿）·
    `docs/design/specs/phase-12/00-unified-markdown-base.md`（设计定稿）·
    `docs/design/adr/ADR-0014-unified-markdown-base.md`（生效，部分取代 ADR-0013）·
    `docs/design/specs/phase-12/w0-audit.md`（W0 审计/基线/探针记录）。
- **W0 已通过（带 1 项移交）**：
  - `crates/aimio-app/src/md_base/` 垂直切片：`RichDoc → LaidDoc/LaidBlock/Item`、行内排版、块高变化下移、
    命中/光标/选区查询、绘制；7 单测通过；200KB 采样 import 46.7ms + layout 29.4ms（测试构建、无缓存/
    无窗口化、非门禁）；绘制冒烟通过；未接入任何用户路径。
  - 覆盖度审计：`RichDoc` 无模型阻断缺口；缺口 G1~G9 均有处置（见 w0-audit §2.3）；G9 表格单元格 `<br>`
    统一口径需在 W1 定（必要时问所有者）。
  - 样本基线：`richtext/tests_baseline.rs`（`BlockWindow::measured_heights` 仅 cfg(test)）；总高一致，
    **全量多宽度/亮暗影子对比工具移交 W1 首批并作 W1 门禁**。
- 已登记 `md_base/`：`docs/architecture/02-app-modules.md`、`crates/aimio-app/AGENTS.md`；
  `md_base/mod.rs` 暂留 `#![allow(dead_code, unused_imports)] // TODO(ADR-0014)`，W1 接入后移除。
- 未改阅读/翻译/编辑/缩略图运行行为；下一步 **W1 统一内核 + 影子对比**。

## W1 首批任务（按设计稿 §6 / w0-audit §5）

1. 全量影子对比工具（多宽度×亮暗、逐块高度/行盒/绘制项；旧预览 vs 新基座并行）与基线清单（W1 门禁）。
2. 基座块级缓存/局部重排/离屏降级/窗口化（200KB/1MB 对齐 Phase-11 门禁）。
3. 缺口处理：G1 定义表、G2 脚注索引、G3 HTML 渲染改吃 raw 片段/runs、G4 图片块解析、G5 行内 HTML
   状态机、G6 frontmatter、G7 任务勾选定位、G8 callout 嵌套源范围（DocPos）；G9 `<br>` 口径定稿。
4. 把 `preview/` 各块环节（inline_text/table/code/math/mermaid/html/footnote/md_image/callout/highlight/
   document_theme 等）迁入 `md_base/`，输入改统一块视图；旧预览保留为唯一用户路径直到影子对比清零。
5. 补全基座契约：完整 `Item` 变体、链接热点/锚点/任务框、显示参数标记显隐排版分支（默认隐藏 + 全局显示）。

## 已确认口径（所有者）

- 解析/渲染/排版唯一基座；预览/翻译回填/编辑/缩略图卡片是覆盖层，只做各自能力；基座永远只有一个。
- 编辑激活 = **整页所有块同时处于编辑态**（不是光标所在块才可编辑）；光标随处游走；块高变化下方整体下移。
- 编辑真源保留富文档模型 `RichDoc`（ADR-0013 核心有效）；阅读/缩略图/翻译也由 Markdown 解析导入统一模型。
- 源码符号显隐是显示设置项（默认隐藏=渲染外观 + 全局「显示 Markdown 标记」开关，落位设置 › 外观、默认关；
  光标接触 reveal 顺延）；复杂块沿用现有显示态；缩略图卡片随 W3 切基座；源码编辑器（ADR-0011）不动。
- 迁移 W0 审计探针 → W1 内核+影子对比 → W2 阅读 → W3 翻译/缩略图 → W4 编辑收编 → W5 清理固化；
  每批门禁未过不进下一批；内部开关不进用户配置；W5 删旧路径与 `tests_align` 并加结构守卫。

## 关键风险 / 注意

- 禁止在 `md_base` 排版层直接读 `aimio-md` AST；禁止模式层自算坐标/行盒/折行/列宽/块间距。
- 迁移期旧路径只接受致命修复；新块/样式只加基座；不留长期双轨。
- 既有对齐口径：亮暗/200KB/1MB 性能预算、Phase-10/11 功能回归、owner 实机走查。
- 工作习惯：文档先行；门禁 fmt/clippy/test/check-size/check-secrets；提交主动、推送/发布须授权。

## 本轮未做 / 边界

- 未做全量多宽度亮暗逐块 diff（W1）；未接入用户路径；未改 `aimio-richtext` 模型（G1/G2 辅助 W1）；未构建安装版。
