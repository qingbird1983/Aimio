# Phase 7：Markdown 文档渲染覆盖与文档主题（Q-040 ~ Q-043）

- 状态：**已实施**（2026-12-06）；验收证据见 §12
- 日期：2026-12-06
- 关联：[roadmap §1 Q-040~Q-043](../roadmap/00-roadmap.md) · [排版语法演示](../../../briefs/LoomMD验收/排版语法演示.md)（本机 briefs）· [112.png](../../../briefs/LoomMD验收/112.png)（元数据表目标稿）· quiet-md `assets/themes/feishu.css`（本机参考）
- 何时读：改预览 / 译文的 Markdown 样式、frontmatter、代码高亮、数学公式或 Mermaid 之前

## 1. 背景与问题

翻译与模型配置已收口（Q-039）。阅读区的 Markdown 渲染仍是首轮预览的底线实现，
与「外文技术文档能顺畅读完」的产品目标有明确差距。用所有者提供的语法覆盖文档
（`排版语法演示.md`）在真机逐项核对，现状如下：

| 项 | 现状（2026-12-06 真机） |
|---|---|
| frontmatter | 五条元数据挤成一段纯文本，`---` 边界丢失 |
| 正文 / 标题字号 | 正文继承界面 13px；标题层级差异弱，与 112 稿差距明显 |
| 链接 | 可点，但主题 `link` token 是 `#0a0a0a`，看起来与正文同色 |
| `==高亮==` | 不识别，原样显示 `==…==` |
| HTML `<img>` | 不渲染（也不显示占位） |
| 代码块 | 语言标签正确，**无任何语法着色** |
| 数学公式 | 行内显示 `$…$` 原文；块级被当作代码块 |
| Mermaid | 当作普通代码块 |
| 嵌套有序列表 | 第二层起显示 `A. / a.`（gpui-base 固定行为） |
| 表格 / 引用 / 任务列表 / 脚注 / 分割线 | 基本正确，但配色与字号未按文档主题统一 |

结论：**正文结构已经能读，缺的是「文档主题」与三类富内容（高亮、公式、图表）**。
本项目此前的纪律是「学 quiet-md 的风格、不搬代码」；所有者本轮明确：能借用 quiet-md
的就借用，不自研。数学与 Mermaid 的独立实现正是 quiet-md 现成的两个模块，直接移植。

## 2. 目标与非目标

**目标**

- 默认文档主题 = **飞书**（照 quiet-md `feishu.css`）：正文 16/26、标题 26/22/20/18/16、
  蓝色链接、浅灰代码、2px 引用竖线、蓝色列表标记、表格 14/22；界面切暗色时文档主题
  同步切到暗色版（同一套 token 的暗色值）。
- 文首 frontmatter 渲染为**元数据表**（112 稿）：两列、key 列灰底、行分隔线、圆角容器。
- 代码块按语言着色（常见语言开箱可用）。
- **图片**：标准 Markdown 相对路径图片按文档目录加载；**HTML `<img>` 也识别**（含 `width`），
  块级图片水平居中、`alt` 显示为下方 12px 灰色题注。
- 数学公式（行内 + 块级）与 Mermaid 图（流程图 / 序列图等）可读；Mermaid 使用飞书的
  节点 / 箭头配色（不是默认灰）。
- 「渲染覆盖文档」逐项可验收；渲染层与翻译视图共用同一套文档主题。

**非目标（本期不做）**

- 文档主题切换器（设置页选主题 / 自定义 CSS）——本期固定飞书，记 backlog。
- `==高亮==`（见 §6.7；非标语法，需要预处理）。
- 嵌套有序列表字母编号的修正（gpui-base 固定行为，见 §6.7）。
- 表格编辑工具条、任务勾选回写源文件（语义属于编辑侧，不在阅读渲染）。
- 导出 HTML/PDF 的样式同步（导出走另一条格式化路径）。

## 3. 用户操作流程（产品形态）

```text
打开文档 → 右栏预览（或分栏右栏 / 译文视图）
┌────────────────────────────────────────────────────────────┐
│ ┌ title      │ LoomMD Markdown 功能参考文档                 │  ← frontmatter 元数据表
│ │ author     │ 测试作者                                     │
│ │ date       │ 2026-08-18                                   │
│ │ tags       │ markdown, test, mdnote                       │
│ │ description│ LoomMD 支持的 Markdown 语法、组件与排版能力… │
│ └────────────┴──────────────────────────────────────────────┘
│                                                              │
│  LoomMD Markdown 功能参考                        ← H1 26px     │
│                                                              │
│  ┃ 本文档系统展示 …                              ← 引用 2px     │
│                                                              │
│  正文 16 / 行高 26；链接蓝色；行内代码浅灰底。                   │
└────────────────────────────────────────────────────────────┘
```

