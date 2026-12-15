# Phase-6 W5 设计 / 实施稿：渲染子集扩展（SVG / Mermaid / LaTeX）

- 状态：实现完成（2026-12-16），待所有者实机目测验收（standards/10）
- 日期：2026-12-16
- 关联：[W0 设计稿](00-w0-foundation.md) · [Phase-6 合同](../../plans/phase-6-markdown-polish.md) · [research/12](../../research/12-ArcMD与cpui渲染适配评估.md) · [visual-baseline](../../ui/visual-baseline.md)
- 何时读：扩展/修复 SVG、Mermaid、公式子集前；W5 验收时

## 1. 落地对照

### 1.1 SVG（`preview/md_image/svg/`）

| 项 | 实现 |
|---|---|
| `A` 圆弧 | `geom.rs`：端点参数化转换，支持弧/扫掠标志、旋转、半径修正，零半径退化为直线，采样折线（≤128 段、约 11.25°）并精确落到终点 |
| 内嵌 CSS 与 `#id` | `svg/css.rs` + `svg/style.rs`：`<style>` 中标签 / `.class`（多 class）/ `#id` 简单规则；只应用已知属性（fill/stroke/stroke-width/opacity/fill-opacity/stroke-opacity）；级联：表现属性 < class < id < 内联 style，同优先级按源顺序 |
| `<use>` / `<symbol>` | `parse.rs`：`href`/`xlink:href`、`x/y/width/height`，`symbol` 支持 viewBox 等比缩放居中；缺失引用回退 `Unsupported("<use>")`，循环/深度 >16 回退 |
| 线性 / 径向渐变 | `svg/gradient.rs`：`linearGradient`/`radialGradient`、`stop-color/stop-opacity`、`href` 继承、`gradientUnits`；`fill/stroke="url(#id)"` 按首个 stop 纯色近似（不再回退 Unsupported） |
| `<marker>` 箭头 | `svg/marker.rs`：`marker-start/mid/end`（属性、内联样式、CSS），`markerWidth/markerHeight/refX/refY`、`orient`（`auto`/`auto-start-reverse`/角度）、`viewBox`、`markerUnits`；覆盖 line/polyline/polygon/path；嵌套 marker 跳过防递归 |
| 回退边界 | 其它子集外标签/坏 XML/缺失引用仍 `SvgError::Unsupported/Invalid` → 占位提示；外链/脚本不执行 |

### 1.2 Mermaid（`preview/mermaid/`）

| 图类型 | 支持语法与绘制 |
|---|---|
| `classDiagram`（`parse/class.rs`、`class.rs`） | `class Foo { ... }` 多行/单行成员、`Foo : +int x` / `Foo : +method()` 简写；关系 `<|--` `--|>` `*--` `--*` `o--` `--o` `-->` `<--` `..>` `<..` `..|>` `<|..` `--` `..`，`:` 标签与 `"1"`/`"*"` 多重性；成员按 `()` 分属性/方法区；分层布局、类框（类名/属性/方法）、带箭头连线与标签；泛型 `List~T~` 归一为 `List` |
| `stateDiagram` / `stateDiagram-v2`（`parse/state.rs`、`state.rs`） | `state "描述" as S`、`state S`、`state S <<...>>`（`{...}` 复合仅保留状态 S）、`[*] --> Idle` 起止（实心圆/圆环）、`A --> B`、`A --> B : label`、`->` 兼容；`--` 说明忽略；状态圆角框、箭头连线与标签 |
| `erDiagram`（`parse/er.rs`、`er.rs`） | `ENTITY { type name PK/FK/UK }` 单行/多行属性块、关系 `||` `|o` `o|` `}o` `o{` `}|` `|{` + `--`/`..` + `: label`；关系隐式建实体；实体框与基数文本标记（`1` / `0..1` / `1..*` / `0..*`） |
| 公共 | `graph.rs` 分层布局与连线交点；颜色全部取 `ReadingStyle.diagram`（不换 ArcMD 配色）；尺寸随 `DiagramSpec`（`z`）缩放；64KB 源码上限、300 节点上限 `TooManyNodes`、500 条连线上限 `TooManyEdges`；未知类型/解析失败回退源码卡片与本地化错误（`preview-mermaid-unsupported-diagram` / `parse-failed` / `too-many-edges` / 新增 `too-many-nodes`） |

### 1.3 LaTeX（`preview/math/tex/`、`math/layout/`）

