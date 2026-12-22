# 调研 29：后端边界与依赖来源审计（纯逻辑残留、第三方来源与自研可行性事实）

- 状态：定稿（调研账本，事实冻结；2026-12-23）
- 日期：2026-12-23
- 关联：[ADR-0015](../adr/ADR-0015-independent-markdown-core.md) ·
  [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11](../standards/11-backend-first.md) ·
  [Phase-18 设计 00](../specs/phase-18/00-core-extraction-and-portability.md) ·
  [Phase-18 设计 01](../specs/phase-18/01-self-built-engines-and-deps.md) ·
  [Phase-12 03 清单](../specs/phase-12/03-app-backend-extraction-inventory.md)
- 何时读：规划/实施纯后端内核下沉、自研替换第三方适配代码或删除依赖前；核对"哪些代码非自研"时。

> 口径：2026-12-23 静态扫描 `crates/`、`aimio-md/`、`Cargo.toml`/`Cargo.lock`、`THIRD-PARTY-NOTICES.md` 与
> 源文件头声明；未运行构建/测试。行数为 `Get-Content` 行数（含测试、空行），用于量级判断。

## 1. 后端现状（已干净的部分）

- 逻辑 crate 均不依赖 `cpui`/`aimio-app`（`Cargo.toml` 事实）：`aimio-markdown`（119 文件 / 32,534 行）、
  `aimio-workspace`（15/3,179）、`aimio-editor`（10/1,877）、`aimio-gallery`（7/901）、
  `aimio-platform`（2/420）、`aimio-translate`（25/4,678）、`aimio-config`（16/3,028）、
  `aimio-i18n`（5/415）、`aimio-update`（8/2,156）与迁移门面 `aimio-md`（2/375）、`aimio-richtext`（11/5,385）。
- `aimio-markdown` 有 `tests/dependency_guard.rs` 6 条（manifest 无 cpui/app；源码无 UI 引用；
  `semantic`/`render`/`typeset`/`scene`/`query` 不读 `parse` AST；层级单向）。
- `aimio-app`（253 文件 / 62,590 行）有 `tests/structure_guard.rs` 5 条，固化旧预览、第二套排版、
  `richtext` 自造排版与 `workspace` 域逻辑不得回潮。
- `aimio-app` 子目录行数：`preview` 15,393、`richtext` 7,694、`gallery` 6,974、`workspace` 5,199、
  `settings` 3,657、`ui` 3,203、`shell` 2,723、`editor` 1,744、`translate` 1,593、`md_base` 1,573、
  `files` 741、根入口 1,495。

## 2. 未下沉的纯逻辑（Markdown 相关为主；含 2026-12-23 复核）

