# Phase-3 W2 设计稿：自研 TeX 子集公式 + KaTeX 字体

- 状态：W2 实现完成（2026-12-15 所有者实机目测验收通过）
- 日期：2026-12-15
- 关联：[Phase-3 合同](../../plans/phase-3-markdown-upgrade.md) · [W0 设计稿](00-w0-foundation.md) · [W1 设计稿](01-w1-code-block.md) · [ADR-0004](../../adr/ADR-0004-self-built-markdown-upgrade.md) · [02-app-modules](../../../architecture/02-app-modules.md) · [standards/03](../../standards/03-security.md) · [standards/10](../../standards/10-ui-delivery.md)
- 何时读：维护公式渲染 / TeX 子集 / 公式字体，或调整公式块样式前

## 1. 范围与不变式

合同 W2：① 自研 TeX 子集解析 + 盒子布局（参考/适配 plinth 的 math 解析与排版思路，Apache-2.0 可复制适配），直接输出绘制指令到 cpui `canvas`；② 随包 KaTeX 字体（SIL OFL 1.1）经 cpui `FontSpec::Bytes` 加载；③ 块级（居中）与行内（不撑行高）；④ 失败回退：块级显示源码、行内回退原文；⑤ 公式布局结果缓存（源码 + 样式）；⑥ 不引 katex-rs / quick-xml。

- 不新增 crate，不改配置 schema；`gif`/`roxmltree` 仍在 app `[dev-dependencies]`（W3 实装再移）。
- `aimio-md` 不改：`NodeKind::Math { value }` / `InlineMath { value }` 沿用 W0。
- 来源纪律：
  - TeX 解析器适配自 plinth `plinth-markdown/src/math.rs` + `math/table.rs`（Apache-2.0，路径见 `local/paths.md`）；
  - 盒子布局适配自 plinth `plinth-typeset/src/math.rs` + `math/support.rs`（Apache-2.0）；
  - 每个适配文件头保留 `Adapted from plinth-markdown / plinth-typeset (Apache-2.0, see licenses/plinth/)` 声明；已剥离 plinth 的宏表/编辑器实时预览与 plinth-render 的 Frame/Item 模型，改为 cpui 度量 + 自绘指令。
  - KaTeX 字体 20 个 ttf 沿用 W0 已落位的 `crates/aimio-app/assets/fonts/katex/`（SIL OFL 1.1，`OFL.txt` 随目录；W0 笔误修正已在根 `THIRD-PARTY-NOTICES.md` 登记）。
- 排版数值只进 `document_theme::TYPOGRAPHY`（W0 单一真源）；公式颜色取 `DocumentColors`（正文色 `text`；`\color` 命令例外）。

## 2. TeX 子集边界

解析器沿用 plinth 的词法/递归下降模型（含 `MAX_DEPTH = 100` 嵌套保护），但把 plinth 的「未知命令 = 红色 Error 节点」改为**整条公式失败**（`parse` 返回 `Result<Node, TexError>`，树中出现任一 `Node::Error` 即整体 Err）。

**支持（subset）**：

- 上下标 `^ _`、撇号 `'`（多个合并）；
- 分式 `\frac` / `\dfrac` / `\tfrac` / `\cfrac` / `\binom` / `\dbinom` / `\tbinom`；
- 根号 `\sqrt{…}` / `\sqrt[n]{…}`；
- 伸缩括号 `\left( … \right)`（含 `.` 空界、`\middle`）与 `\big`/`\Big`/`\bigg`/`\Bigg`（含 l/r/m 变体）；
- 大运算符与函数名：`\sum \prod \coprod \int \oint \lim \max \min \sin \cos \log \exp …`（命令表全量见 §3）；
- 希腊字母、常用运算符/关系符/箭头/杂项符号（命令表全量）；
- 重音与上下线：`\hat \widehat \check \tilde \widetilde \bar \overline \underline \vec \overrightarrow \overleftarrow \dot \ddot \overbrace \underbrace`；
- 字体：`\mathrm \mathit \mathbf \boldsymbol \mathtt \mathsf \mathbb \mathcal \mathscr \mathfrak \text \textrm \textbf \textit \emph \texttt \operatorname`（`\mathbb/\mathcal/\mathscr/\mathfrak` 不再转 Unicode 数学字母，改为字体变体直通 KaTeX 对应字体，见 §4）；
- 矩阵/多行/对齐环境：`matrix pmatrix bmatrix Bmatrix vmatrix Vmatrix cases dcases rcases array aligned align alignedat alignat split gather gathered equation multline eqnarray flalign subarray`（`\\` 行、`&` 列）；
- 叠放/箭头/修饰：`\overset \underset \stackrel`、`\xrightarrow` 等可扩展箭头、`\boxed \phantom \not \color \textcolor \displaystyle \textstyle`、`\limits/\nolimits`、间距 `\, \: \; \! \quad \qquad \enspace`、`\tag`、`\hspace`、`\cancel` 等（按解析器命令分支）。