无新增交互：打开文档即按文档主题渲染；译文块与原文块使用同一套样式。
frontmatter 不参与翻译（元数据原样保留）。

## 4. 文档主题规格（飞书）

颜色为文档自有常量，与界面亮/暗主题解耦（界面暗色时阅读区仍按此表，待暗色主题另行设计）。

| 元素 | 规格 | 来源 `feishu.css` |
|---|---|---|
| 正文 | 16px / 行高 26 | `.page` |
| 标题 | H1 26 / H2 22 / H3 20 / H4 18 / H5/H6 16，**字重 500** | `h1..h6` |
| 正文色 | `#1f2329` | `.page` |
| 链接 | `#336df4`，hover `#245bdb`，无下划线 | `a` |
| 行内代码 | 背景 `#f5f6f7`、边框 `#dee0e3`、圆角 4、左右内距 2-3 | `code` |
| 代码块 | 背景 `#f5f6f7`、边框 `#dee0e3`、圆角 8、14/22 | `pre` |
| 引用 | 左边框 2px `#bbbfc4`，文字 `#646a73` | `blockquote` |
| 列表标记 | `#1456f0` | `li::marker` |
| 任务勾选 | `#336df4` | `.task:checked` |
| 分割线 | 1px `#1f232926` | `hr` |
| 表格 | 14/22，表头背景 `#f2f3f5`，边框 `#00000017`，**圆角 8** | `table / th` + 实物 |
| 图片 | 块级居中，`alt` 作 12px 灰色题注 | 实物 |
| Mermaid | 节点浅蓝底 / 边、箭头蓝，系列色走 `themeVariables` | 实物 + `series_config` |
| 元数据表 | 见 §6.2（112 稿：key 列灰底、行分隔线、圆角容器） | 112.png |
| 正文宽度 | 820 上限（已有 Q-019 三档） | `.page max-width` |

> **口径**：上表以参考实物与 `docs/design/ui/visual-baseline.md` 为准；CSS 字面值与实物
> 冲突时（如 `feishu.css` 写 `table { border-radius: 0 }`），按实物。

**暗色文档主题**（界面暗色时启用；亮色 token 的暗色对应值，按飞书暗色文档的观感取值）：

| 元素 | 暗色值 |
|---|---|
| 正文 | `#e8e8e8`（跟随界面主题 foreground） |
| 链接 / hover | `#4e83fd` / `#7aa3ff` |
| 行内代码 / 代码块底 | `#2b2f36` |
| 代码 / 表格边框 | `#3a3f45` |
| 引用竖线 / 文字 | `#6b7178` / `#a8adb5` |
| 列表标记 | `#4e83fd` |
| 分割线 | `#ffffff1f` |
| 表头 | `#26292e` |
| 元数据表 key 列 | `#26292e` |

## 5. 渲染覆盖矩阵（验收口径）

以 `排版语法演示.md` 为唯一验收文档；逐项结论记录在 Q 行收尾证据，不写进看板。

| # | 语法 / 元素 | 目标 | 实现层 |
|---|---|---|---|
| 1 | frontmatter | 元数据表 | 自研插件（§6.2） |
| 2 | H1-H6 + 大纲 | 字号层级、大纲跳转不回归 | 主题层 + 现有大纲 |
| 3 | 粗 / 斜 / 粗斜 / 删除线 / 行内代码 / 转义 | 保持现状 | 组件 |
| 4 | `==高亮==` | 原样文本（记已知差异） | 不支持（§6.7） |
| 5 | 链接 / 带 title / 自动链接 | 蓝色、可点 | 主题 token |
| 6 | 图片（HTML `<img>`，含 width） | 按 src 加载，width 生效 | 自研插件（§6.4） |
| 7 | 图片（标准 `![]()`，相对路径） | 按文档目录加载，按原尺寸 / 宽度 | `image_source` |
| 8 | 引用（1-3 层） | 2px 竖线、灰字、嵌套缩进 | 元素样式 |
| 9 | 无序列表（`- * +`，3 层） | 保持现状 + 蓝色标记 | 元素样式 |
| 10 | 有序列表（3 层） | 数字编号（第二层字母记为已知差异） | 上游固定行为 |
| 11 | 任务列表（含 `X`、嵌套） | 保持现状 | 组件 |
| 12 | 水平分割线 | 1px `#1f232926` | 主题 token |
| 13 | 代码块（8 种语言） | 语法高亮 + 语言标签 | Q-041 |
| 14 | 表格（对齐 / 宽表 / 转义 / 行内格式） | 14/22、表头灰底 | 主题层 |
| 15 | 数学（行内 / 块级 / aligned / 矩阵） | KaTeX 排版 | Q-042 |
| 16 | Mermaid（flowchart / sequence） | 图渲染 | Q-043 |
| 17 | 脚注（引用 / 重复引用 / 定义） | 引用上标可读、定义区样式统一 | 主题层（待真机确认） |
| 18 | 长段落 / 中英混排 | 16/26、字距正常 | 主题层 |
| 19 | 边界：空链接 / 强调嵌套 / 硬换行 / 实体 | 保持现状 | 组件 |

