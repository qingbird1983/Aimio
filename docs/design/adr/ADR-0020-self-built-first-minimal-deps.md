# ADR-0020：现状依赖保留与 plinth Apache-2.0 快照适配代码保留

> **2026-12-23 修订：决策 1 中“不引 resvg”的依赖口径已被 [ADR-0021](ADR-0021-resvg-svg-rendering.md) 修订（SVG 图片改用 resvg 解码）。**

- 状态：生效（2026-12-23 所有者最终口径并定稿：保留现状依赖与旧快照适配代码，不重写、不换解析库；
  全量下沉 + 核心 CLI 化为强制项）
- 日期：2026-12-23
- 关联：[ADR-0004](ADR-0004-self-built-markdown-upgrade.md) · [ADR-0008](ADR-0008-i18n-crate-aligned-with-winc-plinth.md) ·
  [ADR-0019](ADR-0019-backend-core-portability.md) · [调研 29](../research/29-core-boundary-dependency-audit.md) ·
  [调研 30](../research/30-plinth-markdown-research.md) ·
  [设计 01](../specs/phase-18/01-self-built-engines-and-deps.md) ·
  [设计 02 CLI 与 Agent 铺垫](../specs/phase-18/02-core-cli-and-agent-groundwork.md) ·
  [Phase-18 合同](../plans/phase-18-backend-core-portability.md) · [standards/02](../standards/02-coding.md)

## 背景

前期规划曾提出"去掉可自研依赖、clean-room 重写 plinth 适配引擎、评估换 `pulldown-cmark`"；所有者
2026-12-23 重新定调并确认四点：

1. **必要的依赖保留**：不要求全部自研，也不换掉现状解析库/底层依赖；`markdown 1.0`（markdown-rs）
   继续使用，不为换而换。
2. **旧快照代码可保留**：plinth 当前上游自 v0.1.0（2026-12-20）起已改 GPL-3.0-or-later，但历史版本
   （v0.0.8 及更早、以及本仓 2026-12-15 适配时的 Apache-2.0 快照）按 Apache-2.0 保留；本仓已适配的
   高亮/公式/Mermaid 代码来自该旧快照，**可以继续保留并在其上修改完善**，按 Apache-2.0 保留
   版权/许可声明（`licenses/plinth/`、文件头、`THIRD-PARTY-NOTICES.md`）。
3. **当前 GPL-3.0 上游只学思路**：不得从当前 GPL-3.0-or-later 仓库复制/翻译/结构性照搬任何新代码；
   后续查看 plinth 演进只取高层思路，改进写在我们自己的适配文件里。
4. **下沉与 CLI 化是硬要求**：所有与 UI 无关的纯逻辑必须下沉到后端核心（ADR-0019 全量清单，不因
   "依赖保留"而留在 app）；下沉后的 Markdown 后端核心必须不挑 UI 技术栈，且核心操作 CLI 化、输出
   机器可读，为后续 Agent 接入写文档/契约做铺垫。

## 决策

1. **依赖保持现状**：`markdown 1.0`（markdown-rs）、`gif`、`roxmltree`、`fluent-bundle`/`unic-langid`/
   `sys-locale`（dev `fluent-syntax`）、`sha2`、`trash`、`unicode-segmentation`、`icu_segmenter`、
   `serde`/`serde_json`、`ureq`、`rfd`、`cpui*`、`winresource` 均保留；不执行去依赖/换解析库的计划。
   新增依赖仍按 `standards/02` 附录 A 与 ADR 门槛管理。
2. **保留并继续维护旧 Apache-2.0 快照适配代码**：高亮（`render/highlight/**`）、公式（`media::math`
   的 TeX 解析/布局）、Mermaid（`media::diagram` 解析/布局，class/state/er 等自研部分并存）不再要求
   clean-room 重写；保留现有文件头/`licenses/plinth/`/NOTICE，后续覆盖扩展、观感改进、性能优化都在
   这些 Apache-2.0 适配文件之上进行。**不得**把当前 GPL-3.0 上游的新代码/补丁复制或翻译进来；需要
   新能力时按公开规范自行实现或基于已有 Apache-2.0 文件修改。
3. **自研范围收缩**：不再以"全自研/依赖最少"为目标；保留成熟底层，产品逻辑与体验改进聚焦现有适配
   引擎；新功能仍遵守 ADR-0016/0019（后端优先、自有类型、端口收窄）。
4. **全量下沉 + UI 无关 + CLI 化**（无条件）：
   - `aimio-app` 中全部与 UI 无关的纯逻辑（公式/Mermaid/图片解码/SVG/GIF/远程会话、脚注索引、阅读
     几何、缓存策略、调色板与零散重复逻辑等）必须下沉到 `aimio-markdown` 等后端 crate（设计 00）；
   - 核心自有类型（Color/Rect/FontSpec/VectorAsset/SceneAsset 等），端口仅保留 `TextEngine`/
     `RasterCodec`/`Localizer`/`PaintBackend`（设计 00 §4），换任何 UI 技术栈均可实现端口跑通；
   - 下沉后的 MD 后端核心提供无 UI 的 CLI/自动化接口（设计 02）：稳定命令、JSON/JSONL 输出、结构化
     错误、退出码、stdin/stdout、`capabilities/schema` 自描述；CLI crate 只依赖后端 crate，不依赖
     `cpui`/`aimio-app`。为后续 Agent 接入先沉淀 CLI 契约与文档，不在本轮实现 Agent 本身。
5. **旧决策关系**：本 ADR 生效后取代 ADR-0004 中"复制/适配 plinth"在"是否继续维护适配代码"上的
   限制（保留旧 Apache-2.0 适配并允许在其上改进；自研方向、不引 tree-sitter/katex-rs/resvg、KaTeX
   字体与许可纪律继续有效）；不改 ADR-0008（Fluent 与 `.ftl` 规范继续有效）。取代前期本 ADR 草案中
   "自研替换依赖/clean-room 重写/换 pulldown-cmark"的条款。
6. **验收**：以全量下沉清单清零、逻辑 crate 零 `cpui`/`aimio-app`、headless 管线、CLI 行为与 JSON
   契约测试、`check-size`/`check-secrets` 与全仓门禁为准；许可合规审查保留旧 Apache-2.0 声明且无
   GPL-3.0 上游代码流入。

## 否决的备选

- **全自研/去依赖/换 `pulldown-cmark`**：所有者确认无此要求且增加回归风险；否决。
- **要求 clean-room 重写高亮/公式/Mermaid**：现有旧 Apache-2.0 快照适配代码可合法保留并继续完善，
  重写投入大且非当前目标；否决（后续如个别模块确需重写另行评估）。
- **从当前 plinth 上游取新代码合入适配文件**：上游 GPL-3.0-or-later，与 Apache-2.0 适配文件混用会
  带来许可冲突；否决，只读思路。
- **只下沉部分、引擎仍留 app**：违反 ADR-0019/standards/11 与"内核不挑 UI 栈"目标；否决。

## 后果

- 正：不折腾依赖与解析库，稳定推进真正目标（全量下沉 + UI 无关核心 + CLI/Agent 铺垫）；旧适配代码
  保留降低回归与工作量；许可边界清晰（旧 Apache 保留、新 GPL 不取）。
- 负：保留代码的后续质量/覆盖仍需自行改进；需持续维护 `licenses/plinth` 声明与 Apache 合规；全量
  下沉与 CLI 化工作量集中在 Phase-18，按设计 00/02 分批交付。
- 说明：ADR 为提议态；生效前旧声明与依赖照旧保留。