**不支持 → 回退（不报错、不崩）**：

- 未知命令（如 `\foo`）、未配对 `\left/\right`、无法归类的语法、超深嵌套（>100 层）→ 整条公式失败；
- 自定义宏（`\newcommand` / 宏表展开）与编辑器实时预览辅助（`active_inline_math`）不在 W2 范围，已从适配代码剥离；
- 长度上限：源码 > 16 KB 直接视为失败回退（防病态输入耗时）；单条公式不占后台线程。
- 回退形态：**块级**用 `code::render_fallback` 等宽源码卡片（W0 现状）；**行内**用原文切片 `doc.slice(node)`（含 `$…$` 定界符）以所在段落正文样式显示。

## 3. 文件结构

`preview/math.rs` → `preview/math/` 目录（`mod.rs` 对外入口）：

| 文件 | 职责 |
|---|---|
| `preview/math/mod.rs` | 对外 API：`render_block`、`has_inline_math`、`layout_inline`、`MathCache`、块级居中 canvas 绘制与失败回退 |
| `preview/math/tex/mod.rs` | TeX AST：`Class` / `Font` / `Accent` / `Arrow` / `Grid` / `Node` / `TexError`；`parse(tex) -> Result<Node, TexError>`（树内 Error 扫描、16KB 上限） |
| `preview/math/tex/parser.rs` | 递归下降解析器（自 plinth `math.rs` 适配，裁剪宏表/Unicode 字母表/active_inline_math） |
| `preview/math/tex/table.rs` | 命令表（自 plinth `math/table.rs` 原样保留，Apache-2.0 声明） |
| `preview/math/layout/mod.rs` | 盒子布局入口：`MathBox { w, asc, desc, items }`、`MathItem`（Text/Rect/Strokes）、`Level`/`Env`/`Laid`、`MathMetrics`（封装 cpui `FontSystem`）、`layout(tex, display, size, color, metrics)`；`node`/`hlist`/`glyphs`/`op` |
| `preview/math/layout/scripts.rs` | 分式、根号、上下标、上下限、可扩展箭头（自 plinth `math.rs` 的 400~668 行） |
| `preview/math/layout/accent.rs` | 重音、括号（伸缩小 vs 画线）、矩阵网格、boxed（668~1035 行） |
| `preview/math/layout/support.rs` | 类别间距、高括号/根号几何、`\color` 颜色名、折线（自 plinth `math/support.rs` 适配） |
| `preview/math/paint.rs` | `MathBox` → cpui `Painter`：Text（`p.text`，`at=(x, baseline - metrics.ascent)`）、Rect（`p.rounded`）、Strokes（`cpui::Path` + `stroke_path`） |
| `preview/math/inline.rs` | 行内公式混排：含 `InlineMath` 的段落/标题自绘行内排版器（折行、基线对齐、链接命中、失败回退原文） |
| `preview/fonts.rs` | 20 个 KaTeX 字体 → 8 个 `FontKind` 字体栈（§4），`document_fonts() -> FontSet` 签名不变 |
| `preview/md_inline.rs` | 含公式段落委托 `math::inline`；不含公式段落仍走 `rich_text`（零回归） |
| `preview/md_view.rs` | `render_heading`/`render_runs_paragraph` 检测 `has_inline_math` 分流；块级 `math::render_block` 传入 `code` 通道 |
| `preview/document_theme.rs` | 新增 `MathSpec { display_size: 18, inline_size: 16, pad_y: 12 }` 进 `TYPOGRAPHY.math` |
| `preview/md_window.rs` | `NodeKind::Math` 估算改用 `TYPOGRAPHY.math`：`display_size * 1.6 + pad_y * 2`（块级公式高度与源码行数解耦，实际高度由实测回写） |