## 6. 技术方案

### 6.1 文档主题层

新增 `crates/loommd-app/src/document_theme.rs`：

- 常量：正文 16、颜色表（§4）。
- `text_style() -> TextViewStyle`：段间距（8px）、标题字号、代码块、表格、表头、单元格、行内代码。
- `inline_code()` / `blockquote()` / `list_marker()`：元素级 `StyleRefinement`。
- `apply(cx)`：用 `KitTheme::update` 覆盖 `link` / `link_hover` token；`KitTheme::change`
  会重载默认主题，因此**每次切主题后重放**（启动 + 设置页切主题两处）。
- 正文大小与行高：阅读区 `TextView` 上 `.text_size(16)` / `.line_height(26)`。

约束（gpui-kit 0.12 组件层的样式面）：

- 能设：段间距、标题字号、代码块、表格、表头、单元格、行内代码、列表标记、引用。
- 不能设：正文色（跟主题 `foreground`）、链接色（只能改主题 token）、标题行高与外边距、
  嵌套有序列表编号（上游 `utils.rs` 固定字母）。
- 结论：不 fork gpui-kit；缺口记 backlog（升级后复查）。

### 6.2 Frontmatter 元数据表

- `loommd-md`：`ParseOptions::gfm()` 打开 `constructs.frontmatter`；新增
  `NodeKind::Yaml { value }`；翻译单元把 `Yaml` 归为 `Verbatim`（元数据不送译）。
- 预览 / 译文：`MarkdownExtensions::default().frontmatter().plugin(...)` 注册自定义插件。
- 插件解析照 gpui-kit `FrontmatterPlugin`（Apache-2.0/MIT，保留文件头来源声明）：
  顶层简单映射、`>-` / `|-` 块标量、拒绝嵌套/引号/注释等无法保真的语法（回退 YAML 代码块）。
- 渲染自研（112 稿）：圆角 8 容器、1px 浅灰 `#e5e6eb` 边框、每行 key 列 8rem 灰底
  `#f5f6f7` + `#646a73` 14px，值列 14px `#1f2329`，行间 1px 分隔线、上下内距 12。
- **默认折叠**：只显示一行摘要（`title` 的值 + 「展开 ▾」）；点击该行展开完整字段，
  再点收起。折叠状态按文档内位置做 key，切换文档不串。

### 6.3 代码高亮（Q-041）

- `gpui-kit` 增加 `syntect` feature（5.3.0，`regex-fancy` 纯 Rust，无需 onig）。
- 组件在 `install_text_view_defaults` 时自动安装代码块高亮器；`TextViewStyle.highlight_theme`
  用 feishu 的代码配色（`#b2565c` 关键字、`#89713a` 字符串、`#9759b3` 数字、`#3878b1` 类型、
  `#8d9096` 注释、`#5f7e43` 函数）。
- 语言覆盖用 syntect 默认语法集；未知语言保持纯文本。

### 6.4 图片（并入 Q-040）

- 阅读区 `TextView.image_source(|uri| …)`：相对 URI 相对**当前文档目录**解析，
  绝对路径与 `http(s)` / `data:` 原样交给 GPUI。
- 标准 Markdown 图片按图片固有尺寸绘制（大图最大宽度可后续加）。
- **HTML `<img>`**：注册 block / inline 插件匹配 `mdast::Node::Html`，解析
  `<img src alt width>`（简单的属性解析，不引入 HTML 解析器）；命中则渲染图片，
  未命中的 HTML（`<div>` 等）保持现状（原文）。`width` 作为显示宽度上限，高度等比。
