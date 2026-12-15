# 12-ArcMD 排版参考与 cpui 渲染适配评估

- 状态:定稿
- 日期:2026-12-15
- 关联:[ADR-0003](../adr/ADR-0003-markdown-rendering-upgrade.md) · [Phase-3 合同](../plans/phase-3-markdown-upgrade.md) · [research/11](11-markdown-rendering-baseline.md)

## 背景与问题

所有者对 Phase-3「引入 tree-sitter / katex-rs / pele-rs / resvg / gif」提出三点质疑:
依赖体量对性能的影响、原版 GPUI 与本仓 cpui 的承担差异、依赖可自改程度;
并要求参考 ArcMD(路径见 `local/paths.md`)——其文档排版(字号/行距)是所有者最认可的基准。

## 方法与来源

- 只读核对原版 Aimio 与本仓 `Cargo.lock`、cpui 源码(字体/测量/画布/路径 API)、
  原版 math 与 mermaid 源码、ArcMD 源码与发布资产(Go 源码统计、`go.mod`/`go.sum`、
  `internal/editor/virtualize.go`、`internal/prefs/`、`README.md`/`docs/architecture.md`)。

## 事实与数据

### 原版依赖归因与体量

| 项 | 事实 |
|---|---|
| 包数 / 体积 | 原版 `Cargo.lock` 899 包,release exe 61.6MB;本仓当前 383 包 / 10.8MB;plinth 428 包(21 个自有 plinth-* crate) |
| 原版直接依赖 | app 直接: `katex-rs 0.3`、`quick-xml 0.37`、`pele-rs 0.6`(vendored,272 个 .rs / 约 99k 行)、`image 0.25`(png/jpeg/gif/webp)、`jpeg-encoder`;根 Cargo.toml 启用 tree-sitter 8 语言 feature |
| 由 GPUI 栈承担 | `tree-sitter*` 由 `gpui-component 0.13` 带入;`resvg/usvg 0.49` 由 `gpui-component`/`gpui-fast`/`gpui-pre` 带入(原版据此渲染 SVG 与 Mermaid);`harfrust/skrifa/fontdb` 在 lock 中有多版本(0.5.2/0.12、0.40/0.44、0.23/0.24) |
| 新增依赖粗估 | 按原版 lock 图对比本仓 lock:tree-sitter 家族闭包约 +21 包,katex-rs 约 +26 包(含 proc-macro/build),resvg 0.49 闭包 70 包(本仓缺约 28),gif +3 包;`quick-xml 0.41` 本仓已有可复用 |

### cpui 能力事实(可承接点与缺口)

- 文本:`Options::fonts(FontSet)` + `FontSpec::{Name, Path, Builtin}`(可加载随包字体)、
  `FontKind::{Ui, Mono, Math, Custom}`、`Ui::font_system()` 提供 `measure / measure_line /
  clusters / metrics(ascent, descent, x_height) / revision`;shaping 栈为 harfrust 0.16.2 +
  skrifa 0.50 + zeno(已在 Cargo.lock)。
- 绘制:`ui.canvas(...).paint(|p| ...)` 的 `Painter` 提供 `text / measure / rect / line / circle /
  fill_path / stroke_path / fill_gradient`;`Path` 支持 move/line/quad/cubic(Bézier)等;
  `Bitmap::from_rgba` 可接收自解码/自栅格化的位图;canvas 支持命令缓存与 `revision`。
- 缺口:cpui 没有 Markdown 渲染器、tree-sitter 集成、公式/图表引擎、SVG 光栅化;`harfrust/skrifa`
  版本与 resvg 0.49 所需(0.12/0.44)不同,引入 resvg 会把两套 shaping 字体栈都编译进产物。

### 原版 math / mermaid 的移植面

- 原版 `math/` 4 个文件 1332 行,59 处 GPUI 引用(`shape_line` / `paint_quad` / `paint_svg` /
  `text_system` / `ShadedLine`),绘制原语可在 cpui 找到对应;需适配层(文本测量与基线、SVG path
  解析、随包字体的 FontStack)。`mermaid.rs` 347 行 + vendored `pele-rs`。
- KaTeX 字体许可:ArcMD `third_party/katex/OFL.txt` 确认为 **SIL OFL 1.1**;原版仓内写 MIT 与上游不符。

### ArcMD 事实(Go 1.27 + MyGo v1.0.0-beta.9)

| 项 | 事实 |
|---|---|
| 技术栈 | Go + MyGo(GPU 绘制、immediate-mode);`CGO_ENABLED=0`;无 CSS/HTML/JS/WebView(仅 .html 阅读用 WebView) |
| 依赖 | `go.mod` 直接 7 项(`mygo`、`purego`、`wazero`、`go-text/typesetting` 间接、`x/image`/`x/net`/`x/sys`/`x/text`);`go list -m all` 含自身 28 个模块;发布安装包 21.1MB / portable 27.4MB |
| 自研规模 | 非测试 Go 约 272k 行(测试约 129k);Markdown 解析/渲染、文档模型、富文本编辑器、块级排版、代码高亮状态机(30+ 语言)、TeX 盒子布局(仅用 6 个 KaTeX TTF)、Mermaid 子集(约 7.9k 行,flowchart/sequenceDiagram)、PDF 均自写 |
| 文字整形 | 调用 MyGo → 系统原生后端(Windows DirectWrite / macOS CoreText / Linux Pango);bidi/分词用 `go-text/typesetting` |
| 排版规格 | 正文 16 / 行高 26(1.625)、块距 8、正文列宽 820 居中、页首留白 48;首个 H1 34/55.25,其余标题 26/22/20/18/16/16(行高≈1.4X 并设上下间距);表格 14/22、padX 14 / padY 7、最小行高 42;代码 14/22、卡片头 36、左缩进 48/右 18;引用左 14 + 2px 竖线;列表缩进 24 递进;行内码 0.875em;可调正文字号 12–28、行高 1.2–2.2 |
| 性能策略 | 块级 shape 缓存 + 高度提示 + lazy-Y 虚拟滚动 + Fenwick 树索引 + 局部重排平移 + 空间裁剪;100 万字符文档 CPU 构建/输入/滚动 P50 约 0.1/0.1/0.34ms(不含光栅化) |