| 位置 | 行数 | 性质 | 平台类型引用 | 事实判断 |
|---|---|---|---|---|
| `aimio-app/src/preview/math/tex/**` | 1,755（含 tests 217） | TeX 子集解析器（`parser.rs`/`parser/command.rs`/`table.rs`） | `mod.rs` 引 `cpui::Color`/`FontSystem` 仅做包装 | 纯解析逻辑；文件头声明 `Adapted from plinth-markdown` |
| `preview/math/layout/**` | 1,627（含 tests 234） | 公式盒布局（accent/scripts/support） | `cpui::Rect`/`Color`/`FontSystem::metrics/measure` | 布局算法纯逻辑，借用了 cpui 几何与度量；文件头 `Adapted from plinth-typeset` |
| `preview/math/paint.rs`、`mod.rs` + 缓存 | 141 | cpui 绘制 + `MathCache` | `cpui::Painter` | 绘制适配合理；缓存键/淘汰属领域策略 |
| `preview/mermaid/parse/**` | 1,542 | 6 类图解析器（flow/sequence/mod 声明 adapted；class/state/er 无 adapted 头） | 个别文件借 `cpui::Color`（style 场景） | 解析纯逻辑；flow/sequence 解析来自 plinth |
| `preview/mermaid/{flow/{graph_algo,graph,route},layout,graph,sequence*,class,er,state,pie}` | ~5.4k | 图算法/路由/布局 | `cpui::{Color,Rect,FontSystem}` | 布局逻辑；布局思路参考 plinth/ArcMD，实现自研 |
| `preview/mermaid/paint.rs`、`mod.rs` + 缓存 | ~279 | cpui 绘制 + `MermaidCache` | `cpui::Painter` | 绘制适配合理；缓存属领域策略 |
| `preview/md_image/decode.rs`、`gif.rs` | 715 | base64/data URL、位图解码编排/缩放、GIF 帧 | `cpui::Bitmap`（PNG/JPEG/WebP 解码来自 cpui；GIF 用 `gif` crate） | 解码编排/缩放/GIF 逻辑；仅位图容器是 cpui 类型 |
| `preview/md_image/svg/**` | 2,606（含 tests 397） | SVG 子集 XML 解析（`roxmltree`）、CSS/几何/变换/渐变/绘制 | `cpui::Color`/`Painter`（`mod.rs` 光栅化用 Painter） | 解析/几何/样式纯逻辑；只有 paint 是适配 |
| `preview/md_image/remote.rs` | 294（另 tests 249） | 远程图片会话：线程/`mpsc`/waker、LRU 字节预算、预取/失败缓存 | `cpui::Ui` 仅用于 waker | 状态机/缓存策略是领域逻辑；线程+waker 是适配 |
| `preview/footnote.rs` | 157 | 脚注编号索引 | 无 | 纯语义逻辑，且直读 `aimio_md::Document` AST |
| `md_base/{cache,adapters}.rs` | 613 | 缓存世代/重置/远端需求汇总 + 端口适配 | 大量 cpui | 端口适配主体合理；缓存策略/需求汇总可下沉 |
| `preview/{document_theme,diagram_theme}.rs` | 320 | 核心调色板 → cpui 色值适配副本（如 `SyntaxColors` 重复字段） | `cpui::Color` | 过渡副本，存在与核心漂移风险 |
| `workspace/reading_geometry.rs`、`preview/body_width.rs` | 110 | 阅读列宽/页边距纯几何 + 列宽常量 | 无 | 零 cpui 纯几何；`BodyWidth` 枚举在 `aimio-config` |
| `editor/view/input.rs::normalize_newlines` | ~8 | CRLF/CR 归一 | 无 | 与 `aimio_editor::normalize_newlines` 重复实现 |
| `translate/translate_base.rs::parse_row` | ~10 | 解析 + 导入 `RichDoc` + 构脚注索引 | 无（经 `RichDoc`/`ViewState`） | 文档解析装配留在 app |
| `gallery/data.rs` | 259 | 排序映射/当前目录有效排序（部分薄转发） | 无 | app 侧保留少量排序上下文规则 |

- 其余 `aimio-app` 零 `cpui` 文件为薄门面/重导出（如 `workspace/filter.rs` 60 行同步调用
  `aimio_workspace::WorkspaceFilter`、`richtext/bridge.rs`/`command.rs`、`settings/config_store.rs`）或
  UI 自身动效（`ui/motion/*`、`workspace/scroll_motion.rs`、`gallery/layout.rs`），不属于应下沉的领域逻辑。
- `aimio-app` 中未发现实质性的写盘/扫描/网络实现（既有文件命中均为 `#[cfg(test)]` 或薄封装的参数转发）。
- 迁移门面仍在被引用：`aimio-app`（`md_base/cache.rs`、`richtext/*`、`translate/*`、`shell/shortcuts.rs` 等）
  与 `aimio-translate` 仍调用 `aimio_md::`/`aimio_richtext::`；门面本身是重导出，无实现。

## 3. 第三方来源盘点（哪些不是本仓自研）

### 3.1 复制/适配第三方实现代码