- 文档切换时 resolver 需读最新路径（解析器捕获文档目录的 `Rc<RefCell<PathBuf>>`）。

### 6.5 数学公式（Q-042，借 quiet-md）

- 依赖 `katex-rs 0.3`（MIT）生成 KaTeX HTML；KaTeX 字体 21 个 ttf（0.49 MB，MIT）入
  `loommd-app` assets。
- 移植 quiet-md `src/editor/math.rs`（约 1150 行：katex.css 0.16 的小型模拟布局器，
  GPUI 绘制字形 / 边框 / SVG 路径）；去掉 `crate::theme` / `crate::assets` 依赖，
  改接 `document_theme` 与 `AppAssets`。
- 接入：`MarkdownPlugin`（block）匹配 `Node::Math`；inline 插件匹配 `Node::InlineMath`，
  通过 `InlineElement` 参与排版：元素高度固定为正文行高、基线用正文基线（约 0.7 × 行高），
  公式基线直接落在该位置——行高不被公式撑开，与中文同一基线。
- 公式固定 18px（块级）/ 16px（行内），`\displaystyle` 前缀（quiet-md 口径）。

### 6.6 Mermaid（Q-043，借 quiet-md）

- vendored `pele-rs 0.6.0`（MIT OR Apache-2.0 OR BSD-3-Clause OR 0BSD，约 3.3 MB 源码，
  无外部依赖）解析 / 布局 / 生成 SVG；`resvg 0.45`（MPL-2.0）栅格化。
- 移植 quiet-md `src/mermaid.rs`（约 850 行）：后台线程渲染、按「源码 + 宽度 + 主题」缓存、
  失败保留上一张图；去掉 `crate::settings::tr` / 本地化格式依赖，文案走 `loommd-i18n`。
- 接入：block 插件匹配 `Code { lang: "mermaid" }`；代码块右上角保留「代码 / 图」切换为
  backlog（首期固定显示图，解析失败回退代码块）。

### 6.7 明确不做 / 已知差异

| 项 | 原因 | 去向 |
|---|---|---|
| `==高亮==` | mdast 无对应节点；插件只能改写已有节点，不能凭空切分文本 | backlog（需要预处理或解析器扩展） |
| 嵌套有序列表字母 | gpui-base `list_item_prefix` 对 depth>0 固定 A/a | backlog（上游 issue / 升级复查） |

## 7. 依赖与许可

| 依赖 | 版本 | 许可 | 用途 | 备注 |
|---|---|---|---|---|
| syntect | 5.3（经 gpui-kit feature） | MIT | 代码高亮 | 纯 Rust regex |
| katex-rs | 0.3 | MIT | 公式 → KaTeX HTML | 新增直接依赖 |
| KaTeX 字体 | — | SIL OFL 1.1 / MIT | 公式字形 | 0.49 MB，随 assets；从 KaTeX 官方字体取（不用 quiet-md 改过 OS/2 位的版本） |
| pele-rs | 0.6.0 | MIT/Apache-2.0/BSD-3-Clause/0BSD | Mermaid → SVG | vendor 源码；须连同 `NOTICE`（fermaid / Pele / Mermaid 的 MIT 声明） |
| resvg | 0.45 | **Apache-2.0 OR MIT** | SVG 栅格化 | 需在 THIRD_PARTY/README 声明 |
| quiet-md 代码 | — | MIT（排除图标与品牌） | math.rs / mermaid.rs 移植基础 | 文件头保留 `Copyright (c) 2026 s1dashu` 与 MIT 声明 |

项目纪律调整：`local/paths.md` 原写「quiet-md 学风格不搬代码」，本轮所有者明确允许
借用其实现（MIT）。落地时在 `assets/brand` 或 README 的许可节登记来源。

**quiet-md 明确不覆盖的部分（不得借用）**：

- `assets/icons/`（82 个）与 `assets/editor-icons/`（24 个）为 Nucleo 商业授权图标，
  不得提取或再分发。
- 「Quiet」名称与应用图标（品牌素材）。
- 其 `vendor/zed`（GPUI 上游，另行遵循 Zed 的许可）；我们只借 quiet-md 自己的
  `src/editor/math.rs` / `src/mermaid.rs`，不搬它的 vendored GPUI。

## 8. 实施拆分

