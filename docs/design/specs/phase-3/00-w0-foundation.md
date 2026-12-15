# Phase-3 W0 设计稿：分发器 / 解析扩展 / 排版规格表 / 依赖许可 / cpui spike

- 状态：W0 实现完成（所有者已验收通过）
- 日期：2026-12-15
- 关联：[Phase-3 合同](../../plans/phase-3-markdown-upgrade.md) · [ADR-0004](../../adr/ADR-0004-self-built-markdown-upgrade.md) · [research/11](../../research/11-markdown-rendering-baseline.md) · [research/12](../../research/12-ArcMD与cpui渲染适配评估.md) · [02-app-modules](../../../architecture/02-app-modules.md)
- 何时读：接 W0~W5 任一工作单元前；改 `preview/` 模块或阅读区排版数值前

## 1. preview 分发器与环节拆分

目标态：`md_view` 只做**顶层块分发与通用块布局**（段落 / 标题 / 列表 / 引用 / 表格 /
frontmatter / 分隔线），独立渲染环节各自成文件，接口固定为「源码 / Node → 绘制」：

| 文件 | 职责 | W0 现状 | 后续 |
|---|---|---|---|
| `preview/md_view.rs` | 块分发器 + 通用块布局 + 文档渲染入口 | 把原各分支抽成环节调用；标题/段落/列表/引用/表格/单元格样式取排版规格表 | W5 表格富文本/横滚 |
| `preview/code.rs` | 代码块 | mono 卡片（与拆分前等价，取规格表 code 数值） | W1 高亮/行号/复制/横滚 |
| `preview/math.rs` | 块级 / 行内公式 | 块级回退等宽源码卡片（与拆分前等价） | W2 自研 TeX 子集 |
| `preview/mermaid.rs` | Mermaid 代码块 | 回退等宽源码卡片（按 ```mermaid 语言分派） | W3 自研图表子集 |
| `preview/html.rs` | HTML 块 | 回退等宽源码卡片（与拆分前等价） | W4 白名单子集 |
| `preview/footnote.rs` | 脚注定义 | 定义行渲染（与拆分前等价）；引用解析由 `aimio-md` 提供 | W4 上标/回链/跳转 |
| `preview/md_image.rs` | 图片（image 环节） | 本地 png/jpeg/webp + data URL（既有） | W3 SVG 子集/GIF/远程/lightbox |
| `preview/md_inline.rs` | 行内 runs（样式段） | 现有行内映射；`Highlight` 暂按普通文本 | W4 `==高亮==` 底色 |
| `preview/md_window.rs` | 窗口化高度表 | 估计值改用排版规格表 | 随新块扩展 |
| `preview/document_theme.rs` | 阅读区配色 + **单一排版规格表** | 新增 `Typography` / `TYPOGRAPHY`（§3） | 持续唯一真源 |
| `preview/body_width.rs` | 单栏列宽三档 | Standard 820 / Wide 1040 / Full 无限 | — |

接口纪律（不预造 trait）：环节函数参数只传稳定数据（`ui`、`doc`、`node`、源码 / 值、`colors`、
规格表静态引用、链接收集槽）；环节内不读 `App`，不互相调用块布局（只经分发器或通用 inline 入口）。
出现第二个实现时再抽 trait。

## 2. `aimio-md` 解析扩展

- **数学**：`ParseOptions::gfm()` 之外开启 `constructs.math_flow = true`、`math_text = true`
  （`math_text_single_dollar` 保持默认 true，支持 `$x$` 与 `$$...$$`）。
  块级得到 `NodeKind::Math { value }`，行内得到 `NodeKind::InlineMath { value }`。
- **`==高亮==` 行内标记**：markdown-rs 不识别，解析后在 `Node` 树上把与原文切片一致的 `Text`
  节点拆成 `Text` 与 `NodeKind::Highlight`（样式段，子节点为内容 `Text`）：
  - `Highlight` 节点 range 覆盖 `==内容==`（含标记），子 `Text` range 覆盖内容本身；两者都能
    `doc.slice` 回原文；
  - 只配对同一行内非空 `==...==`；未配对 / 空内容 / 含换行 / 原文切片与解析值不一致
    （转义、实体等）保持普通文本；
  - 转义符（如 `\=`）可能被解析库排除在 `Text` 节点范围之外，按原文绝对位置的奇偶反斜杠
    判断标记是否被转义；
  - 顶层块 range 不变 → `split_units` 的块切分与缓存键（按原文切片哈希）不变。
- **脚注与引用定义解析**：
  - `Document::link_definition(identifier) -> Option<LinkDefinition>`：按规范化标识符
    （小写 + 空白折叠）查找 `Definition`，返回 `identifier / label / url / title`；
  - `Document::footnote_definition(identifier) -> Option<&Node>`：查找 `FootnoteDefinition`；
  - 遍历范围含嵌套容器；渲染层在 W4 用它们解析 `LinkReference` / `ImageReference` /
    `FootnoteReference`，`Definition` 块本身不显示。
- `outline::collect_text` 对 `Highlight` 递归取子文本；`md_inline::plain_text` 同理。

## 3. 阅读区排版规格表（对齐 ArcMD / Quiet.md；已由所有者验收确认）

单一真源：`preview/document_theme.rs` 的 `TYPOGRAPHY` 常量结构（blockMetrics 风格集中表）。
像素单位 = 逻辑像素（DIP）；亮/暗共用同一套尺寸，只有颜色分亮暗。

| 组 | 项 | 数值 |
|---|---|---|
| 正文 | 字号 / 行高 | 16 / 26（1.625） |
| 正文 | 块间距（非标题 top/bottom = block_gap） | 8 |
| 页面 | 页首留白 / 页尾留白 / 外层左右页边距 | 48 / 20 / 24 |
| 列宽 | 标准 / 较宽 / 全宽 | 820 / 1040 / 不限（保留三档） |
| 标题 | H1~H6 字号 | 26 / 22 / 20 / 18 / 16 / 16 |
| 标题 | H1~H6 行高（≈1.4X） | 36.4 / 30.8 / 28 / 25.25 / 26 / 26 |
| 标题 | H1~H6 上间距 | 26 / 22 / 20 / 18 / 18 / 16 |
| 标题 | H1~H6 下间距 | 10 / 8 / 8 / 8 / 8 / 8 |
| 标题 | 字重 | 500（保留 visual-baseline 口径；ArcMD 默认 400，可由所有者目测改） |
| 首块 H1 | 页面标题（仅预览首块为 H1 时） | 字号 34 / 行高 55.25 / 上 0 / 下 22 |
| 块间距规则 | 相邻顶层块 | `gap = max(上一块下间距, 当前块上间距)`；首块前 0 |
| 代码 | 字号 / 行高 | 14 / 22 |
| 代码 | 卡片内边距 / 圆角 / 边框 / 卡片头高 | 12 / 8 / 1 / 36（卡片头 W1 使用） |
| 表格 | 字号 / 行高 | 14 / 22 |
| 表格 | 单元格 padX / padY / 最小行高 / 每行追加 | 14 / 7 / 42 / 4（cpui table 行高先取 46） |
| 引用 | 竖线宽 / 竖线与内容间距 | 2 / 14 |
| 列表 | 每级缩进 / 项间距 | 24 / 4 |
| 行内代码 | 相对正文 | 0.875em（cpui rich_text `code` 原生口径，记录备用） |
| 图片 | 块级最大宽 / 题注字号 | 680 / 12 |
| 颜色 | 阅读区色板 | 保持飞书亮/暗两套（`DocumentColors` 不变） |

实现落位：`md_view` / `md_inline` / `md_image` / `md_window` / `panes::reading_body` 全部消费
`TYPOGRAPHY`（不散落裸值）；`body_width.rs` 消费 820 / 1040。分栏/译文视图沿用同一规格表
（行内/块级样式），译文列表页边距与页首/页尾同源。

## 4. 依赖与许可

- **新增外部依赖（仅两项，先登记后引入）**：`gif = "0.14"`、`roxmltree = "0.20"`，
  加入 workspace `Cargo.toml` 与 `aimio-app/Cargo.toml`；W0 先放 `aimio-app` `[dev-dependencies]`
  做链接验证（Cargo.lock 锁定 `gif 0.14.2` / `roxmltree 0.20.0`），W3 实装时移入 `[dependencies]`。
- **KaTeX 字体**：自原版 Aimio `assets/fonts/katex/` 复制 20 个 ttf（约 515KB）到
  `crates/aimio-app/assets/fonts/katex/`；许可为 **SIL OFL 1.1**（以 KaTeX/ArcMD 的 `OFL.txt`
  为准，修正原版仓内 MIT 的笔误），随目录放 `OFL.txt`。
- **plinth（Apache-2.0）**：W0 建 `licenses/plinth/` 放 plinth 的 `LICENSE` 与 `NOTICE` 原文
  （含其上溯 Winc/Quiet MD 归属），根 `THIRD-PARTY-NOTICES.md` 登记来源与使用方式；
  W1~W3 复制/适配的源码文件头保留来源与许可说明。
- **只读参考不复制**：Winc（GPL-3.0-or-later，只读思路）；ArcMD（MIT，仅参考排版规格与思路，
  W0 不复制其 Go 代码）。
- 根 `THIRD-PARTY-NOTICES.md` 作为唯一许可清单入口（含 gif / roxmltree 的 crate 来源与许可）。

## 5. cpui API spike（W0 验证）

| 能力 | cpui API | 验证方式/结论 |
|---|---|---|
| 自定义字体加载 | `FontSet::default()` + `FontStack::proportional(Vec<FontSpec>)` + `FontSpec::Bytes(include_bytes!)` + `Options::fonts(fonts)` | 单元测试 `preview::fonts::tests::bundled_katex_font_loads_and_measures_in_cpui`：加载 KaTeX_Main-Regular.ttf，`FontSystem::new` 成功、`metrics/measure` 有值；`boot::run` 已接 `Options::fonts` |
| 文本测量/绘制 | `Ui::font_system()`:`measure / measure_line / clusters / metrics`; `Painter::text / measure` | 编译 + 离屏 spike 测试 `canvas_path_and_text_spike_renders` 验证 `Painter::measure/text` |
| 路径绘制 | `ui.canvas(..).paint(|p| p.fill_path(&path, FillRule, color))`、`Painter::stroke_path`、`cpui::Path` move/line/quad/cubic/close | 离屏 spike 测试 `canvas_path_and_text_spike_renders` 验证 `Path` 填充像素为绿 |
| 文本复制 | `Ui::copy_text(text)`（`clipboard_text` 可读） | API 存在（cpui `ui.rs:697`）；W1 复制按钮直接使用，无需本地补丁 |
| 字体种类 | `FontKind::Custom(i)` / `FontKind::Math` / `Font::new(kind, size)` | 自定义字体栈作为公式字体主栈；无需系统 math 字体 |
| 离屏 Harness 字体 | `cpui_test::Setup::fonts(FontSet)` | `lib.rs` 导出 `document_fonts()`；shot/perf 注入同一套字体 |

## 6. 样本与基准

- `xtask samples` 的 `sample.md` 扩为全块样本：多语言/长行代码（含 mermaid）、块级与行内公式、
  HTML 块、脚注与引用式链接、宽表、`==高亮==`、SVG data URL / GIF data URL / 远程图占位。
- 基准：`xtask bench`（纯逻辑）与 `cargo run --release -p aimio-app --example perf -- tmp/samples/long.md`
  （离屏帧耗，预算 16.7ms）；W0 记录基线，W1~W5 对比。
- W0 实测基线（`long.md` 10.4 万字符，离屏 release）：document open 17.5ms / steady p50 1.2ms
  （p95 1.3 / max 1.4）；preview open 16.9ms / steady p50 1.2ms（p95 1.9 / max 2.3）——均 PASS。

## 7. W0 验收记录

- [x] 分发器 + 环节模块落位，既有渲染测试全绿
- [x] `aimio-md` math / `==高亮==` / 脚注与引用解析单测通过，偏移与块切分不漂移
- [x] `document_theme` 规格表落地（`typography_matches_the_w0_spec_table` 守门）；shot 截图见
      `tmp/shots/w0-preview-light.png` / `w0-preview-dark.png`（`cargo run -p aimio-app --example shot -- --page preview --path tmp/samples/sample.md --size 1400x900 [--theme dark] --out ...`）
- [x] 所有者 shot 目测确认排版规格表（2026-12-15 验收通过）
- [x] `gif` / `roxmltree` 登记并锁定（W0 在 `[dev-dependencies]` 链接验证，W3 移入 `[dependencies]`）；
      KaTeX 20 个 ttf + OFL.txt、`licenses/plinth/{LICENSE,NOTICE}`、根 `THIRD-PARTY-NOTICES.md` 落位
- [x] cpui API spike 测试通过（`bundled_katex_font_loads_and_measures_in_cpui`、
      `canvas_path_and_text_spike_renders`；`Ui::copy_text` API 核实存在）
- [x] 门禁：fmt / clippy / check / test / check-size / check-secrets 全绿
- 证据分级：自动化测试 passed；typography 视觉项 passed（2026-12-15 所有者 shot 目测验收通过）；
  仍保留 `govern verify` 的既有失败项（`.zcode` 偏差豁免 + phase-1 旧占位符/断链，与本轮无关）。