- **plinth（现行版权：2026-12-23 复核上游已改 GPL-3.0-or-later，只学思路禁止复制，见[调研 30](30-plinth-markdown-research.md)；本仓适配代码来自 2026-12-15 的 Apache-2.0 旧快照，`licenses/plinth/` 保留 LICENSE/NOTICE）**：
  - 词法高亮：`aimio-markdown/src/render/highlight/**` 14 文件 / 3,987 行，文件头
    `Adapted from plinth-syntax`（含 `lang/*`、`lexer/*`）。
  - 公式：`preview/math/{tex,layout}/**` 8 文件 / 2,931 行，声明改编自 `plinth-markdown/src/math.rs`、
    `plinth-typeset/src/math*.rs`（`paint.rs`/`mod.rs`/测试为自研适配）。
  - Mermaid 解析：`preview/mermaid/{parse/flow.rs,parse/mod.rs,parse/sequence.rs,mod.rs,layout.rs,sequence.rs}`
    共 6 文件 / 1,862 行声明 adapted/参考 plinth；`class`/`state`/`er` 解析与 `flow/{graph_algo,graph,route}`
    等为 Phase-6 自研（无 adapted 头）。
  - 未复制代码：`gallery`/`ui` 动效与布局参数参考 plinth 实测口径（注释声明）。
- **cpui 快照（Apache-2.0，上游 0.4.3，0 本地源码补丁）**：`third_party/cpui/` 的
  `cpui`/`cpui-icons`/`cpui-render`/`cpui-test`。
- **随包资源**：KaTeX 字体 22 TTF（SIL OFL 1.1，`assets/fonts/katex/`）；Provider logos（Simple Icons，
  CC0 1.0，`assets/provider-logos/`）；品牌图标 `assets/brand/*` 未见第三方来源声明。
- **原 Aimio v0.1.4 迁入**（ADR-0001）：`aimio-md`、`aimio-richtext`、`aimio-translate`、`aimio-config`、
  `aimio-i18n`、`aimio-update` 及其测试原样/重组迁入；`aimio-markdown` 的 `parse`/`document` 底座由此而来
  （`aimio-md`→`parse`，`aimio-richtext`→`document`）。`aimio-app` 的 provider logo 匹配表注释为逐条移植
  原项目 `provider_logo.rs`。
- **仅参考未复制**：Winc（GPL-3.0，只读思路禁止复制）；ArcMD（MIT，阅读排版规格与流程图布局思路）；
  Quiet.md（MIT，风格）；Nucleo 图标禁提取。

### 3.2 crates.io 依赖（`Cargo.lock` 共 417 包；工作区显式直接依赖）

| 依赖 | 用途（代码事实） | 自研替代可行性 |
|---|---|---|
| `markdown` 1.0（markdown-rs） | 仅 `aimio-markdown/src/parse/{mod.rs,node.rs}` 引用（`to_mdast`+mdast 转自有节点，含 `catch_unwind` 兜底 #275） | 可自研，范围/成本最大（见设计 01） |
| `gif` 0.14 | `preview/md_image/decode.rs` GIF 帧解码（目标逻辑将迁核心） | 可自研（GIF87a/89a+LZW+frame） |
| `roxmltree` 0.20 | `preview/md_image/svg/parse.rs` SVG XML 解析 | 可自研（SVG 子集所需 XML 子集） |
| `fluent-bundle`/`unic-langid`/`sys-locale`（dev `fluent-syntax`） | `aimio-i18n` 装载/格式化 `.ftl`（16 文件 / 1,083 行）；文案实际用变量 `{ $x }`、`select` 复数（如 `{ $count -> [one]…[other]…}`）、`$platform` 变量与注释 | 可自研轻量 FTL 子集解析器 + locale 标签匹配 + 平台系统语言 |
| `sha2` 0.10 | 仅 `Sha256`（translate 缓存键、update 下载/远端图缓存键） | 可自研（约百行 + FIPS 向量测试） |
| `trash` 5 | `aimio-workspace` 删除到回收站 | 可自研（Win32 Shell COM/FFI，需小 ADR/平台测试） |
| `unicode-segmentation` 1 | `typeset/wrap.rs` 字素切分（`icu_segmenter` 同行使用） | 可移除（改用已依赖的 `icu_segmenter` 字素 API 或自研简化 UAX#29） |
| `icu_segmenter` 2 | `typeset/wrap.rs` UAX#14 行断点；与 cpui 传递依赖同版本 | 保留（完整 Unicode 规则；已在闭包内） |
| `serde`/`serde_json` | 配置/缓存/目录/更新 JSON 与 derive | 保留（跨结构 schema 兼容风险高） |
| `ureq` 3.5 | translate/update HTTP/SSE/代理；全仓唯一 HTTP | 保留（TLS/SSE/代理不可合理自研） |
| `rfd` 0.15.4 | app Windows 系统文件对话框（ADR-0012） | 保留（COM 系统对话框；平台 UI 适配） |
| `cpui`/`cpui-icons`/`cpui-render`/`cpui-test` | UI 框架/图标/离屏渲染/测试（`cpui-render`/`cpui-test` 仅 dev） | 保留（项目技术栈，ADR-0001/0007） |
| `winresource` 0.1 | `aimio-md` 构建期嵌 ico/版本资源（build-dependency） | 保留（构建工具） |