`CodeCtx` 增 `math: &'a mut MathCache` 字段（复用现有借用通道，避免每个函数加参数）；`App` 新增 `math_cache: preview::math::MathCache`，`panes.rs` / `translate_view.rs` 与 `code_session` 同样 take/restore。`MathCache` 也可由 `CodeCtx::new` 构造。

## 4. 字体（20 个 KaTeX ttf → 8 个自定义字体栈）

`cpui FontSet::MAX_STACKS = 8`，自定义字体种类按 `FontSet::add` 调用顺序固定为 `FontKind::Custom(0..=7)`。`document_fonts()` 仍然只返回 `FontSet`（调用方 `boot/shot/perf/tests` 签名不变），内部按固定顺序注册：

| kind | 名称 | 字体（按 fallback 顺序） | 用途 |
|---|---|---|---|
| `Custom(0)` | main | KaTeX_Main-Regular, KaTeX_AMS-Regular, KaTeX_Size1-Regular, Size2, Size3, Size4 | 正体/数字/运算符/符号（`∑ √` 缺字回退 Size 字体） |
| `Custom(1)` | italic | KaTeX_Math-Italic, KaTeX_Main-Italic, KaTeX_Main-Regular | 数学斜体变量（拉丁/希腊）、`\mathit`/`\textit` |
| `Custom(2)` | bold | KaTeX_Main-Bold | `\mathbf`、`\textbf` |
| `Custom(3)` | bold_italic | KaTeX_Main-BoldItalic, KaTeX_Math-BoldItalic, KaTeX_Main-Italic | `\boldsymbol` |
| `Custom(4)` | double_struck | KaTeX_AMS-Regular, KaTeX_Main-Regular | `\mathbb` |
| `Custom(5)` | script | KaTeX_Caligraphic-Regular, KaTeX_Caligraphic-Bold, KaTeX_Script-Regular | `\mathcal` / `\mathscr` |
| `Custom(6)` | fraktur | KaTeX_Fraktur-Regular, KaTeX_Fraktur-Bold | `\mathfrak` |
| `Custom(7)` | typewriter | KaTeX_Typewriter-Regular, KaTeX_SansSerif-Regular, KaTeX_SansSerif-Bold, KaTeX_SansSerif-Italic | `\mathtt`（Typewriter；SansSerif 为缺字回退） |

- 20 个 ttf 全部经 `FontSpec::Bytes(include_bytes!(…))` 注册进上述栈（Source Han 例外：`\text` 内中文走系统 UI fallback）；`\mathsf` 与 `\text` 一样使用系统 UI 字体（`FontKind::Ui`），避免与 Typewriter 共栈抢字形（KaTeX SansSerif 三款仍随栈加载作 Typewriter 缺字回退）。
- 解析器 `Font` 枚举（`Italic/Roman/Bold/BoldItalic/Mono/Text/DoubleStruck/Calligraphic/Fraktur/SansSerif`）与排版 `math_font(Font) -> FontKind` 映射：`Roman→MATH_MAIN`、`Italic→MATH_ITALIC`、`Bold→MATH_BOLD`、`BoldItalic→MATH_BOLD_ITALIC`、`DoubleStruck→MATH_DOUBLE_STRUCK`、`Calligraphic→MATH_SCRIPT`、`Fraktur→MATH_FRAKTUR`、`Mono→MATH_TYPEWRITER`、`Text/SansSerif→FontKind::Ui`。
- `\mathbb{R}` / `\mathcal{A}` / `\mathfrak{g}` / `\mathtt{x}` 保留原 ASCII 字母，由对应 KaTeX 字体出字形（KaTeX 各字体均按普通 ASCII 码位含字形，已由 ttf cmap 核实）；删除 plinth 的 Unicode 数学字母替换表。
- 字体加载顺序由 `fonts.rs` 常量保证；`FontKind::Custom(0..=7)` 常量集中在 `fonts.rs`（`pub(crate) const MATH_MAIN: FontKind = FontKind::Custom(0);`…），并有测试按 `document_fonts()` 加载后逐栈 `FontSystem::metrics/measure` 通过。
- 字体度量（`MathMetrics`）：`advance(font, c)` = `FontSystem::measure(Font, c)`；整串 `measure(font, text)` 一次测量；`ink(font, c) -> (top, bottom)` 由 cpui `Metrics { ascent, descent, cap_height, x_height }` 按字符类别估算（大写/数字→cap_height；小写→x_height；`gjpqy`/逗号/分号→descent；括号/运算符/大符号→ascent/descent），在验收阶段以截图目测校准。不再使用 plinth 的 `Faux` 合成粗斜体（KaTeX 字体已带真字形；中文等 fallback 走系统字体）。

