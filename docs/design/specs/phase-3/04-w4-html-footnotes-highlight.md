# Phase-3 W4 设计稿：HTML 白名单余项 + 脚注/引用解析 + `==高亮==`

- 状态：W4 验收通过（2026-12-15 所有者实机目测；`==高亮==` 亮/暗底色定稿）
- 日期：2026-12-15
- 关联：[Phase-3 合同](../../plans/phase-3-markdown-upgrade.md) · [W0 设计稿](00-w0-foundation.md) · [W3 设计稿](03-w3-mermaid-svg-images.md) · [ADR-0004](../../adr/ADR-0004-self-built-markdown-upgrade.md) · [02-app-modules](../../../architecture/02-app-modules.md) · [standards/10](../../standards/10-ui-delivery.md)
- 何时读：维护 HTML 白名单、脚注/引用式链接渲染、`==高亮==` 色 token 或脚注跳转前

## 1. 范围与不变式

合同 W4：① HTML 白名单余项（align 传播、子集标签细节、图片 alt/尺寸边界）；② 脚注（上标编号
链接 + 文末编号定义 + `↩` 回链 + 点击滚动定位）；③ `LinkReference` / `ImageReference` 解析
`Definition` 渲染，`Definition` 块不显示；④ `==高亮==` 行内高亮（亮/暗底色 token，保留原文偏移）。

不变式：

- 不新增 crate、不改配置 schema；`aimio-md` 不改（W0 已具备 `Highlight` /
  `LinkReference` / `ImageReference` / `FootnoteReference` 节点与 `link_definition` /
  `footnote_definition` 查找；块切分/缓存键不变）。
- 翻译切分与缓存键零回归：W4 只改预览渲染与文档主题，不改 `aimio-translate` 逻辑。
- 颜色/字号只走 `document_theme`；HTML 图片仍不显示 alt 题注（W3 口径），Markdown 图片显示。
- 网络/依赖红线不变（无新增网络调用；不引入任何 crate）。

## 2. HTML 白名单余项（`preview/html/`）

**块模型**（`build.rs`）：

| 变体 | 内容 | 说明 |
|---|---|---|
| `Block::Rich { pieces, align }` | 行内片段 + 对齐 | 文本流 |
| `Block::Heading { level, pieces, align }` | h1–h6 | 块级加粗 + 对齐 |
| `Block::Image(ImageSpec)` | `src / alt / width / align` | `picture` 暗色源同 W3 |
| `Block::Divider` / `Block::Break` | `hr` / `br` | 不变 |

- **align 传播**：块级容器（`div/p/h1-h6/center/details/summary/section/article/header/footer/
  main/aside/nav/figure/figcaption/blockquote/dl/dt/dd/ul/ol/li/table/thead/tbody/tr/td/th`）
  的对齐取 `align` 属性（left/center/right/justify→left）或内联 `style="text-align:…"`；
  `<center>` 固定 center；未指定则**继承外层**（`Option<Align>`：内层覆盖外层）。传播到其后的
  `Rich`（`rich_text.w_fill().text_align(Align::Center|End)`，未指定默认左）、`Heading`、
  `Image`（显式对齐才改；未指定默认居中，保留 W3 图片行为；连续同 align 图片一组
  `ui.flow().justify_start/center/end()`）。
- 已知限制：align 只在**同一个 HTML 节点**内传播；`<div align="center">` 单独一行包住后续
  Markdown 顶层块的跨块传播不做（记 backlog）。
- **标签细节**：`span/kbd/samp/tt/code/strong/b/em/i/a/sub/sup` 行内透传样式（`sub/sup` 普通
  文本，不加基线偏移——cpui rich_text 无逐 run 位移）；`details/summary` 始终展开显示
  （`summary` 块级加粗）；`h1-h6` 用 `TYPOGRAPHY.heading(level)` 字号/行高 + `heading_weight`；
  `script/style/template/noscript/head/title` 丢弃；`source` 忽略；未知标签保留文字不执行 CSS/脚本。
- **图片 alt / 尺寸边界**：
  - `src` 为空/缺失的 `img` 忽略；`alt` 缺省为空串（HTML 图片不显示题注，仅失败占位与无障碍名）。
  - `width` 属性/内联 style：px 仅接受**有限正数**（0/负/NaN/∞/非法忽略），上限 4096px；
    `%` 仅接受有限正数，clamp 到 `(0,1]`；渲染时再按 `draw_content` 的 `available.max(1.0)` 收界。
  - `height` 忽略（保持原始等比，不拉伸）。

## 3. 脚注（`preview/footnote.rs` + 跳转）