- 依赖耦合事实：`aimio-markdown/src/document/*` 只经 `crate::parse` 的自有 `Document`/`Node`/`NodeKind`
  类型消费解析结果，不直接依赖 mdast；解析库替换面限定在 `parse/{mod,node}.rs`。
- 图片事实：`decode.rs` 只用 `cpui::Bitmap::{from_png,from_jpeg,from_webp,from_rgba}` 做位图解码/容器；
  GIF 用 `gif`；SVG 用 `roxmltree` + 自研解析/几何/样式，最后经 `cpui::Painter` 光栅化/绘制。
- 远程图片事实：`remote.rs` 已在用 `aimio-update` 下载与磁盘缓存，线程/mpsc/waker 在 app；缓存策略常量
  （16/64 MiB、4 inflight、LRU、oversized、失败去重）在 `remote.rs` 顶部。
- 字体事实：公式排版依赖随包 KaTeX 字体的精确字形度量（`preview/fonts.rs` 在 app 注册）；核心已有
  `ports::TextEngine::measure/metrics` 与 `scene::FontSpec`/`FontMetrics`。

## 4. 关键事实结论（供设计与决策引用）

1. 主链路（`parse`/`document`/`semantic`/`render`/`typeset`/`scene`/`query`）已零 UI，但
   `preview/math`、`preview/mermaid`、`preview/md_image`、`preview/footnote.rs` 合计约 14.5k 行
   Markdown 相关纯逻辑仍在 app，且被 `MediaProvider::{layout_math,layout_mermaid}` 与 `MediaHandle(Any)`
   以"端口适配"名义绕过 `standards/11 §3`；未见按 `standards/11 §1.4` 的逐项例外登记。
2. 当前 Mermaid 与数学/高亮存在**复制/适配第三方实现**（plinth），且覆盖为裁剪子集、布局为简化自绘；
   自研重写需从公开规范/文档独立实现，不翻译/复制 plinth 源码。
3. 从原项目迁入的 Markdown 解析层对外接口很薄（自有 AST 类型 + 偏移），**可以自研替换解析内核**；
   最大风险在 CommonMark/GFM 边界与偏移/往返一致性，需规范样例集 + 差分基线 + 分阶段切换。
4. 可去掉的非必须依赖候选（按收益/风险）：`fluent-bundle`+`unic-langid`+`sys-locale`、`gif`、
   `roxmltree`、`sha2`、`trash`、`unicode-segmentation`、`markdown`；必须保留：`cpui*`、`ureq`、
   `serde`/`serde_json`、`icu_segmenter`、`rfd`、`winresource`。
   **2026-12-23 最终口径更新**：以上"可去掉"仅为可行性事实，**不是必做**；所有者确认**现状依赖
   全部保留**（继续 `markdown-rs`、不换 `pulldown-cmark`、不删 `gif`/`roxmltree`/Fluent/`sha2`/`trash`/
   `unicode-segmentation`），plinth 旧 Apache-2.0 快照适配代码保留并在其上完善（当前 GPL 上游只学思路）；
   重心转为**所有 UI 无关纯逻辑全量下沉 + 核心不挑 UI 栈 + 核心 CLI 化/Agent 铺垫**，见
   [调研 30 §9](30-plinth-markdown-research.md)、[ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md)、
   [设计 02](../specs/phase-18/02-core-cli-and-agent-groundwork.md)。