### Winc 与 plinth 的技术栈事实(2026-12-15 补充核对)

| 项 | 事实 |
|---|---|
| Winc | **GPL-3.0-or-later,只读禁止复制代码**;`Cargo.lock` 421 包,17 个 `winc-*` crate;依赖 `cpui-render 0.3.0` + `cpui-icons 0.3.0`(crates.io,即 cpui 底层渲染层),与 cpui 同版本的 `harfrust 0.16.2 / skrifa 0.50 / zeno 0.3.3`;**没有** tree-sitter / katex-rs / pele-rs / resvg / usvg / syntect;有 `pulldown-cmark 0.13.5`、`image 0.25`(png/jpeg/gif/webp)、`roxmltree 0.20`、`ropey` |
| Winc 自研体量 | `winc-syntax` 27 文件 9,119 行;`winc-typeset` 20 文件 9,203 行;`winc-preview` 101 文件 29,032 行;`winc-editor` 192 文件 59,167 行 |
| plinth-cpui | 是 plinth **自建的 CPU immediate-mode UI 层**(taffy 布局 + `plinth-render`,依赖 `harfrust 0.16.2 / skrifa 0.50 / zeno 0.3.3`),**不是** cpui crate 的依赖;plinth 锁文件未见 `cpui` 包 |
| plinth 可参考代码(Apache-2.0) | `plinth-syntax` 17 文件 8,120 行;`plinth-markdown` 71 文件 26,788 行(含 `math.rs` 约 1,100 行 + `math/table.rs` 约 245 行);`plinth-typeset` 41 文件 19,035 行(`math.rs` 1,000 + `math/support.rs` 204;`diagram.rs` 1,259 + 子模块 `rank.rs` 917、`sequence.rs` 475 等);`plinth-preview` 57 文件 19,935 行(自写 SVG 解析);全部耦 plinth 自己的 `Item/Frame` 渲染模型,复制需适配到 cpui |

### 本仓排版现状对照

`preview/document_theme.rs` 当前:正文 16/行高 26、标题 26/22/20/18/16(字重 500)、代码/表格 14、
块距 8——基础字号已与 ArcMD/Quiet.md 同源;差距在标题行高与上下间距、首个 H1、表格 padding
与最小行高、代码卡片头与缩进、引用/列表细节、默认列宽与页边距、行内码比例等。

## 结论

1. 新增依赖都是**计算库**,产物(span/布局项/位图)交给 cpui 绘制,与 immediate-mode 无架构冲突;
   真正的 cpui 特有问题有二:resvg 与 cpui 的 shaping 字体栈版本重叠(重复编译与体积),以及
   高亮/富文本使每帧 `rich_text` runs 增多(需基准守卫)。
2. 依赖可自改性分层:块级渲染与主题全是自有代码;`katex-rs`、`tree-sitter`、`gif` 可 vendor/patch
   (MIT);`pele-rs` 已在仓可改但近 10 万行维护重;`resvg` 是最黑盒的一项(70 包、内部字体/栅格化
   细节不宜大改,只适合做「SVG→位图」转换器,样式应在 SVG/主题层后处理)。
3. ArcMD 证明「排版好」不等于依赖多,而来自视觉 token 规格 + 自研块级排版/缓存/虚拟化 +
   成熟文字整形后端;它把成本换成了约 27 万行自有代码和 Go 生态原生绑定。本仓可搬其规格与
   布局组织方式,不可搬 Go 代码与系统整形调用(cpui 已有 harfrust/skrifa 整形栈)。
4. KaTeX 字体应为 SIL OFL 1.1(需随资产保留 OFL 文本并按 OFL 分发)。

## 对本项目的影响

- Phase-3 待确认调整:① 是否把 document_theme 按 ArcMD/Quiet.md 排版规格统一(含单一
  `blockMetrics` 风格规格表);② 高亮是否改用可复制的 `plinth-syntax` 静态规则以省 tree-sitter
  家族/避免 C 编译、换取可自改性;③ Mermaid/SVG 是否避开 resvg(用 cpui canvas 渲染 pele-rs
  输出的受限 SVG 子集,或自写子集图表),或保留 resvg 并接受其字体栈重复与体积。
- 无论选哪条,先设 W0 依赖 spike 门:实测 lock 包数、exe 增量、10 万字样本帧耗、首次高亮/公式/
  图表栅格化耗时,以数据定稿。

## 更新记录

- 2026-12-15:初稿(依赖归因、cpui API 核对、ArcMD 调研与排版规格对照)
- 2026-12-15:补充 Winc(Same shaping stack + cpui-render,自研语法/排版/预览,GPL 只读)与 plinth-cpui(cpui 之外的自建 CPU UI 层,Apache-2.0 可参考/复制但需适配)事实
- 2026-12-15:所有者确认走自研/适配路线:仅保留 gif/roxmltree 两项小依赖 + KaTeX OFL 字体,不引 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/image;落 [ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md) 与修订版 Phase-3 合同