**编号索引 `FootnoteIndex::build(doc)`**：

- 按正文 `FootnoteReference` 首次出现顺序编号 1..（同一标识符重复引用同号）；未被引用的
  `FootnoteDefinition` 按定义顺序续号；`identifier` 比较不区分大小写（markdown-rs 已规范化）。
- 记录：每号的定义所在顶层块索引、首次引用所在顶层块索引；无定义的引用不编号（渲染原文）。
- 性能：`doc.source().contains("[^")` 为假时直接返回空索引（不含脚注的 10 万字文档零扫描）；
  索引为 owned 小向量，由 `render_document` / `render_markdown` 每帧填入 `CodeCtx.footnotes`。

**渲染**：

- `FootnoteReference`：上标数字（Unicode 上标 `⁰¹²³⁴⁵⁶⁷⁸⁹` 拼接，多位数可拼）+ `t.link`，
  key = `aimio://footnote/def/<number>`（accent 色）；无编号时保持现状原文切片。
- `FootnoteDefinition` 块：`编号.`（caption 色）+ 正文行内 runs + `↩` 回链 link
  （key = `aimio://footnote/ref/<number>`，仅被引用过的定义显示）；正文沿用行内 runs
  （定义内多段/列表合并为行内，已知限制）。
- `Definition` 块隐藏且不占高：`md_window::estimate(Definition) = 1`；`render_document` 跳过
  渲染且不打断相邻块间距（`previous_after` 保持上一块）。

**点击与滚动定位**：

- `LinkClick` 枚举（替换 `Option<String>` 链接槽）：`Translate(String)`（原「翻译此段」键）、
  `FootnoteDef(u32)`、`FootnoteRef(u32)`；`click_link` 按 URL 前缀分派，其余仍走
  `open_in_browser`（协议白名单不变）。
- `render_document` 末尾用本帧 `FootnoteIndex` 把脚注点击解析为**目标顶层块索引**，写入
  `OutlineMap.link_jump`；`panes.rs::reading_body` 收到后设置 `jump_row / jump_frames=24 /
  jump_last=None`，复用目录跳转的「估计跳 → 实测对齐」循环（P-018）。译文视图只消费
  `Translate`；译文行不跨块，无定义的脚注引用按原文显示。

## 4. 引用式链接 / 图片

- `LinkReference`：`doc.link_definition(identifier)` 命中 → link run（label = `plain_text(children)`，
  url = 定义 `url`，样式同 `Link`）；未命中 → 原文切片普通文本。
- `ImageReference`：命中定义时——独立成段（段落仅含该节点，或 `Link` 仅含该节点）→ 按块级
  图片渲染（url = 定义 `url`，alt 题注）；混排段落/行内 → 同 `Image` 行内链接（`🖼 alt` → url）。
  未命中 → 原文切片。
- `Definition` 块同上隐藏且不占高（`render_block` 已有空臂）。
- 含行内公式的自绘段落（`math/inline.rs`）同步支持 `Highlight`（底色矩形）、`LinkReference` /
  `ImageReference` / `FootnoteReference`（点击仍走 `click_link`）。

## 5. `==高亮==`

- 主题：`DocumentColors.highlight_bg`（`Palette` 新增亮/暗两项）；初值亮 `#fff3a3`、暗
  `#5c4a1a`，由所有者目测定稿（只改 `document_theme` 两行）。
- 行内：`md_inline` 的 `Inline` 增加 `highlight: bool`；`NodeKind::Highlight` 递归 children 且
  置位；`apply_style` 对非 code / 非 link run 加 `.bg(colors.highlight_bg)`（inline code 保留
  原生 muted 底；链接保留 accent 色 + 高亮底）。`plain_text` / outline 文本递归已覆盖。
- 原文偏移与切分：`Highlight` 仅拆行内 `Text`，顶层块 range 与原文切片不变 → W0 已锁定；
  W4 补 `aimio-translate` 回归测试（`==高亮==` 段落的 unit source/range/key 与
  `content_key(原块)` 一致、`render_view` 原样保留标记）。

## 6. 文件结构