- 对照 plinth 上游（`local/paths.md`：`F:\Warehouse\Github\plinth`，`plinth-markdown/src/math.rs`、
  `math/table.rs`、`math/tests.rs` 与 `plinth-typeset/src/math.rs`）确认本地命令/符号表已逐项对齐后继续扩充：
  - 新增符号约 200 项（`tex/table.rs`）：希腊变体（`\varkappa`、`\digamma`、`\varTheta`、`\varGamma`～`\varOmega` 等）、
    普通符号（`\imath/\jmath/\Bbbk/\eth/\mho/\Finv/\Game/\square/\Box/\Diamond`、牌花色、`\dag/\ddag/\bigcirc`）、
    二元运算（`\dotplus/\smallsetminus/\Cap/\Cup`、box 运算符、`\ltimes/\rtimes`、`\circledast` 等）、
    关系（`\leqq/\geqq/\lesssim/\gtrsim/\approxeq/\backsimeq/\precapprox/\subseteqq/\supseteqq/\Subset/\Supset`、
    `\vDash/\Vdash/\Vvdash/\nvdash` 系、`\ntriangleleft` 系、`\lessgtr/\gtrless/\pitchfork` 等）、
    箭头（`\leadsto/\rightsquigarrow/\leftrightsquigarrow/\circlearrowleft/right/\multimap`、鱼叉、`\Lleftarrow/\Rrightarrow/\nRightarrow` 系、`\Updownarrow` 等）、
    定界符/杂项（`\lparen/\rparen/\lbrack/\rbrack/\lgroup/\rgroup/\lmoustache/\rmoustache/\ulcorner` 等）、
    大运算符/函数（`\iiiint/\idotsint/\smallint/\injlim/\projlim` 系、`\sgn/\rank/\tr/\sech/\csch`）。
  - 新增命令：文本/字体 `\textsf/\textsl/\textmd/\textsc/\mathnormal/\mathds/\mathsfit/\tt/\sf`；
    重音/线 `\acute/\grave/\breve/\mathring/\dddot/\overleftrightarrow/\underleftarrow/\underrightarrow/\underleftrightarrow`；
    结构 `\genfrac/\pmod/\pod/\substack/\framebox`；样式/间距 `\scriptscriptstyle/\enskip/\hfill/\negmedspace/\negthickspace`、`\not` 增补否定符号。
  - 环境：新增 `\begin{smallmatrix}`；环境可选位置参数（`aligned[t]`、`array[t]{cc}`）；补 `alignedat` 列数参数消费；带星号变体（`align*`/`gather*`/`pmatrix*`/`cases*` 等）经既有去星逻辑可用。
  - 保留回退语义：未知命令/环境/未配对/深度与长度上限仍 `Err` 回退源码/原文，不 panic。

## 2. 自验记录（2026-12-16）

- SVG：`cargo test -p aimio-app --lib preview::md_image::svg` → 12 passed（圆弧/CSS/use/渐变/marker + 保留回退断言）；`svg` 目录外未改动。
- Mermaid：`cargo test -p aimio-app --lib preview::mermaid` → 9 passed（含 class/state/er 解析、布局与失败回退）；`tests/diagrams_images.rs` 更新支持列表（4 画布 + 未知图回退）通过。
- LaTeX：`cargo test -p aimio-app --lib preview::math` → 20 passed；`--test math_block` 3 passed；`tests/w4_content.rs` 通过。
- 全 workspace 测试、`cargo fmt --check`、`clippy --workspace --all-targets -D warnings` 通过（与 W3/W4 合并后复跑）。

## 3. 已知限制 / 待目测

1. SVG 渐变按首个 stop 纯色近似（未做逐像素渐变），CSS 不支持后代/伪类/属性选择器；曲线路径 marker-mid 落在采样点。
2. Mermaid：新三图仅自上而下分层布局；ER 基数用文本标记而非鸦爪图形；不支持方向控制/样式类/注解；其余图类型仍回退源码。
3. LaTeX：`\cancel/\bcancel/\xcancel` 仍只排参数不画斜线；`\over/\choose/\sideset/\mathclap/\colorbox` 等仍整条回退；极少数新增 Unicode 符号依赖系统字体回退字形。
4. 所有者实机目测重点：SVG 圆弧/箭头/渐变近似观感、Mermaid 三种新图布局与标签、公式新符号/环境渲染、各失败回退不崩。
