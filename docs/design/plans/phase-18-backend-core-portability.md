# Phase 18：纯后端内核全量下沉、核心 CLI 化与 UI 可替换契约

- 状态：实现完成待验收（2026-12-23：M1~M4 与核心 CLI/守卫/无头管线全绿，待所有者验收与安装版重建；
  保留现状依赖与 plinth Apache-2.0 快照适配代码；可下沉纯逻辑必须全量下沉；核心不挑 UI 栈且 CLI 化，
  为后续 Agent 接入铺垫）
- 日期：2026-12-23
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3 ·
  [设计 00](../specs/phase-18/00-core-extraction-and-portability.md) ·
  [设计 01](../specs/phase-18/01-self-built-engines-and-deps.md) ·
  [设计 02 核心 CLI 与 Agent 铺垫](../specs/phase-18/02-core-cli-and-agent-groundwork.md) ·
  [调研 29](../research/29-core-boundary-dependency-audit.md) ·
  [ADR-0015](../adr/ADR-0015-independent-markdown-core.md) ·
  [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [ADR-0019](../adr/ADR-0019-backend-core-portability.md) ·
  [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md) ·
  [standards/11](../standards/11-backend-first.md)
- 何时读：实施/验收"把 app 中剩余纯逻辑全部下沉、内核不依赖 UI 骨架、核心 CLI 化"这一阶段前。

## 1. 目标

把 `aimio-app` 中剩余的与 UI 无关的纯逻辑全部下沉到后端（主体为 `aimio-markdown`）：公式、Mermaid、
图片解码/SVG/GIF/远程会话、脚注索引、阅读几何、缓存策略、调色板与零散重复逻辑；后端持有全部类型与
数据，只经最小端口依赖平台能力；**无 cpui 环境可跑通完整 Markdown 管线**。

在此基础上，下沉后的 MD 后端核心提供**无 UI 可运行、确定性、机器可读的 CLI**（`aimio-core`）与
版本化契约，为后续 Agent 接入写文档/契约做铺垫（既不给 Agent 预写空壳文档，也不在本阶段实现 Agent）。

- 谁受益：项目内核可在其它 UI 技术栈复用；app 只剩 UI 适配与交互；消除 `standards/11 §3` 的已知违反项；
  后续 Agent/自动化可直接调用后端核心。
- **本阶段不改变用户可见行为**（排版几何、渲染外观、交互路径保持一致）；**不换依赖、不重写引擎**。

## 2. 范围

### 做

- **媒体引擎迁入 `aimio-markdown::media`**：`math`（TeX 解析/布局/缓存）、`diagram`（Mermaid 解析/布局/
  缓存）、`image`（加载编排/缩放/GIF/SVG 缓存世代 + `RemoteImageService` 远程状态机）；详见设计 00 §4.3。
- **核心自有类型与场景资产**：`scene::VectorAsset`/类型化 `SceneAsset` 取代 `MediaHandle(Rc<dyn Any>)`；
  `DrawOp::{Math,Diagram}` 收敛为通用矢量资产绘制；`PaintBackend` 只画通用图元。
- **端口收窄**：`ports::{TextEngine, RasterCodec, Localizer, PaintBackend}`；删除
  `MediaProvider::{layout_math,layout_mermaid}` 及 math/diagram 句柄（过渡期完成后删）。
- **app 适配收口**：`md_base` 只剩 `CpuiText`/`CpuiCodec`/`CpuiPaint`/`Strings` 适配与绘制；
  `document_theme`/`diagram_theme` 不再复制色值，只做 `scene::Color → cpui::Color` 映射。
- **域内小项**：`preview/footnote.rs` → `semantic::footnote`；`body_width`/`reading_geometry` →
  `render::reading`；`normalize_newlines` 去重；`translate_base::parse_row` 改后端公开入口；
  `gallery/data::effective_sort` 规则归 `aimio-gallery::sort`；`md_base/cache.rs` 策略归核心。
- **纯逻辑测试随迁/补齐**：现有 `preview` 引擎测试迁入后端；新增 `headless_pipeline` 集成测试
  （mock `TextEngine`/`RasterCodec`/`Localizer`，零 cpui 跑通 parse→document→…→scene/query）。
- **核心 CLI 化（设计 02）**：新增 `crates/aimio-cli`（bin `aimio-core`，只依赖后端 crate，零
  `cpui`/`aimio-app`）；v1 命令 `capabilities`/`schema`/`parse`/`document`/`outline`/`links`/`footnotes`/
  `layout`/`scene`/`validate`/`version`/`help`；JSON/JSONL envelope、版本化 schema、结构化错误与退出码、
  stdin/stdout、默认只读无网络；CLI 只做参数/端口注入/序列化，不承载业务逻辑。
- **结构守卫固化**：逻辑 crate manifest/源码禁 `cpui`/`aimio-app`；app 引擎模块不得回潮；
  公开 API 无 UI 类型；`aimio-cli` 零 `cpui`/`aimio-app`。
- **文档同步**：crate README、架构模块图/仓库地图、research/CONTEXT/CHANGELOG/阶段报告；
  CLI 契约与 Agent 接入口径（设计 02 落地时按 `docs/AGENTS.md` 渐进建对外文档）。

### 不做

- 不重写引擎算法/不提升 Mermaid、公式、高亮覆盖与观感（现有 plinth 2026-12-15 Apache-2.0 快照适配
  代码保留，后续在其上改进；属后续 Phase-19 完善规划，见设计 01）；不换 `markdown-rs`、不换/删
  `gif`/`roxmltree`/`fluent-*`/`sha2`/`trash` 等现状依赖。
- 不修改用户可见行为；不实现 Agent/工具调用/协议服务器；不预建对外文档空壳。
- 不更换 UI 框架、不改 `cpui` 快照、不改 `cpui` 适配外的 UI 视觉/交互/动效。
- 不删迁移门面 `crates/aimio-md`/`crates/aimio-richtext`（所有者 2026-12-21 决定先保留）。
- 不引入新外部依赖，不改配置 schema / 缓存格式 / 公开文档格式。

## 3. 交付形态与完成度

| 交付物 | 完成度等级 | 说明 |
|---|---|---|
| 后端引擎/端口/守卫/headless 测试 | 功能完成（默认） | 纯逻辑无 UI；行为与迁移前等价 |
| `aimio-app` 适配收口 | 功能完成（无用户可见变化） | 只换调用路径与适配边界，不做视觉/交互改动 |
| 核心 CLI 与机器可读契约 | 功能完成 | 无 UI 可运行、JSON/JSONL、错误码/退出码、schema/能力自描述 |

> 本阶段无新 UI 交付物（不涉 standards/10 视觉等级）；行为不变由既有 Harness/几何/截图门禁证明。

## 4. 开工前置条件

- 设计 00/01/02 定稿；ADR-0019/0020 经所有者确认生效。
- Phase-17 收尾状态干净；全仓门禁当前全绿；`aimio-app` 既有 Harness/shot/性能基准可直接跑。
- 基线固化计划确认（M0）：现有公式/Mermaid/图片/SVG/GIF 断言与几何基线可迁移。

## 5. 交付物

| 类别 | 清单 |
|---|---|
| 代码 | `aimio-markdown::media`（math/diagram/image）、`semantic::footnote`、`render::reading`、`scene` 类型化资产、`ports` 收窄；`aimio-app` 适配收缩与 `preview` 引擎删除；`aimio-gallery`/`aimio-editor`/`aimio-translate`/`aimio-config` 小项；结构守卫与 headless 测试；`crates/aimio-cli`（`aimio-core`）与 CLI 测试 |
| 文档 | `specs/phase-18/{00-core-extraction-and-portability,01-self-built-engines-and-deps,02-core-cli-and-agent-groundwork}.md`（本阶段实施后状态同步）、`specs/phase-18/report.md`；crate README/架构文档/仓库地图/CONTEXT/CHANGELOG；CLI 能力/契约（自描述 + 后续对外文档） |
| 其他 | 迁移等价基线（几何/断言）；安装版重建（行为不变） |

## 6. 验收场景（逐条可执行；结果记入 report.md）

- [ ] **A1 依赖边界**：`cargo tree -p aimio-markdown`、`cargo tree -p aimio-cli` 及全部逻辑 crate 不含
  `cpui`/`cpui-*`/`aimio-app`；manifest/源码守卫测试通过；逻辑 crate 公开类型无 cpui 类型。
  `Cargo.lock` 未新增第三方包。【一票否决】
- [ ] **A2 引擎清零**：`crates/aimio-app/src/preview/{math,mermaid,md_image,footnote.rs}` 不再存在；
  app 源码无 TeX/Mermaid/SVG/GIF 解析、图片解码编排、远程缓存策略、脚注索引实现；`structure_guard` 固化。
  【一票否决】
- [ ] **A3 无 UI 管线**：`cargo test -p aimio-markdown` 与 `headless_pipeline` 在不构建
  `aimio-app`/cpui 下全绿，覆盖公式、各类 Mermaid、本地图片/SVG/GIF、data URL、远程桩、脚注、表格、
  编辑态源块与 `query` 光标/选区。
- [ ] **A4 行为等价**：全仓 `cargo test --workspace --locked`、clippy `-D warnings`、fmt 全绿；既有
  Harness 行为测试、公式/Mermaid/图片几何断言与迁移前基线一致；`shot` 自查/所有者走查无可见差异。
- [ ] **A5 性能**：200KB/1MB 文档与编辑页热路径基准不劣于迁移前（p95 预算内）；文档可正常打开/滚动。
- [ ] **A6 远程图片**：`RemoteImageService` 单测覆盖 pending/ready/失败去重/取消/字节预算/oversized/
  宽度重置；app 线程+waker 适配行为与现有 Harness 回归一致（含代理/缓存链路既有测试）。
- [ ] **A7 缓存/主题/几何**：`md_base/cache` 策略单测迁入核心等价通过；亮/暗调色板逐项色值等价；
  阅读列宽/页边距 geometry 用例迁入核心通过。
- [ ] **A8 核心 CLI 与 Agent 铺垫**：`aimio-core` 零 `cpui`/窗口可运行全部 v1 命令（`capabilities`/
  `schema`/`parse`/`document`/`outline`/`links`/`footnotes`/`layout`/`scene`/`validate`/`version`/`help`）；
  输出合法 JSON envelope、schema 版本、错误码/退出码符合设计 02；`capabilities`/`schema` 可机器发现；
  同输入确定性输出；正常/无效输入/超限/空输入/损坏输入不 panic；设计 02 契约与安全边界落文档。
  【一票否决】
- [ ] **A9 现状依赖与适配代码保留**：`markdown-rs` 及 `gif`/`roxmltree`/`fluent-*`/`sha2`/`trash` 等
  依赖未删未换；现有 plinth 2026-12-15 Apache-2.0 快照适配代码保留且 `licenses/plinth`/文件头/
  `THIRD-PARTY-NOTICES.md` 完整；未混入当前 GPL-3.0-or-later 上游代码。【一票否决】
- [ ] **A10 文档与门禁**：README/架构/仓库地图/roadmap/CHANGELOG/`report.md` 同步；
  `bash scripts/check-size`、`bash scripts/check-secrets` 通过；安装版重建并经所有者验收。

## 7. 依赖与风险

- 依赖：后续引擎完善（Phase-19 后续规划）以本阶段下沉后的核心结构为落点；本阶段先完成下沉与 CLI 化，
  不启动引擎重写/依赖替换/Agent 实现。图表/公式后续完善需所有者排期与 L2 走查。
- 风险：跨层类型迁移面大（按 M1~M4 分批、每批可编译可测）；SVG 光栅化方式可能影响像素（强制外观等价，
  优先保留算法迁为后端软件光栅）；字体度量差异（用同一 cpui 适配做等价基线，核心算法用固定度量桩锁）；
  `VectorAsset` 缓存/性能（沿用现有缓存键与预算，跑基准）；CLI 契约需版本化并防逻辑回流到 CLI。
- 回滚：每批独立提交；如某批几何/外观回归，先回退该批再修复；不保留长期双套引擎路径。
