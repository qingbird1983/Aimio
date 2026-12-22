# Phase-18 设计 00：纯后端内核全量下沉与 UI 可替换契约

- 状态：定稿（2026-12-23 所有者定稿，Phase-18 开工）
- 日期：2026-12-23
- 关联：[Phase-18 合同](../../plans/phase-18-backend-core-portability.md) ·
  [设计 01 依赖与 plinth 适配代码保留](01-self-built-engines-and-deps.md) ·
  [设计 02 核心 CLI 与 Agent 铺垫](02-core-cli-and-agent-groundwork.md) ·
  [调研 29](../../research/29-core-boundary-dependency-audit.md) ·
  [ADR-0015](../../adr/ADR-0015-independent-markdown-core.md) ·
  [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [ADR-0019](../../adr/ADR-0019-backend-core-portability.md)（提议） ·
  [standards/11](../../standards/11-backend-first.md) · [Phase-12 03 清单](../phase-12/03-app-backend-extraction-inventory.md)
- 何时读：实施纯逻辑下沉、定义/改造核心端口与自有类型、验证"内核换 UI 技术栈也能跑通"前。

## 1. 目标与非目标

**目标**：把 `aimio-app` 中所有与 UI 无关的纯逻辑干净下沉到后端 crate（主体是 `aimio-markdown`），
后端持有全部类型与状态；`aimio-app` 只剩 cpui 映射、字体/位图/平台适配、交互覆盖层与页面装配。
本阶段**不改变用户可见行为**（排版几何、渲染外观、交互路径保持一致），只改归属与类型边界，并提供
"无 cpui 也能跑通整条 Markdown 管线"的可执行证明。

**非目标**：

- 不重写引擎算法或提升 Mermaid/TeX/高亮覆盖与观感——现有 plinth Apache-2.0 快照适配代码保留，后续
  在现有文件上改进（属后续 Phase-19 完善规划，见设计 01）；不更换现状依赖/解析库。
- 不更换 UI 框架（仍 cpui）；不引入新外部依赖；不改 `cpui` 快照。
- 不实现 Agent 本身；只做核心 CLI 化与 Agent 接入口径铺垫（设计 02）。
- 不删迁移门面 `crates/aimio-md`、`crates/aimio-richtext`（所有者 2026-12-21 决定先保留；本轮仅让
  调用方尽量改经 `aimio_markdown::{parse,document}`，待 owner 触发退役）。
- 不改 `Ai`/窗口交互/视觉规格；不改配置 schema 与缓存格式。

## 2. 现状与必须解决的问题

- `aimio-markdown` 主链路零 UI，但 `preview/math`（3,523 行）、`preview/mermaid`（7,148 行）、
  `preview/md_image`（3,711 行）、`preview/footnote.rs`（157 行）仍在 app（[调研 29 §2](../../research/29-core-boundary-dependency-audit.md)）。
- 绕过点：`ports::MediaProvider::layout_math/layout_mermaid` 把引擎留在 app；`ports::MediaHandle(Rc<dyn Any>)`
  让核心只持不透明句柄、由 app 下转具体类型；`md_base::cache` 在 app 做缓存世代/远端需求；app
  `document_theme`/`diagram_theme` 复制核心调色板；app 直读 `aimio_md::Document` 构脚注索引。
- 结果是：核心的"数据所有者"不完整；换一套 UI 必须重写 math/mermaid/SVG/GIF/缓存/脚注/主题适配，
  与"内核可替换 UI 栈"目标矛盾；同时违反 `standards/11 §3` 禁止清单与 §1.4 例外登记要求。

## 3. 目标架构与所有权

```
aimio-markdown（零 cpui / 零 aimio-app / 零 UI 状态；自有类型）
├─ parse/           Markdown → 自有 AST + 字节偏移（保留现状 markdown-rs 依赖；API 不变）
├─ document/        RichDoc + 往返 + 事务（只消费 crate::parse 自有类型）
├─ semantic/        L1 语义归一（唯一解析/归一 Markdown 内联与 HTML 片段）
│  └─ footnote      脚注编号索引（新增；app preview/footnote.rs 迁入）
├─ render/          L2 渲染样式（调色板/排版/高亮唯一源）
│  ├─ colors         DocumentColors / SyntaxColors / DiagramColors（唯一色值源）
│  ├─ reading        列宽/页边距几何（原 app body_width + reading_geometry）
│  └─ highlight/     现有 Apache-2.0 快照适配代码保留（后续在本地文件上改进；API 不变）
├─ media/           【新增】纯逻辑媒体引擎（不依赖 UI 框架）
│  ├─ math/          TeX 子集解析/盒子布局/缓存 → VectorAsset（原 preview/math 迁入）
│  ├─ diagram/       Mermaid 解析/图布局/缓存 → VectorAsset（原 preview/mermaid 迁入）
│  └─ image/         分类/加载编排/缩放/GIF/SVG/缓存/远程会话（原 preview/md_image 迁入）
├─ typeset/          L3 唯一排版引擎（经 TextEngine 度量，经 media 取已布局媒体）
├─ scene/            L4 场景：自有 Color/Rect/FontSpec/FontMetrics/VectorAsset/DrawOp/Hit/A11y
├─ query/            命中/选区/光标/锚点/跳转几何
└─ ports.rs          最小能力端口：TextEngine / RasterCodec / Localizer / PaintBackend
```

其它域零散下沉（小项，不改行为）：

- `aimio-editor::normalize_newlines` 去掉 app 重复实现（`editor/view/input.rs` 改调公开入口）。
- `aimio-translate`/`aimio-markdown`：`translate_base::parse_row` 的"Markdown → RichDoc + 脚注索引"
  组合降为后端公开入口（`document::parse_rich` 或 translate 调用公开 parse+footnote 入口，app 不再装配）。
- `aimio-gallery::sort` 吸收 `gallery/data.rs::effective_sort` 的目录覆盖决策（当前目录 → 全局回退）。
- 阅读列宽 `BodyWidth` 映射归 `aimio-config`（已依赖 `aimio-markdown`）→ 核心 `render::reading::ColumnWidth`。

### 3.1 后端归属判定（standards/11 §1.3；能力 → 归属 → 入口 → App 职责）

| 能力/数据 | 能否脱离 UI 单测 | 归属与公开入口 | App 保留（只做适配/交互） |
|---|---|---|---|
| TeX 解析/盒子布局/缓存 | 能 | `aimio_markdown::media::math::{parse, layout, MathCache, MathBox, MathError}`；输出 `VectorAsset` | 实现 `TextEngine`（含 KaTeX 字体角色映射）；`CpuiPaint` 只画 `VectorAsset` 通用图元 |
| Mermaid 解析/图布局/序列/饼图/缓存 | 能 | `aimio_markdown::media::diagram::{parse, layout, DiagramCache, DiagramLayout, DiagramError}`；输出 `VectorAsset` | 同上；失败回退文案经 `Localizer` 取 key；不再持解析/布局知识 |
| 图片分类/加载编排/缩放/缓存世代 | 能 | `aimio_markdown::media::image::{ImageStore, ImageCache, RasterImage, load_data_url, load_local}` | `RasterCodec` 实现（PNG/JPEG/WebP 字节 → `RasterImage`）；把 `RasterImage` 转 cpui `Bitmap` 供绘制 |
| GIF 解码（首帧/帧） / SVG 子集解析与几何 | 能 | `media::image::{gif, svg}`（保留既有 `gif`/`roxmltree` 依赖；现状依赖保留，不做自研替换） | 无；只接收解码/光栅结果或矢量图元 |
| 远程图片会话/缓存预算/失败去重 | 能 | `media::image::remote::RemoteImageService`（请求队列/就绪/失败/LRU/16/64MiB 预算/4 inflight） | 线程池 + `ui.waker()` 驱动 `aimio-update` 下载；把结果回填 `complete()`；绘制 |
| 公式/图表/图片缓存世代与宽度重置策略 | 能 | 并入 `media` 各引擎缓存与 `typeset::LayoutCache`；app 只持 `LayoutCache` 句柄 | 持句柄、调 layout/scene；不写淘汰/重置规则 |
| 脚注编号索引（引用首现序 + 未引用定义续号） | 能 | `aimio_markdown::semantic::footnote::FootnoteIndex::build(&Document)` | 覆盖层按编号跳转与高亮；不建索引 |
| 阅读列宽/页边距几何 | 能 | `aimio_markdown::render::reading::{ColumnWidth, column_width, ReadingGeometry, geometry}` | 把 `config::BodyWidth` 映射 `ColumnWidth`；渲染用返回值 |
| 主题色/语法色/图表色调色板 | 能 | `aimio_markdown::render::{colors, diagram}` 唯一源（`scene::Color`） | `document_theme`/`diagram_theme` 只保留 `to_cpui(scene::Color)` 单函数，不再复制字段 |
| 文本测量/字体度量 | 否（字体系统依赖平台/UI 栈） | 端口 `ports::TextEngine::{measure, metrics}` + `scene::{FontSpec, FontMetrics, FontRole}` | cpui `FontSystem` 适配（含 KaTeX 字体栈注册）；另一 UI 栈实现同一 trait 即可 |
| PNG/JPEG/WebP 位图解码 | 否（平台编解码能力） | 端口 `ports::RasterCodec`（字节 → `RasterImage`），核心编排缩放/缓存/GIF/SVG | 用 cpui `Bitmap::from_{png,jpeg,webp}` 实现并转 RGBA；无 UI 测试用桩 |
| 布局/场景绘制、命中/交互、菜单/IME/粘贴/文件对话框/系统语言 | 否（UI/平台界面） | `PaintBackend`、`Localizer`；系统语言留 `aimio-platform`/媒体适配 | 全部 UI 适配与覆盖层保留 app |

## 4. 接口与数据设计

### 4.1 核心自有媒体类型（替换 `MediaHandle(Rc<dyn Any>)`）

- `scene::VectorAsset { width: f32, height: f32, ops: Vec<VectorItem> }`：自有矢量/文本图元
  （`Path { cmds, fill, stroke }`、`Text { rect, baseline, text, font: FontSpec, color }`、`Rect`/`Circle` 复用自有类型），
  坐标相对资产左上；`VectorItem` 只含核心类型。公式、Mermaid、SVG（可选 rasterize）统一产出它。
- `DrawOp` 调整：`Math`/`Diagram` 合并为 `DrawOp::VectorAsset { asset: AssetId, rect, anchor, a11y }`
  （保留现有 `Math`/`Diagram` 的锚点/无障碍载荷语义；Phase-18 先保留旧枚举变体别名到新资产，内部切换后删除）；
  `Scene.assets` 改为类型化枚举 `SceneAsset::{Vector(VectorAsset), Raster(RasterImage), Gif(..), Svg(..)}`，
  去掉 `MediaHandle` 的 `downcast`；`PaintBackend` 只按枚举分发通用图元。
- `semantic::image` 保留来源/格式/状态分类；`MediaProvider` trait 删除 `layout_math`/`layout_mermaid` 与
  `MathAsset`/`DiagramAsset`/`MediaHandle`（过渡期可保留 deprecated 直到调用方切完，最终删除）。
- 公式/图表错误不再由 app 本地化字符串返回：核心返回类型化 `MathError`/`DiagramError`（含 kind、原因、
  源码范围），由 `typeset` 通过 `Localizer` key 取回退文案（与现有 `preview-mermaid-*` 等文案键兼容）。

### 4.2 端口（换 UI 栈时的最小契约；全部定义在 `aimio-markdown::ports`）

| 端口 | 方法（语义） | cpui 适配（现 app） | 其它 UI 栈/无头测试 |
|---|---|---|---|
| `TextEngine` | `measure(text, &FontSpec) -> f32`；`metrics(&FontSpec) -> FontMetrics`；字体解析/回退由实现负责 | `CpuiText` 包 `cpui::FontSystem`，`FontRole::Math`→KaTeX 字体栈、`Code`→等宽 | 任意文本栈；测试用固定宽度字体表（`FixedText` 放测试支持） |
| `RasterCodec` | `decode(&[u8], hint: RasterHint) -> Result<RasterImage, RasterError>`（png/jpeg/webp 由实现识别） | 调 `cpui::Bitmap::from_*` 取 RGBA 转 `RasterImage` | 测试用内存 RGBA 桩；其它栈可用任意解码器 |
| `Localizer` | `text(key)` / `text_with(key, arg)`（保留现有） | `aimio-i18n` | 测试用 key 直返/表驱动 |
| `PaintBackend` | `paint(&Scene, viewport)` | `md_base::CpuiPaint`：DrawOp/VectorAsset/Raster 映射 cpui 绘制 | 任意渲染器；无头测试不实现（只断言 Scene） |

- 文件读取：`media::image` 内部用 `std::fs` 读本地文件（后端文件域能力，非 UI）；data URL 在核心解析；
  远程只经 `RemoteImageService` 发请求，不在核心联网。
- `RemoteImageService`：核心状态机 API（示意）——`request(url, px)` / `pending() -> Vec<Request>` /
  `complete(url, Result<RasterImage, String>)` / `cancel(url)` / `ready(url) -> Option<Arc<ImageEntry>>` /
  `tick()`；字节预算、LRU、oversized、inflight=4、失败去重规则全部核心；App 只提供线程池与 waker，
  下载调 `aimio-update` 既有远程图接口（不新增网络面）。
- 字体角色：沿用 `FontRole`（`Body/Heading/Code/…/Math`），必要时增 `MathSymbol`/`DiagramLabel` 之类
  角色，只表达"用什么字形类别"，具体字体文件/回退仍由适配器拥有。

### 4.3 `media` 子模块内部划分

- `media/math/`：`tex/`（解析）、`layout/`（盒子布局）、`mod.rs`（`MathCache` + 公开 facade）；布局用
  `TextEngine` 度量、`scene::Color`、自有 `Rect`；`MathBox`→`VectorAsset` 转换；缓存键 = 源码 + display +
  size + color + 字体缩放（保留现口径）。
- `media/diagram/`：`parse/`、`flow/`、`layout/`、`sequence/`、`class/`、`er/`、`state/`、`pie/`、`mod.rs`
  （`DiagramCache`）；当前 Phase-18 按现有算法原样迁入（只换类型）；后续覆盖/观感改进在现有 Apache-2.0
  适配文件上进行（非本轮）。
- `media/image/`：`mod.rs`（`ImageStore`/`ImageCache`/`ImageContent` 自有类型）、`decode.rs`（base64/data URL/
  字节→`RasterImage` 编排 + 基于 `RasterCodec` 的 PNG/JPEG/WebP）、`gif.rs`、`svg/**`（Phase-18 先迁，
  仅把 `cpui::Color` 换 `scene::Color`、`Painter` 光栅化移出为 VectorAsset 或后端软件光栅）、`remote.rs`
  （`RemoteImageService`）；缩放/两代缓存/宽度 reset 归此（`md_base/cache.rs` 只剩胶水）。
- 公式/图表/图片导出给 `typeset` 的接口只返回核心数据（尺寸/基线/资产/状态），不回调 UI。

## 5. 迁移批次（Phase-18，行为不变；每批独立提交、先测试后切换）

### M0 基线、守卫与预留接口

- 固化当前行为：把 `preview/{math,mermaid,md_image}` 现有单测与读路径输出整理成可迁移的几何/解析基线
  （保留断言与样例源码；必要时加最小几何快照测试）；记录 200KB/1MB 基准与 `shot` 肉眼基线。
- 新结构守卫草稿（先 allow 过渡）：禁止逻辑 crate manifest/源码出现 `cpui`/`aimio-app`；目标禁用清单
  （app 不得新增 TeX/Mermaid/SVG/GIF/解码/远程缓存/脚注索引实现）；新增 `headless_pipeline` 测试骨架
  （mock TextEngine/RasterCodec/Localizer，先把现有核心管线跑通断言 Scene）。
- 文档/ADR-0019 定稿前置。

### M1 小项与调色板/布局/缓存收口

- `preview/footnote.rs` → `semantic::footnote`；app 改调公开入口（含 `translate_base`）。
- `body_width`/`reading_geometry` → `render::reading`；`aimio-config` 提供 `BodyWidth → ColumnWidth`。
- `document_theme`/`diagram_theme` 删复制字段：改读核心 `DocumentColors`/`SyntaxColors`/`DiagramColors`，
  仅在边界用 `to_cpui(scene::Color)`；确保亮/暗色值逐项等价测试。
- `normalize_newlines` 去重；`gallery/data.rs::effective_sort` 规则移 `aimio-gallery::sort`；
  `translate_base::parse_row` 改走后端公开组合入口；`md_base/cache.rs` 的缓存策略/远端需求汇总迁入
  `media`/`typeset` 核心，app 仅保留 `LayoutCache` 转发与端口实现。
- 验收：既有测试全绿；无用户可见差异（shot/几何断言不回归）。

### M2 公式与 Mermaid 引擎迁入 `media::{math,diagram}`

- 搬 `preview/math`：`tex/`、`layout/`、`paint` 拆分——解析/布局/缓存入核心（`cpui::Rect`→`scene::Rect`、
  `cpui::Color`→`scene::Color`、`FontSystem`→`TextEngine`）；`paint.rs` 删除（改输出 `VectorAsset`）；
  app 仅补 `CpuiPaint` 的 `VectorAsset` 通用绘制（复用 `VectorOp`/`TextOp` 映射）。
- 搬 `preview/mermaid` 同理：解析/布局/缓存入核心，`paint.rs` 删除；`md_base/adapters.rs` 删除
  math/mermaid 端口实现与 `Host` 的相机；`typeset` 改调核心 `media`；`MediaProvider` 收窄。
- 更新 `typeset::{blocks,layout,source_box,math_inline_source,types}` 与 `scene` 使用类型化资产；读路径
  （阅读/编辑/译文/缩略图）逐条回归。
- 验收：公式/Mermaid 相关单元与 Harness 全绿；几何/布局结果与迁移前等价（既有断言 + 新增
  `VectorAsset` 几何断言）；`shot` 目测无差异。

### M3 图片/远程/媒体缓存迁入 `media::image`

- 搬 `md_image`：`decode`/`gif`/`svg`/`remote`/`ImageContent` → 核心自有 `RasterImage`/`ImageContent`；
  定义 `RasterCodec`（app 用 cpui PNG/JPEG/WebP 解码实现）；`LoadImage` 路径解析/缓存/缩放/两代缓存
  世代策略移核心；SVG 的 cpui `Painter` 光栅化改后端几何→`VectorAsset`（或暂用后端 RGBA 光栅，
  确保外观等价）；`RemoteImageService` 状态机入核心。
- `md_base/adapters.rs` 收窄为 `CpuiText`、`CpuiPaint`、`CpuiCodec`、`Strings`；`remote_wanted` 派生归
  核心；app 远程图片线程池只消费 `pending()` / 回填 `complete()`；`md_base/cache.rs` 尽量薄。
- 验收：图片/GIF/SVG/远程/data URL 行为与缓存测试全绿（含内存预算/多 inflight/失败去重/Harness 回归）；
  代码搜索 app 不再有图片解码编排或 SVG/GIF 解析。

### M4 清理、守卫固化与可移植性证明

- 删除 `aimio-app/src/preview/{math,mermaid,md_image,footnote}.rs` 与相关 `md_base` 引擎适配代码；把必要
  cpui 适配集中到 `md_base/{adapters,paint}.rs` 与 `preview/{fonts,typography,document_theme,diagram_theme,lightbox}`。
- 结构守卫固化：`aimio-app/tests/structure_guard.rs` 新增"引擎模块不得回潮"；`aimio-markdown` dependency
  guard 扩到全部逻辑 crate（静态 manifest 扫描零 cpui/aimio-app）；app 禁 import 后端非公开模块。
- `headless_pipeline.rs` 覆盖：Markdown→RichDoc→LaidDoc→Scene 含公式、Mermaid 各图、本地图/SVG/GIF、
  data URL、远程桩、脚注、表格、编辑态源块与 `query` 光标/选区；全程零 cpui/aimio-app 依赖。
  可选 `cargo xtask headless` 输出布局摘要（只依赖逻辑 crate）作快速自检。
- **核心 CLI 化（设计 02）**：新增无 UI 的 `crates/aimio-cli`（bin `aimio-core`，只依赖后端 crate、
  零 `cpui`/`aimio-app`），提供 `capabilities`/`schema`/`parse`/`document`/`outline`/`links`/`footnotes`/
  `layout`/`scene`/`validate`/`version`/`help` 命令；JSON/JSONL envelope、版本化 schema、结构化错误
  与退出码、stdin/stdout、默认只读无网络；CLI 自身只做参数/端口注入/序列化，不承载业务逻辑。
- 文档同步：架构图/仓库地图/各 crate README/standards/02 附录 A（依赖保持现状，无需删条目）/
  CLI 契约与 Agent 接入口径（设计 02 落地时按 `docs/AGENTS.md` 渐进建对外文档）/ CONTEXT/CHANGELOG；
  跑全门禁与安装版重建（行为无变化也重建）。

## 6. 可移植性验收口径

1. **依赖**：`cargo tree -p aimio-markdown` 及全部逻辑 crate 无 `cpui`/`cpui-*`/`aimio-app`；逻辑 crate
   源码无 `cpui::`/`aimio_app` 引用（测试守卫）。
2. **API 自持**：后端公开 API/场景/资产/错误类型不出现任何 cpui/UI 类型；`MediaHandle`/`Any` 下转清零。
3. **无 UI 运行**：`cargo test -p aimio-markdown`（及 headless 集成测试）在不构建 `aimio-app` 时全绿，
   覆盖上述管线；headless 只实现 `TextEngine`/`RasterCodec` 桩和 `Localizer` 桩。
4. **换栈清单**：新 UI 栈只需实现 `TextEngine`（字体/度量）、`RasterCodec`（位图解码）、`Localizer`、
   `PaintBackend`（场景图元绘制）与平台交互/文件对话框/waker（交互层）；不存在数学/Mermaid/SVG/GIF/
   高亮/Markdown 语法知识。
5. **行为不变**：Phase-18 首版所有 Harness/几何/解析/性能门禁与迁移前一致；`shot` 与所有者走查无可见差异。
6. **核心 CLI 可操作**：`aimio-core` 不依赖 `cpui`/窗口即可运行全部 v1 命令；输出合法 JSON envelope、
   错误码/退出码符合设计 02 契约；`capabilities`/`schema` 可机器发现；同输入确定性输出。

## 7. 风险与缓解

- **跨层类型迁移面大**（`typeset`/`scene`/`adapters` 全链路）：按引擎分批迁移、每批保持可编译可测；
  先用转换适配层再删旧枚举，禁止同时改算法与归属。
- **字体度量差异**：核心布局只经 `TextEngine`，迁移前后用同一 cpui 适配跑等价断言；新 UI 栈字体
  度量不同允许像素差，但几何算法/回归用例以固定度量桩锁定。
- **SVG 光栅化方式变化可能影响外观**：Phase-18 强制外观等价（优先保留原光栅算法到后端软件位图），
  视觉改进留后续引擎完善。
- **性能回归**：`VectorAsset` 缓存按源码/主题/宽度/缩放键复用，与现有 `MathCache`/`MermaidCache` 同口径；
  跑 200KB/1MB 基准与编辑页热路径。
- **未审例外**：本阶段完成后 `standards/11 §3` 禁止项从 app 清零；若仍有必须留 app 的平台适配，逐项
  按 §1.4 登记（理由/期限/移除条件）并经所有者确认。
