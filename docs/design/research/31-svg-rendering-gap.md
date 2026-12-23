# 31 图片渲染四项问题与 SVG 引擎能力缺口调研

- 状态：定稿（调研账本；2026-12-23）
- 日期：2026-12-23
- 关联：[调研 30](30-plinth-markdown-research.md) · [ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md) ·
  [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md) · [visual-baseline](../ui/visual-baseline.md)
- 何时读：排查/规划 Markdown 图片、徽章、远程 SVG 渲染问题，或评估 SVG 引擎升级前。
- **边界**：本机 plinth 当前仓库为 GPL-3.0-or-later，只读思路，不复制/翻译/结构性照搬任何源码。

## 背景与问题

所有者以 `briefs/222` 截图比对同一份 ArcMD README（左侧 Aimio-MD，右侧 plinth），报告四项异常：

1. 我方图片四角有 4 个方点暗影；
2. 徽标类（shields.io / Awesome MyGo 等）显示不完整，疑似“照着画”；
3. 贡献者墙（GitRanks）图片底色与头像显示错误；
4. Star History 图片文字与线条重叠、位置错乱。

需要回答：这些是否源于实现方式选型错误，以及 plinth 是否走了不同路线。

## 方法与来源

- 对比文件：本机 `F:\Warehouse\Github\ArcMD\README.md` 与 `briefs/222` 三张截图。
- 采样远程 SVG（2026-12-23，PowerShell `Invoke-WebRequest` 下载到临时目录，仅作结构统计）：
  `img.shields.io/badge/version-0.9.5-F21158`、`img.shields.io/badge/built%20with-Go%20%2B%20MyGo-00ADD8?logo=go`、
  `awesomemygo.dev/badge.svg`、`trendshift.io/api/badge/...`、`api.hellogithub.com/.../recommend.svg`、
  `gitranks.com/badge/repo/Ciao1019/ArcMD/contributors-wall.svg?rows=5`、
  `api.star-history.com/chart?repos=ciao1019/arcmd&type=date&legend=top-left`。
- 我方源码：`crates/aimio-markdown/src/media/image/svg/**`（约 1.9k 行）、
  `crates/aimio-app/src/preview/svg_paint.rs`、`crates/aimio-app/src/md_base/paint.rs`。
- plinth 源码：`E:\Warehouse\Github\plinth\crates\plinth-preview\src\svg.rs` 及 `svg/**`（只读思路）、
  `plinth-preview/src/image.rs`、`plinth-app/src/app/preview/markdown/images.rs`。
- 历史口径：[调研 30](30-plinth-markdown-research.md) §2.3 已记录 plinth SVG 为 6,816 行 / 18 文件的完整自研引擎。

## 事实与数据

### 1. 采样 SVG 用到的特性（我方 vs plinth 引擎）

| 样本 | 关键元素/特性 | 我方当前行为 |
|---|---|---|
| shields.io 徽章 | `<filter><feGaussianBlur>`、`<linearGradient>` 顶部高光、`<clipPath>` 3px 圆角、3 层重复 `<text textLength>`（带 blur 的阴影层 `aria-hidden`）、`transform="scale(.1)"` | filter/clipPath 忽略；渐变只取首 stop 当纯色；`textLength` 忽略；三层文字按原样绘制 |
| shields logo 徽章 | 上述 + `<image width=14 height=14 href="data:image/svg+xml;base64,...">` | `<image>` 直接忽略，logo 缺失 |
| Awesome MyGo / HelloGitHub | `<image>`（PNG data URL）、`<mask>`、`<clipPath>`、`<polygon>`、`<tspan>` | image/mask/clipPath 忽略；文字只按父元素坐标绘制 |
| GitRanks 贡献墙 | 134 rect、116 mask、36 clipPath、15 `<image>`（PNG/JPEG/SVG data URL）、`<style>.d{display:none}@media (prefers-color-scheme: dark){.l{display:none}.d{display:inline}}</style>` | `<image>`/mask/clipPath 忽略；`@media`、`display` 未支持，亮暗两组都画，后画的暗色组覆盖 → 黑底；头像缺失只剩底形 |
| Trendshift | linear/radialGradient + stops、tspan、transform | 渐变近似纯色，其余部分支持 |
| Star History 图 | 16 text / 4 tspan（词拆多段 dx）、`transform="translate(...)"`、`rotate(-90)` 轴标签、`<image>` PNG logo、`clipPath`、`filter`（feTurbulence + feDisplacementMap 手绘抖动）、`@font-face xkcd`（内嵌 woff） | 文字合并成单行且只变换锚点、不旋转字形，`dy`/`dx`/`textLength`/`rotate`/字体族字重均缺失 → 文字错位/相撞；image/clipPath/filter 忽略 |

### 2. 我方 SVG 实现的实际边界

- `media/image/svg/mod.rs` 自述：本地 SVG 子集；`SvgItem` 只有三种：纯色 `Fill`、`Stroke`、单锚点 `Text`。
- `gradient.rs`：首个 stop 颜色近似，`gradientUnits` 等忽略。
- `parse.rs`：`<image>` 直接返回；`clipPath`/`mask`/`pattern`/`filter` 仅跳过定义不执行；`text` 把所有后代文本用空格合并为一条，只读取主元素 `x/y/text-anchor/font-size`。
- `css.rs`：只支持标签/`.class`/`#id` 简单选择器，按 `}` 切块；`@media` 无法解析，`display` 不在样式属性表内。
- `svg_paint.rs`：每个 SVG 通过 cpui `Painter` 实时绘制；只提供单色 `fill_path`/`stroke_path` 和固定 UI 字体 `text`（无旋转/缩放字形/字距控制）。
- 图片统一圆角由排版层 `radius: 8*z` 施加给所有图片（包括 20px 高的徽章），与 SVG 自身圆角（如 shields 3px）不一致，徽章被过度圆角裁切。