## 5. 盒子布局与绘制

- 坐标：`MathBox` 以基线、左端为原点，`y` 向下；`w` 宽、`asc` 基线上方高、`desc` 基线下方深。
- `MathItem`：
  - `Text { x, baseline, text, font: FontKind, size, color }`；
  - `Fill { rect, color, radius }`（分数线、重音横线、点、boxed 边框用 `Fill` 四边或 `Strokes`）；
  - `Strokes { strokes: Vec<(f32,f32,f32,f32)>, width, color }`（根号、括号、箭头、boxed 框：线段集合，`support::polyline` 生成，绘制时用 `cpui::Path` 折线 + `Paint`）。
- 绘制（`paint.rs`）：对每个 `MathItem`：
  - Text：`let font = cpui::Font::new(kind, size); let m = font_system.metrics(font); p.text(font, (origin.x + x, origin.y + baseline - m.ascent), &text, color)`；
  - Fill：`p.rounded(Rect::new(...), radius, color)`；
  - Strokes：把连续线段用 `Path::new().move_to(...).line_to(...)` 连成折线，`p.stroke_path(&path, StrokeStyle::new(width), color)`（`LineCap::Round` 可选，按 plinth 口径）。
  注意：`Painter::text` 的 `at` 是文本**左上角**（不是基线），用 `metrics.ascent` 换算。
- 大运算符（`\sum`/`\int`）：保留 plinth `op()` 的放大系数（Display 积分 2.0 / 大符号 1.45，文本 1.2/1.05），字体用 main 栈（`∑` 回退到 Size 字体）；目测校准。

## 6. 块级 / 行内渲染

**块级**（`math::render_block(ui, value, colors, math)`）：

- 布局：`layout(value, display=true, TYPOGRAPHY.math.display_size, colors.text, …)`；失败（或超长）→ `code::render_fallback(ui, value, colors)`（W0 现状不变）。
- 居中：`ui.column().w_fill().items_center()` 包一个 `ui.canvas(width, height).aria_label(format!("formula: {value}"))`；`width = box.w.ceil()`，`height = box.asc + box.desc + pad_y * 2`；绘制原点是 `(0, pad_y + asc)`；高度取 `TYPOGRAPHY.math.pad_y` 上下留白（居中块级公式上下各 12px）；宽度超过可用宽度时不裁剪（横向可溢出，块级公式常见宽公式，保持 cpui canvas 不裁剪自身矩形，父容器滚动/裁剪按整页宽度）。
- 块间距沿用 `block_spacing`（非标题取 `block_gap`）。
- `md_window::estimate`：`NodeKind::Math` 改按 `TYPOGRAPHY.math.display_size * 1.6 + pad_y * 2.` 估算（与源码行数解耦），实际高度由 `window.measure` 回写。

**行内**（`math::inline`）：

