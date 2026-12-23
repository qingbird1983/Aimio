# Phase 18 阶段进度报告：纯后端内核全量下沉、核心 CLI 化与 UI 可替换契约

- 日期：2026-12-23
- 本阶段目标（一句话）：把 `aimio-app` 中与 UI 无关的公式/Mermaid/图片引擎、缓存与纯逻辑全部下沉到后端，端口收窄为四个最小能力，同时交付无 UI 的 `aimio-core` CLI 与零 UI 守卫证明内核不挑 UI 栈。
- 状态：实现完成待验收（2026-12-23：M1~M4/CLI/守卫/无头管线/门禁/自检图/安装包全部就绪，待所有者验收）。

## 完成了什么（3~5 条，无行话）

- **媒体引擎下沉 `aimio-markdown::media`**：公式（TeX 解析/盒子布局/`MathCache`）、Mermaid（解析/flow、sequence、class、er、state、pie 布局/`DiagramCache`）、图片（`RasterImage`/`ImageContent`/`ImageCache` 两代缓存、data URL/本地文件解码编排、GIF 多帧与 `GifPlayer`、SVG 子集解析、`RemoteImageService` 16/64MiB 预算 LRU/oversized/inflight 状态机）。零 `cpui`/零 `aimio-app`；PNG/JPEG/WebP 字节点解码经 `RasterCodec`。
- **端口与场景资产收口**：端口只剩 `TextEngine`/`RasterCodec`/`Localizer`/`PaintBackend`；删除 `MediaProvider`/`MediaHandle`/`Any` downcast；新增 `scene::{VectorAsset, VectorItem}` 与类型化 `SceneAsset::{Vector, Raster, Gif, Svg}`，公式/Mermaid 统一输出 `VectorAsset`，`DrawOp::{Math,Diagram}` 保留旧变体但指向矢量资产；`LayoutCache` 收口块/公式/图表/图片/远程缓存与宽度重置/目录切换/远程注入策略。
- **app 清零引擎**：删除 `preview/{math,mermaid,md_image}`（含旧测试）；`md_base` 只剩 `CpuiText`/`CpuiCodec`/`Strings`/通用 `CpuiPaint`/`LayoutCache` 转发/`remote` 线程与 waker 适配；`preview/svg_paint.rs` 仅为 SVG 绘制适配；亮暗图表样式由核心 `DiagramStyle` 提供。
- **核心 CLI v1**：`crates/aimio-cli`（bin `aimio-core`）12 命令、JSON envelope/schema/错误码/退出码、stdin/stdout、确定性 `FixedMetrics` 与 `HeadlessCodec` 桩；零 `cpui`/`aimio-app`。
- **测试与守卫**：新增 `tests/headless_pipeline.rs`（`import`/semantic→typeset→scene/query，覆盖公式、Mermaid 各图、本地图/SVG/GIF、data URL、远程桩、脚注、表格、编辑态源块与光标/选区/大纲/命中）；`aimio-markdown/tests/dependency_guard.rs` 扩展为全部逻辑 crate manifest/源码零 UI 依赖；`aimio-app/tests/structure_guard.rs` 固化 `preview/{math,mermaid,md_image}` 与引擎符号禁止回潮；核心既有行为测试改用真实引擎 + 固定 `RasterCodec` 桩；app 既有 239 项等全量测试保持通过。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 五连门禁 | 通过 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets` 全绿 |
| A2 无头管线 | 通过 | `headless_pipeline` 2 条（全媒体场景 + 编辑态源块/预览）；无 cpui/aimio-app 参与 |
| A3 逻辑 crate 零 UI | 通过 | `dependency_guard` 7 条（含 12 个逻辑 crate manifest/源码扫描）；CLI `dependency_guard` 通过 |
| A4 app 引擎清零/不回潮 | 通过 | `structure_guard` 8 条 + `phase15_structure_guard` 1 条；`preview/{math,mermaid,md_image}` 不存在 |
| A5 视觉自查 | 通过（AI 自测） | `cargo xtask selfcheck --shots` 通过并生成 `tmp/shots/selfcheck/*.png` 10 张；另截公式/图表/图片区域 `preview-formula.png`、`preview-media.png`、`preview-images.png` 目测：行内公式/块公式/失败回退、Mermaid 各图、SVG 图片、引用/提示块正常 |
| A6 安装包 | 已重建（待验收） | `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist/aimio-md-0.1.0-setup.exe`（7,311,677 B，2026-12-23 09:01，未升版本号） |
| A7 文档同步 | 通过 | 设计 00/01/02 与报告、方案 18/19、ADR-0019/0020、roadmap、CHANGELOG、CONTEXT、根/app AGENTS、crate README 同步 |
| 所有者验收 | 待验收 | 2026-12-23 实现完成；待所有者实机验收（安装包已就绪） |

### 自检偶发记录

- `cargo xtask selfcheck --shots` 首跑时 `aimio-app` lib 单测 `gallery::snapshot::settings_transition_tests::list_page_snapshots_stay_list_for_workspace_and_roots` 并行下偶发失败一次（`diff=6000 px`），该用例单跑与全量复跑均通过，二次 `selfcheck --shots` 全通过；属既有快照对比测试并行偶发，已登记 roadmap 测试待查项，与本阶段媒体迁移无代码交集。

## 架构接缝核对

- 后端归属（ADR-0016/0019）：公式/Mermaid/图片引擎与缓存归 `aimio-markdown::media` 与 `typeset::LayoutCache`；端口仅四最小能力；场景只输出自有类型与类型化资产（`scene/asset.rs`）；app 只保留 cpui 颜色/字体映射、`CpuiPaint` 通用图元绘制、`CpuiCodec` 平台位图解码、远程下载线程/waker 与交互覆盖层。
- 依赖：按 ADR-0020 保留全部现状依赖与 plinth 旧 Apache-2.0 快照适配代码；`aimio-markdown` 新增使用 workspace 既有的 `gif`/`roxmltree`（无新第三方包，`Cargo.lock` 依赖关系更新）。
- 行为等价：既有阅读/编辑/宫格/数学/图表/图片测试与新无头管线均通过；公式/Mermaid 坐标与颜色在 `to_vector_asset` 中仅做类型/坐标系换算，未改算法。

## 体量核对（standards/04 §7）

- 活文档：新增 1 篇（本报告）→ 总数以 `check-size` 为准（软上限 150）；超限篇目：无
- 账本：ADR 新增 0；research 新增 0（ADR-0019/0020 已在前序定稿）
- `.agents/`：工作文件 2/10；CONTEXT ≤150 行
- 代码：新增 >600 行源码文件：无（`scene/asset.rs` 拆分；`md_base/tests_remote_images.rs` 拆分；`scene/build.rs` 597 行）；`check-size` 全部通过
- 依赖：新增 0（`gif`/`roxmltree` 为 workspace 既有依赖移入 core 使用）
- `tmp/`：本地自检截图 14 张（Phase-18，本地不入库）

## 规范复查（standards/09 四问）

- 有漏洞吗：SVG 光栅化暂保留 app 侧 cpui 绘制适配（核心只解析 `SvgDoc`）；`preview/diagram_theme.rs` 目前无生产消费者，仅保留调色板等价测试（标注 `allow(dead_code)`）；`SceneAsset::Vector` 的公式/Mermaid 转换在排版期完成一次并随块缓存复用。
- 过严吗：无发现。
- 过松吗：旧引擎单元测试随目录删除未逐条迁入核心；改由核心 `headless_pipeline`、既有行为测试与 app 集成测试覆盖，后续可在 Phase-19 完善引擎时补充专项单测。
- 冗余或矛盾吗：`DrawOp::{Math,Diagram}` 暂保留旧变体（设计 00 §4.1 允许 Phase-18 作为指向新矢量资产的过渡别名），后续可合并为单一 `VectorAsset` DrawOp。

## 已知问题与风险

- 首次 `selfcheck --shots` 并行偶发 `list_page_snapshots_stay_list_for_workspace_and_roots` 失败，复跑通过；未定位根因，已登记 roadmap 测试待查项。
- 未做真实机窗口/安装版实机走查（离屏 Harness + `shot` 自检已过）；待所有者实机验收。
- 安装包 `dist/aimio-md-0.1.0-setup.exe` 已重建（7,311,677 B，0.1.0 未升，待验收）；未推送。