### 3. 四角方点暗影

- `PaintBackend` 图片层此前用 cpui 元素 `.shadow(10*z, 2*z, image_shadow)` 给所有图片加阴影。
- cpui `paint.rs` 的阴影通过 `frame.covered(rect, radius)` 跳过圆角区域；Q-195 已取证并记录：圆角容器上用元素 `shadow` 会在角落留下方形残影（`third_party/cpui/crates/cpui-render/src/draw/canvas.rs` 的 `Covered::span`/阴影行计算）。
- 与 SVG 内容无关，是图片容器阴影层本身的问题，任何图片（PNG 熊 logo、GitRanks、Star History）四角都会出现。

### 4. plinth 的 SVG 路线（只读事实）

- `plinth-preview/src/svg.rs` 文件头：**自行解析 SVG，用 zeno 绘制，不依赖完整 SVG 渲染库**。
- 支持：路径与基本形状、填充/描边、变换、整组透明度、线性/径向渐变、图案、裁剪、蒙版、常用滤镜、`<use>`/`<symbol>`、嵌套 `<svg>`、`<switch>`、位图、`<style>` 内 CSS、文字（字形由调用方提供 `Glyphs`）；不支持项记录到 `Drawing::missing`。
- 输出形态：解析为 `Drawing`，`Drawing::render(width, height) -> Pixels` 离屏光栅为 RGBA 位图；Markdown 显示时按显示尺寸渲染，缩放与合成是位图路径。
- 因此 plinth 并非“直接显示原始矢量图/真图片”，而是“完整语义的 SVG 引擎 + 位图合成”；我方则是“小子集解析 + 每帧 cpui 矢量重绘”。

### 5. 许可事实

- 本机 plinth 当前 `LICENSE` 为 GPL-3.0，`README` 说明自 v0.1.0 起改为 GPL-3.0-or-later，v0.0.8 及更早为 Apache-2.0。
- 本仓 [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md) 明确：当前 GPL 上游只学思路，不得复制/翻译/结构性照搬；本仓已有 plinth 适配仅为高亮/公式/Mermaid 的旧 Apache-2.0 快照，不含 SVG 引擎。

## 结论

1. 四项问题归为两类：
   - 四角方点：图片容器使用 cpui 元素阴影的既有渲染缺陷，与 SVG 无关；
   - 徽章/贡献墙/Star History：**我们的 SVG 实现只是“纯色路径 + 定位文字”的窄子集，且渲染架构只能向 cpui Painter 输出这些有限图元**。渐变、`<image>`、`clipPath`/`mask`、滤镜、CSS 主题/`display`、`textLength`/`tspan`/旋转文字等真实徽章与图表 SVG 的常用能力都不在表达范围内。
2. 不是“plinth 用真图片、我们照着画”：plinth 同样是自研矢量引擎，但能力完整（约 6.8k 行、带离屏光栅合成），我们约 1.9k 行且为子集。差距是**引擎能力与渲染架构**，不是解码器/图片来源。
3. 现有“逐帧矢量直绘”架构对补齐 mask/滤镜/旋转文字/任意裁剪有结构性阻力（cpui `Painter` 只有单色/有限渐变路径、轴对齐文字、无裁剪栈）。继续在旧管线上零补丁会长期停留在“像但不对”。

## 对本项目的影响

- 可行方向（按推荐顺序）：
  1. **Phase 级立项：SVG 引擎改为“完整子集解析 → 后台离屏光栅 RGBA → 按显示尺寸缓存位图”**（对齐 plinth 最终形态而非抄代码）。需要：自研/复用既有传递依赖 `zeno` 的路径光栅；新增字形光栅端口（app 用 cpui-render 字体缓存提供字形位图，或核心提供行内字形接口）；补齐渐变、clipPath/mask、内嵌位图 data URL 解码、CSS 主题/`display`、完整文本布局（tspan/dx/dy/textLength/rotate/字体族与字重）；渲染坐标与主题（亮/暗）作为输入。需过 ADR（端口/依赖变更）与《设计稿》。
  2. 短期只做确定性修复（不宣称根治）：已修复图片四角方点（改自绘圆角阴影层）；后续可单独做 CSS 主题 `display`、内嵌 SVG/位图 `<image>`、渐变真值等小批，但 Star History 旋转文字与 GitRanks mask 仍受架构限制。
- 不建议直接引入 `resvg`（ADR-0020 明确不引）；不复制当前 GPL plinth 代码。
- 验收需新增真实语料回归：上述 7 个远程 SVG 样本脱机落盘为夹具，断言无占位/无缺 logo、文本不重叠（可用图像差异 + 结构断言）。

## 更新记录

- 2026-12-23：初稿；采样 7 类远程 SVG，定位四项问题的代码根因，区分“cpui 阴影残留”与“SVG 引擎缺口”；四角方点已按自绘圆角阴影层修复。
- 2026-12-23 修订：自绘阴影层透底被所有者否决 → 图片改扁平无阴影/无底色；SVG 缺口按 [ADR-0021](../adr/ADR-0021-resvg-svg-rendering.md) 改用 `resvg 0.49` 后台光栅为位图交 cpui `ui.image`（撤销上述“自绘圆角阴影层”与“自研引擎补全”方向）。
- 2026-12-23 性能补充：resvg 全尺寸光栅曾导致宫格缩略图/拖拽改宽卡顿（大滤镜 SVG 在 UI 线程解码 1600px 可达秒级）；修复为按显示宽度光栅 + 进程级内容哈希位图缓存 + 后台预取预热本地 SVG（512px），详见 CHANGELOG Q-196。