- `paragraph_has_math(node) -> bool`：递归检查子树是否含 `NodeKind::InlineMath`。
- 不含公式：`md_inline::render_runs_weighted` + `rich_text` 原链路（零回归）。
- 含公式：改用自绘行内排版器 `render_math_paragraph(ui, doc, node, colors, size, line_height, weight, links, math)`：
  1. 把行内节点展开为项：普通文本 run（样式同 `md_inline`：bold/italic/strike/weight、code 背景、link 色与 URL）、`InlineMath` 原子（`layout(value, display=false, size, colors.text, …)`，`MathBox` 缓存命中）。
  2. 文本项按可断点切成 token：ASCII 单词（含连字符内）、空格、CJK 逐字、标点、行内代码原子；贪心折行（当前行宽 + token 宽 > `ui.available_width()` 则换行；行首空格丢弃；单个超宽 token 独占一行不拆）。
  3. 行高固定 = 传入 `line_height`（正文 26 / 标题 spec.line_height）；每行基线 = 行顶 + `(line_height - (ascent+descent))/2 + ascent`（用 `Font::ui(size)` 或标题字号 metrics）；公式基线对齐文本基线，按自身 asc/desc 上下溢出绘制（cpui canvas 只受祖先 clip 影响，不裁自身矩形）；**不增加行高**。
  4. 高度 = `lines * line_height`，用 `ui.canvas(Sizing::FILL, height)` 整段绘制（宽度 `Sizing::FILL` 由布局给可用宽）。canvas 内用 `Painter` 逐 run `p.text`（含 code 背景 `p.rounded`、删除线 `p.line`、链接色/下划线），公式经 `paint::draw_math`。
  5. 链接：布局同时产出 `link_hits: Vec<(Rect, String)>`（canvas 内坐标）；`response.clicked()` 时用 `ui.pointer()` 与 canvas `response.rect()` 换算本地坐标，命中链接 → 复用 `md_view` 的链接处理（内部「翻译此段」记 `links`，普通链接开浏览器）。
  6. 失败回退：`InlineMath` 布局失败时把 `doc.slice(node)`（含 `$`）作为普通文本 run 混排（正文样式）；不弹出错误。
- 已知限制（记 backlog）：含行内公式的段落不支持文本选中/复制（自绘 canvas，无 `rich_text` 选区）；普通段落不受影响。

## 7. 缓存

`preview/math/mod.rs` 的 `MathCache`：

- 键：`(tex: String, display: bool, size_bits: u32, color_rgba: u32)`（颜色进入键以支持 `\color` / 亮暗切换；暗色/正文色变化自然分键）。
- 值：`Option<Rc<MathBox>>`（`None` 也缓存 = 失败结果，避免每帧重复解析失败）。
- `layout_cached(tex, display, size, color, metrics) -> Option<Rc<MathBox>>`：命中克隆 `Rc`；未命中调 `tex::parse` → `layout`，插入；上限 128 条，超限淘汰最久未使用（`VecDeque`/访问时间戳）。
- 挂载：`MathCache` 为 `App` 字段 `math_cache`，经 `CodeCtx.math`（`&mut MathCache`）沿预览与译文渲染链传递；切文档不清空（键含源码与样式，不会串）。

## 8. 验证与交付

- **解析单测**（`preview/math/tex/mod.rs` tests）：
  - 子集 AST：`\frac{a}{b}`、`\sqrt[3]{x}`、`\sum_{i=1}^n`、`\left( x \right]`、矩阵/`aligned`/`cases`、重音、字体（`\mathbb{R}` → DoubleStruck 等）、`\text{中文}`；
  - 失败：未知命令 `\foo` → Err；未配对 `\left(` → Err；超深嵌套（`{`×150）→ Err（不栈溢出）；空/空白源码 → 空 Row 正常；超长源码 → Err；
  - 命令表抽查：希腊字母、关系符、大运算符、函数名。
- **布局单测**（`preview/math/layout` tests）：用测试 `FontSystem::new(&document_fonts())`：
  - `\frac{a}{b}`：`asc/desc/w` 合理、含面线 Fill；分式比单字符高；
  - `x^2_i`：上下标位置与宽度；`\sqrt{x}` 含线段项；`\sum_{i=1}^n`（display）上下限在正上下、行内（text）在右侧；`\begin{pmatrix} a & b \\ c & d \end{pmatrix}` 宽高与网格两行；`\hat{x}`/`\bar{x}`/`\vec{x}` 含路径/填充；
  - 未知命令返回 `None`；样式/缓存：`MathCache` 同键命中（`Rc` 指针相同）、键含颜色/display/size 区分、失败也缓存、LRU 上限。
