# ADR-0019：纯后端内核全量下沉与 UI 可替换契约

- 状态：生效（2026-12-23 所有者定稿，Phase-18 开工）
- 日期：2026-12-23
- 关联：[ADR-0015](ADR-0015-independent-markdown-core.md) · [ADR-0016](ADR-0016-ui-only-app-backend-core.md) ·
  [ADR-0004](ADR-0004-self-built-markdown-upgrade.md) · [调研 29](../research/29-core-boundary-dependency-audit.md) ·
  [设计 00](../specs/phase-18/00-core-extraction-and-portability.md) ·
  [设计 02 核心 CLI 与 Agent 铺垫](../specs/phase-18/02-core-cli-and-agent-groundwork.md) ·
  [ADR-0020](ADR-0020-self-built-first-minimal-deps.md) · [Phase-18 合同](../plans/phase-18-backend-core-portability.md) ·
  [standards/11](../standards/11-backend-first.md)

## 背景

ADR-0015/0016 要求纯逻辑归后端，但 Phase-12 以"端口适配边界"把公式、Mermaid、图片解码/SVG/GIF/远程会话
（`preview/{math,mermaid,md_image}` 约 14.4k 行）与脚注索引留在 `aimio-app`，并经
`MediaProvider::{layout_math,layout_mermaid}` 与不透明 `MediaHandle(Any)` 由 app 解释；核心还复制了 app 侧
调色板、缓存策略与阅读几何（[调研 29](../research/29-core-boundary-dependency-audit.md)）。这既违反
`standards/11 §3`，也让内核离开 cpui/app 就跑不通，换 UI 技术栈必须重写这些引擎。

## 决策

1. **全量下沉**：`aimio-markdown` 新增 `media` 域（`math`/`diagram`/`image`，含 GIF/SVG/解码编排/缓存/
   `RemoteImageService` 状态机），并吸收 `semantic::footnote`、`render::reading` 与缓存策略；app 中的
   `preview/{math,mermaid,md_image,footnote}` 与 `md_base` 引擎适配在 Phase-18 清零；其它域零散纯逻辑
   （`normalize_newlines` 重复、`parse_row` 装配、目录覆盖排序）一并归后端。
2. **核心持有全部语义类型**：去掉 `MediaHandle(Rc<dyn Any>)` 与 `Any::downcast`；`scene` 拥有
   `Color`/`Rect`/`FontSpec`/`FontMetrics`/`VectorAsset` 与类型化 `SceneAsset`；公式/Mermaid 产出
   `VectorAsset`，`DrawOp` 以通用矢量资产绘制；公开 API/错误/场景不出现任何 cpui/UI 类型。
3. **端口只留平台不可自研能力**：`TextEngine`（字体度量/解析由适配器负责，含 KaTeX 字体角色映射）、
   `RasterCodec`（PNG/JPEG/WebP 字节→`RasterImage`）、`Localizer`、`PaintBackend`；本地文件读取/data URL
   归核心，远程图请求由核心状态机出队、app 线程池 + `ui.waker()` 驱动 `aimio-update` 下载后回填。
   app 只保留 cpui 映射、交互覆盖层、页面装配与平台界面适配。
4. **可替换性作为门禁**：新增 `headless_pipeline` 集成测试（mock `TextEngine`/`RasterCodec`/`Localizer`，
   不构建 cpui/app）跑通 parse→document→semantic→render→typeset→scene/query（含公式、Mermaid、图片/
   SVG/GIF、远程桩、脚注、表格、编辑态）；全部逻辑 crate 依赖/源码守卫禁 `cpui`/`aimio-app`/UI 类型；
   app 引擎模块禁止回潮。本阶段**不改用户可见行为**。
5. **核心 CLI 化与 Agent 铺垫**：下沉后的 MD 后端核心提供无 UI 可运行的 CLI（`aimio-core`，设计 02）：
   命令覆盖解析/文档/查询/排版/场景/校验，JSON/JSONL + 版本化 schema + 结构化错误/退出码 +
   `capabilities`/`schema` 自描述；CLI 只依赖后端 crate，零 `cpui`/`aimio-app`。为后续 Agent 接入沉淀
   命令契约、安全边界（默认只读、无网络、显式写盘、原子写）与测试护栏，本轮不实现 Agent 本身。

## 否决的备选

- **继续把引擎留在 app 仅靠 `MediaProvider` 端口**：核心数据所有者不完整、换 UI 要重写引擎，且已是
  现行违反项；否决。
- **整目录原样搬成独立 crate**：保留 cpui 类型与 app 假设仍不可移植；改为迁入 `aimio-markdown::media`
  自有类型；否决。
- **一步同时重写算法与迁移归属**：回归面不可控；依赖与旧快照适配代码按 ADR-0020 保留，后续完善在现有
  代码上进行；否决。

## 后果

- 正：`aimio-markdown` 成为真正可脱离 UI 的 Markdown 总后端；换 UI 栈只需实现 4 个端口与交互层；
  满足 `standards/11` 并消除已知例外；后续引擎完善（现有 Apache-2.0 适配代码上改进）与 CLI/Agent 扩展
  有清晰落点。
- 负：跨层类型迁移面大、`VectorAsset` 需缓存与性能验证；SVG 光栅化需保证外观等价；CLI 契约须版本化
  维护；需同步文档/守卫。
- 被取代关系：细化 ADR-0015/0016 的实现边界（不再允许 math/mermaid/图片引擎留 app 作为端口适配）；
  未推翻其分层/单一基座/唯一公开入口原则。