| 文件 | 变更 |
|---|---|
| `preview/html/build.rs` | `Align`、`Block::{Rich,Heading}` 带 align、h1-h6、align 继承/覆盖、图片 align、width 有限数边界 |
| `preview/html/mod.rs` | 按 align 渲染 Rich/Heading/图片流；`inline_runs` 适配新变体；`node_has_image`/`render_paragraph` 识别 `ImageReference` / `LinkReference` |
| `preview/footnote.rs` | `FootnoteIndex`、`LinkClick`、脚注 URL 协议、定义编号 + `↩` 渲染 |
| `preview/md_inline.rs` | `Highlight` 底色、`LinkReference` / `ImageReference` / `FootnoteReference` 解析 |
| `preview/md_view.rs` | 引用图片块级判定、`Definition` 跳过不占高、`OutlineMap.link_jump`、`links` 类型改 `LinkClick`；行数超限拆 `md_extra.rs`（frontmatter/表格/链接打开） |
| `preview/math/inline.rs` + `inline_tests.rs` | 自绘段落的高亮/引用/脚注与 `LinkClick`（测试拆出守 600 行） |
| `preview/document_theme.rs` | `Palette.highlight_bg` + `DocumentColors.highlight_bg` |
| `preview/md_window.rs` | `estimate(Definition)=1` |
| `workspace/panes.rs` | 消费 `map.link_jump` 触发脚注跳转 |
| `translate/translate_view.rs` | 消费 `LinkClick::Translate` |
| `xtask/src/main.rs` | 样本补引用式图片定义；保持 W4 标记断言 |

## 7. 测试与验证

- 单测：`html/build.rs`（align 继承/覆盖/center/style、h1-h6、图片 align、width 0/负/NaN/∞/
  超大/百分比>100、details/span/未知标签文字）；`document_theme`（亮暗 highlight_bg 不同）；
  `md_window`（Definition 估高 1）。
- 回归：`aimio-translate` 测试（含 `==高亮==` 块切分/缓存键/对照视图原样保留）；
  `cargo xtask samples` 样本标记断言。
- 布局测试 `crates/aimio-app/tests/w4_content.rs`：高亮底色像素可见；脚注上标链接可点击并
  滚动定位到定义块，`↩` 回链跳回引用块；引用式链接渲染为链接文本且 `Definition` 不显示；
  引用式图片渲染为图片 canvas（alt 题注）；HTML align 居中/右对齐与 heading 字号；
  HTML 图片 width 边界（NaN/超大不崩溃）。
- shot：`tmp/shots/w4-{light,dark}.png`（W4 样本：高亮/脚注/引用链接与图片/HTML align 与
  heading）供所有者目测；perf `long.md` 对比 W3 基线（open 16.9ms / steady p50 1.2 /
  p95 1.3 / max 1.4ms），不破 16.7ms。
- 门禁：`cargo fmt --check` / `clippy --workspace --all-targets --locked -D warnings` /
  `check` / `test --workspace` / `bash scripts/check-size` / `bash scripts/check-secrets`。

## 8. 实现与验收记录

- [x] 实现完成 + 自动化测试：lib 139 例（新增 `footnote` 编号 2、`html/build` align/heading/
  width 4、`md_window` Definition 估高 1、`document_theme` 高亮 token）；集成
  `tests/w4_content.rs` 3 例（高亮底色像素 + 脚注上标/`↩` 双向跳转；引用式链接/图片渲染且
  Definition 隐藏；HTML align/heading/details/span 与图片 width 边界；暗色墨迹范围断言
  居中/右对齐）；`aimio-translate` 新回归 1 例（`tests/highlight.rs`：引用/脚注/高亮块切分、
  缓存键与仅原文视图不变）；全 workspace 测试通过。
- [x] shot：`tmp/shots/w4-light.png` / `tmp/shots/w4-dark.png`（样本 `tmp/samples/w4.md`：
  `==高亮==`、引用式链接、脚注上标 + 编号定义 + `↩`、`<div align=center>`/`style="text-align:right"`、
  `<h2>`、`details`、引用式图片题注）。
- [x] perf：`long.md` preview open 18.6ms；steady p50 1.2 / p95 1.7 / max 1.8ms PASS
  （W3 基线 open 16.9ms / p50 1.2 / p95 1.3 / max 1.4ms；长文无 `[^` 时脚注索引零扫描）。
- [x] 门禁：fmt / clippy（`--workspace --all-targets --locked -D warnings`）/ check / test
  workspace / check-size / check-secrets 全绿（check-size 仅既有 briefs/tmp 提醒）。
- [x] 所有者实机目测（2026-12-15 验收通过；`==高亮==` 亮/暗底色 `#fff3a3` / `#5c4a1a` 定稿）
- 证据分级：自动化测试 passed；perf passed；shot 已生成；所有者实机目测 passed（2026-12-15）。
- 已知限制：HTML align 跨 Markdown 顶层块不传播（同一 HTML 节点内传播）；脚注定义内多段/
  列表合并为行内；`sub/sup` 无基线偏移（普通文本）；`↩` 回链跳首次引用块（重复引用不逐个回链）。
