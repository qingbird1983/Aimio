# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**Phase-18 已完成并所有者验收通过（全量下沉 + 核心 CLI + 守卫/无头管线/安装包）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Phase-17 已完成并所有者验收通过（2026-12-23）**，安装版已重建（`dist/aimio-md-0.1.0-setup.exe`，未升版本号）。
- **Phase-18 已完成并所有者验收通过（2026-12-23）**：安装包已重建 `dist/aimio-md-0.1.0-setup.exe`（未升版本号）；roadmap 已移入已完成/已验收表；ADR-0019/0020、设计 00/01/02、方案 18 定稿；
  M1~M4 与核心 CLI 全部完成，门禁全绿；验收后按约定重建安装版（默认不升版本号）。
  - M1：脚注索引 → `document::footnote`（`semantic::footnote` 重导出）；阅读列宽/几何 → `render::reading`
    （`aimio-config` 映射 `BodyWidth → ColumnWidth`）；`normalize_newlines` 复用；宫格排序 →
    `aimio-gallery::{to_sort_spec, effective_sort}`。
  - 核心 CLI v1：`crates/aimio-cli`（bin `aimio-core`）12 命令、JSON envelope/schema/错误码/退出码、
    stdin/stdout、`FixedMetrics`（`TextEngine`）与 `HeadlessCodec`（`RasterCodec` 桩）、`PlainLocalizer`；
    零 cpui/aimio-app。
  - 媒体引擎全量迁入 `aimio-markdown::media`：
    - `media::math`：TeX 解析/盒子布局/`MathCache`（度量走 `TextEngine`，输出 `MathBox` → `to_vector_asset`）。
    - `media::diagram`：Mermaid 解析/flow·sequence·class·er·state·pie 布局/`DiagramCache`
      （`DiagramStyle` 用核心调色板/排版，输出 `DiagramLayout` → `to_vector_asset`）。
    - `media::image`：`RasterImage`（RGBA `Arc<[u8]>`）/`ImageContent`/`ImageCache`（本地/data 两代缓存）/
      `decode`（data URL、本地文件、GIF 多帧、SVG 子集入核心；PNG/JPEG/WebP 经 `RasterCodec`）/
      `GifPlayer`/`RemoteImageService`（LRU/oversized/inflight 状态机；网络只归 `aimio-update`）+ `svg` 子集解析。
  - 端口收窄：`ports::{TextEngine, RasterCodec, Localizer, PaintBackend}`；删除 `MediaProvider`/`MediaHandle`/
    `MathAsset`/`DiagramAsset`/`ImageAsset`（`Any` downcast 清零）。
  - 类型化资产：`scene::{VectorAsset, VectorItem, SceneAsset}`（`Vector(Rc<VectorAsset>)` / `Raster` / `Gif` / `Svg`）；
    `typeset` 的公式/Mermaid 直接输出 `Rc<VectorAsset>`；`DrawOp::{Math,Diagram}` 保留旧变体但指向 `SceneAsset::Vector`。
  - app 清理：删除 `preview/{math,mermaid,md_image}`（含旧测试）；`md_base` 只剩 `CpuiText`/`CpuiCodec`/`Strings`/
    `CpuiPaint` 通用矢量与位图绘制/`LayoutCache` 转发/`remote` 线程+waker 适配；`preview/svg_paint.rs` 为 SVG 绘制适配；
    `diagram_theme` 仅作调色板等价映射（`allow(dead_code)`）。
  - 测试/守卫：核心新增 `tests/headless_pipeline.rs`（import→semantic→typeset→scene/query，覆盖公式/Mermaid 各图/
    本地图/SVG/GIF/data URL/远程桩/脚注/表格/编辑态）；`aimio-markdown/tests/dependency_guard.rs` 扩到全部逻辑 crate
    零 cpui/aimio-app；`aimio-app/tests/structure_guard.rs` 固化 `preview/{math,mermaid,md_image}` 不得回潮与引擎符号
    禁入；app 壳测试 fixture 改真实核心引擎 + `RasterCodec` 桩（`tests/common`、m1a/m1b/m3/m4/scene_query/typeset_flow）。
  - 依赖按所有者裁决全部保留（markdown/gif/roxmltree/fluent/sha2/trash/unicode-segmentation/icu_segmenter/serde/ureq/rfd/cpui*）；
    plinth 旧 Apache-2.0 快照适配代码保留，当前 GPL-3.0 上游只学思路不复制；Phase-19 顺延。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` 全绿。
- `bash scripts/check-size` 通过（仅既有 `briefs/`、`tmp/` 提醒）；`bash scripts/check-secrets` 通过。
- 行为等价：核心既有测试（m1a/m1b/m3_image/m4/scene_query/typeset_flow 等）与 app 既有测试全部通过（真实引擎+固定桩）。
- `cargo xtask selfcheck --shots` 通过：生成 `tmp/shots/selfcheck/*.png` 10 张；另截 `preview-formula.png`/`preview-media.png`/`preview-images.png` 目测公式/图表/SVG/提示块正常。
- 安装包已重建：`dist/aimio-md-0.1.0-setup.exe`（7,311,677 B，2026-12-23 09:01，未升版本号），已所有者验收通过。
- 偶发：首跑 selfcheck 时 app lib 的 `list_page_snapshots_stay_list_for_workspace_and_roots` 并行失败一次（diff=6000px），单跑/全量复跑与二次 selfcheck 通过；已登记 roadmap 测试待查项。

## 下一步

- Phase-18 已验收通过（2026-12-23），安装版已重建（0.1.0 未升）；无进行中 Phase。
- 后续按 roadmap §3 backlog 排期；Phase-19 顺延（在现有 Apache-2.0 快照适配代码上改进 Mermaid/公式/高亮覆盖与观感、扩 CLI 域命令），启动需所有者明确安排。
- 验证命令：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets`、
  `cargo xtask selfcheck --shots`；推送/建分支/PR 须所有者明确要求。
## 风险 / 待留意

- 本机无 cpui 外的字体系统：核心几何测试用固定 `TextEngine` 桩，真实字体度量经 app `CpuiText` 已有行为测试兜底。
- SVG 光栅化采用原 cpui 绘制适配（核心只解析为 `SvgDoc` 并存入 `SceneAsset::Svg`），未做后端 RGBA 软件光栅；外观与之前等价。
- `SceneAsset::Vector` 的公式/Mermaid 转换在排版期完成并随块缓存复用；`paint_math_box`（编辑页行内公式浮层）每次预览转换一次。
- `preview/diagram_theme.rs` 当前无生产消费者（仅调色板等价测试），保留 `#![allow(dead_code)]`，后续图表 UI 适配或删除。