| Q | 内容 | 依赖 | 验收 |
|---|---|---|---|
| Q-040 | 文档主题（飞书亮 / 暗）+ frontmatter 元数据表 + 图片（相对路径 + HTML img） | — | 覆盖文档 #1、2、3、5-12、14、17-19；112 稿对照；真机截图；long.md 滚动预算不回归 |
| Q-041 | 代码块语法高亮（syntect + feishu 配色） | Q-040 | 覆盖文档 #13：8 种语言着色；未知语言不变 |
| Q-042 | 数学公式（借 quiet-md katex 布局） | Q-040 | 覆盖文档 #15：行内 3 例、块级 3 例（含 aligned / 矩阵） |
| Q-043 | Mermaid（借 quiet-md pele-rs） | Q-040 | 覆盖文档 #16：flowchart + sequence 渲染；坏图回退代码 |

每单独立可验收；Q-040 先落地，Q-041 可并行，Q-042/Q-043 各自一轮。

## 9. 验收

- **真实交付形态**：`loommd.exe briefs\LoomMD验收\排版语法演示.md`，逐项核对 §5 矩阵，
  截图留档；不只跑单测。
- **单测**：`loommd-md` frontmatter 解析 / 偏移；`document_theme` 的 token 映射（纯函数）；
  插件解析（照 gpui-kit 的用例：块标量、拒绝嵌套、空值）；数学 / Mermaid 移植模块保留
  上游测试中有价值的用例。
- **门禁**：fmt、clippy `-D warnings`、`cargo test --workspace --locked`、
  `bash scripts/check-size`、`bash scripts/check-secrets`。
- **证据分级**：passed / failed / skipped / blocked / not run 分开记，不混用。

## 10. 风险与待定

1. **性能**：Mermaid 首次绘制在主线程（有缓存）；需在 `long.md` 复测滚动 P95（本轮未跑）。
2. **行内公式**：`InlineElement` 已能承载，中文混排行距略紧，未逐像素调。
3. **Mermaid 体积**：pele-rs 3.3 MB 源码；已 vendor 并排除出门禁。
4. **暗色文档主题**：按现有 token 取值，未与设计稿逐项比对。
5. **frontmatter 边界**：只保证顶层简单映射与块标量；复杂 YAML 回退代码块。

## 11. 已定决策

- 2026-12-06：**文档主题默认飞书**，按 quiet-md `assets/themes/feishu.css` 落地；本期不做主题切换；
  界面亮 / 暗各一套 token，随界面主题切换。
- 2026-12-06：数学与 Mermaid **借用 quiet-md 实现**（MIT），不再自研；保留来源声明。
- 2026-12-06：HTML `<img>` 本期支持（自研轻量属性解析）；`==高亮==`、嵌套字母编号记为已知差异。
- 2026-12-06：本轮实施范围 = **Q-040 ~ Q-043 全量**（所有者确认）。

## 12. 验收结果（2026-12-06）

**passed（真机，`排版语法演示.md`）**

- 文档主题：正文 16 / 行高 26；标题 26/22/20/18/16；链接蓝；行内代码浅灰 + 细边框；
  代码块浅灰底 + 8px 圆角；引用 2px 竖线 + 灰字；列表标记与任务勾选蓝色；表格 14/22、
  表头灰底；分割线 1px。暗色界面下整套 token 切换，正文浅色、链接 `#4e83fd`。
- frontmatter：五行元数据渲染为两列元数据表（key 列灰底、行分隔线、圆角），
  `description` 不换行；不再出现在正文里，翻译单元将其视为不可译。
- 代码高亮：JavaScript / TypeScript / Python / Rust / SQL / Bash / JSON 均着色，
  无语言代码块保持纯文本；语言标签仍在右上角。
- 数学：行内 3 例（欧拉、勾股、二次方程）与块级 3 例（积分、麦克斯韦、矩阵）正常排版。
- Mermaid：flowchart 与 sequenceDiagram 均画成图，中文标签正常；宽度不超过正文列。
- 图片：`<img src="Icon.png" width="240">` 按文档目录加载，按 240 宽显示。

**passed（单测 / 门禁）**
- `loommd-md`：frontmatter 解析为独立块、偏移切片回原文（15 条解析测试）。
- `loommd-app`：frontmatter 解析（简单映射 / 块标量 / 拒绝嵌套与复合值）、HTML img 属性
  与相对路径（54 条单测）。
- `cargo test --workspace --locked` 全绿；clippy `-D warnings`；fmt；check-size（软提醒）；
  check-secrets。视觉项按 `docs/design/ui/visual-baseline.md` 真机逐项对照（亮 / 暗）。