- **主题单测**：`TYPOGRAPHY.math` 数值断言（display_size 18 / inline_size 16 / pad_y 12）。
- **字体单测**（`fonts.rs`）：8 个栈分别 `FontSystem::new` 成功且有度量；抽查各 kaTeX 字体字符：main 的 `∑/∫/∞`、italic 的 `x/α`、cal 的 `A`、frak 的 `A`、AMS 的 `A`、Typewriter 的 `x` 均可测量。
- **布局测试**（新 `crates/aimio-app/tests/math_block.rs`，复用 `tests/code_block.rs` 的离屏 Harness 方式）：
  1. 块级公式成功：含公式的预览 `$$...$$` 渲染高度显著小于同内容的纯源码卡片高度（或存在公式 canvas aria_label），且快照公式区域有墨迹（非背景色像素）；
  2. 块级失败回退：未知命令块级公式显示源码文本/回退卡片（节点高度与 W0 卡片一致），不崩溃；
  3. 行内公式不撑行高：同一文本加 `$x^2$` 与不加的段落高度相等，且行内公式区域有墨迹；失败行内公式显示原文 `$...$` 文本；
  4. 缓存：同文档重复帧稳定（无额外重排/崩溃）。
  具体断言按 Harness 可用的节点/像素 API 实现（与 code_block 测试同风格）。
- **离屏 shot**：更新 `xtask` 全块样本的公式段，覆盖：分式、上下标、根号、求和/积分、伸缩括号、矩阵/`cases`/`aligned`、重音、字体（`\mathbb/\mathcal/\mathfrak/\mathsf/\mathtt/\mathbf`）、行内公式（含与中文混排）、一个未知命令回退块；生成 `tmp/shots/w2-math-light.png` / `w2-math-dark.png` / `w2-math-fallback.png` 供所有者目测。
- **性能**：`cargo run --release -p aimio-app --example perf -- tmp/samples/long.md` 对比 W1 基线（preview steady p50 1.2 / p95 1.4 / max 1.4ms），公式缓存生效后不破 16.7ms 预算。
- **门禁**：fmt / clippy（`--offline --workspace --all-targets --locked -- -D warnings`）/ check / test workspace / `check-size` / `check-secrets`（Windows 用 Git bash）。
- **文档同步**：architecture/02-app-modules（preview/math 目录树）、architecture/overview 若涉及、roadmap W2 状态、CHANGELOG、pages.md 预览等级、CONTEXT。

## 9. W2 验收记录

- [x] 自动化测试 passed：解析单测 6 例（AST/字体变体/环境/子集外失败/深嵌套/符号与间距）+
  布局/缓存单测 6 例 + 行内混排单测 4 例 + 字体栈单测（8 栈度量与字形）+ 主题单测（MathSpec）+
  布局集成测试 `tests/math_block.rs` 3 例（块级 canvas 墨迹与失败回退源码 / 行内不撑行高 /
  行内失败回退原文）
- [x] perf `long.md`（10.4 万字符，无公式）：document open 18.2ms；preview open 17.6ms；
  preview steady p50 1.2 / p95 1.8 / max 1.9ms PASS（W1 基线 p50 1.2 / p95 1.4 / max 1.4ms；
  仍远低于 16.7ms 预算；公式布局缓存命中单测覆盖）
- [x] 离屏 shot：`tmp/shots/w2-math-light.png` / `w2-math-dark.png` / `w2-math-fallback.png`
  （样本公式段：积分、求和/根号/伸缩括号、矩阵与 cases、重音与字体、行内混排与行内失败回退、
  块级失败回退源码）
- [x] 门禁：fmt / clippy（--offline --workspace --all-targets --locked -- -D warnings）/
  check / test workspace / check-size / check-secrets 全绿
- [x] 所有者实机目测（2026-12-15 验收通过；实机截图：行内欧拉公式/勾股定理/二次方程求根公式，
  块级积分、麦克斯韦方程、3×3 矩阵显示正确）
- 证据分级：自动化测试 passed；perf passed；所有者实机目测 passed（2026-12-15）；
  `govern verify` 既有历史失败项与本轮无关。
