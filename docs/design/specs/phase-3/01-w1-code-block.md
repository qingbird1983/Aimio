# Phase-3 W1 设计稿：自研词法高亮 + 代码块增强

- 状态：W1 实现完成（所有者 2026-12-15 实机目测验收通过）
- 日期：2026-12-15
- 关联：[Phase-3 合同](../../plans/phase-3-markdown-upgrade.md) · [W0 设计稿](00-w0-foundation.md) · [ADR-0004](../../adr/ADR-0004-self-built-markdown-upgrade.md) · [02-app-modules](../../../architecture/02-app-modules.md) · [standards/03](../../standards/03-security.md) · [standards/10](../../standards/10-ui-delivery.md)
- 何时读：维护代码块渲染 / 高亮适配层，或调整高亮配色与代码块交互前

## 1. 范围与不变式

合同 W1：自研静态规则词法高亮（从 plinth-syntax 复制/裁剪适配，无外部 crate、无 C 编译）；
spans 按块缓存后转 `rich_text`；亮/暗语法 token 表；代码块标题栏（语言标签 + 悬停复制 +
折行↔横滚切换）；≥2 行显示行号（不进复制内容）；默认软折行、按块会话内记忆；未知语言回退纯文本。

- 不新增 crate，不改配置 schema；`gif`/`roxmltree` 仍在 app `[dev-dependencies]`（W3 实装再移）。
- `aimio-md` 不改：块源码与 `start` 偏移沿用 W0；非代码块环节（math / mermaid / html）继续用
  纯源码卡片 `code::render_fallback`，不受本单元影响。
- 来源纪律：高亮词法来自 plinth-syntax（Apache-2.0，路径见 `local/paths.md`），每个适配文件
  头保留 `Adapted from plinth-syntax (Apache-2.0, see licenses/plinth/)` 声明；已剥离
  `plinth-core` 的 `Lines`/行上限常量与 `ropey` 增量编辑模型，只保留按行状态机扫描。
- 排版数值只进 `document_theme::TYPOGRAPHY`（W0 单一真源）；颜色只在 `document_theme` 取。

## 2. 文件结构

| 文件 | 职责 |
|---|---|
| `preview/highlight/mod.rs` | 对外 API：`resolve_fence` / `language_label`、`highlight_source`（行 → 字节偏移 token）、`HighlightCache`（按内容哈希 LRU，上限 64） |
| `preview/highlight/lang/mod.rs` | 裁剪后的 `Language` 规则结构与注册表（16 种语言 + `find` / `resolve_fence` 别名） |
| `preview/highlight/lang/{code,data}.rs` | 语言定义（原版 8 种 + 常用语言；剥离无关语言） |
| `preview/highlight/lexer/mod.rs` | `LineState` / `TokenKind` / `Token` / `Prefix` 与行首状态编码、工具函数 |
| `preview/highlight/lexer/{core,more1}.rs` | `impl Lexer` 扫描方法（按函数拆两个文件守 600 行） |
| `preview/highlight/lexer/{data,log,markdown,markup,shell,strings,style}.rs` | 各语言族行内扫描器（自 plinth-syntax 适配） |
| `preview/code.rs` | `CodeSession`（按块折行/复制反馈/命中矩形 + 高亮缓存）、`CodeCtx`（状态 + locale 句柄）、`render_block`、`render_fallback`、标题栏与逐行排版 |
| `preview/document_theme.rs` | 新增 `SyntaxColors`（亮/暗 21 项 token 色 + `TokenKind` 映射）并挂到 `DocumentColors::syntax`；`CodeSpec` 增标题栏/行号规格 |

`crates/aimio-app/src/preview/mod.rs` 登记 `pub(crate) mod highlight;`。
`math.rs` / `mermaid.rs` / `html.rs` 改调 `code::render_fallback`。

## 3. 词法高亮适配

**语言表（16 种）**：Python、Rust、JavaScript、TypeScript、Go、C、C++、Java、Shell、TOML、
YAML、JSON、HTML、CSS、SQL、Markdown。原版 8 种（markdown / javascript /
typescript / python / rust / bash→shell / sequel→sql / json）全部覆盖；`mermaid` 块由
`preview/mermaid` 环节单独分发（W3 前纯源码回退），不进代码高亮列表；`find` 支持 id 与
name（忽略大小写），`resolve_fence` 取围栏 info 第一个词，支持别名：`bash`/`sh`/`zsh`/
`console`→shell、`sequel`→sql、`js`→javascript、`ts`→typescript、`py`→python、`rs`→rust、
`yml`→yaml、`md`→markdown、`golang`→go、`c++`→cpp，以及扩展名匹配。未识别返回 `None`
（未知语言纯文本，不报错）。

**扫描接口**：

- `highlight_source(language: Option<&Language>, source: &str) -> Vec<Vec<Token>>`：按 `\n`
  切行（空源码 = 1 空行），逐行维护 `LineState`（块注释、三引号、raw string、heredoc、
  markdown fence 等跨行状态），单行超 10,000 字符不扫描（保持状态、该行无 token）。
  token 偏移从 plinth 的**字符偏移**转为**行内字节偏移**（按 `char_indices` 映射表），
  汉字/emoji 前缀下切片安全。
- 预览层只消费 `Token { start, end, kind }`；`TokenKind` 共 21 种（Text/Keyword/Builtin/
  Type/String/Escape/Number/Comment/Function/Decorator/Property/Variable/Tag/Attribute/
  Heading/Emphasis/Strong/Link/Inserted/Deleted/Warning）。
- 空行渲染时补一个空格占位，保证行高为 `line_height`。

**缓存（spans 按块缓存）**：

- `HighlightCache::lines(language, source) -> Rc<Vec<Vec<Token>>>`；键 = 语言 id +
  源码的 `DefaultHasher` 哈希（64 位）；命中返回值克隆 `Rc`，未命中计算后插入。
- 容量上限 64 条，超限淘汰最久未使用条目；缓存挂在 `CodeSession`（`App` 字段），随会话
  存在，切换文档不清空（键含内容哈希，不会串内容）。
- 每个代码块每帧只把缓存的 token 切成 `rich_text` runs（带颜色 `mono` run），不重复扫描。

## 4. 亮/暗高亮 token 表（`document_theme::SyntaxColors`）

背景沿用 `code_bg`（亮 `#f5f6f7` / 暗 `#2b2f36`）；取色参考 One Light/One Dark 色相并按
飞书亮/暗底调对比度（注释/字符串加实），**已由所有者 2026-12-15 实机目测验收定稿**，调整只改
`document_theme` 的两个 `SyntaxPalette` 常量。

| Token | 亮色 | 暗色 | 主用途（语言/token 来源） |
|---|---|---|---|
| text | `#1f2329` | `#e8e8e8` | 普通文本/空白间隙/未知语言 |
| keyword | `#a626a4` | `#c678dd` | 关键字（`fn`/`if`/`def`/`SELECT` 等）、Markdown Strong |
| builtin | `#986801` | `#e5c07b` | 内置对象/函数（`println`/`len` 等）、Markdown Emphasis |
| type | `#c18401` | `#e5c07b` | 类型/类名（Rust/YAML 大写类型等） |
| string | `#3a8a3c` | `#98c379` | 字符串/字面文本（含模板插值串外段） |
| escape | `#986801` | `#d19a66` | 字符串转义序列 |
| number | `#986801` | `#d19a66` | 数字/布尔/null 字面量、Escape 合并 |
| comment | `#787c85` | `#8b9099` | 行注释/块注释/文档注释 |
| function | `#4078f2` | `#61afef` | 函数定义/调用、链接（Markdown Link） |
| decorator | `#c18401` | `#e5c07b` | 装饰器/注解/Heading |
| property | `#e45649` | `#e06c75` | 属性/键名/JSON/YAML key |
| variable | `#e45649` | `#e06c75` | 变量/`$var` |
| tag | `#e45649` | `#e06c75` | HTML/XML 标签名 |
| attribute | `#986801` | `#d19a66` | HTML/XML 属性名 |
| heading | `#4078f2` | `#61afef` | Markdown 标题 |
| emphasis | `#986801` | `#e5c07b` | Markdown 强调 |
| strong | `#a626a4` | `#c678dd` | Markdown 加粗 |
| link | `#0184bc` | `#56b6c2` | Markdown 链接 |
| inserted | `#3a8a3c` | `#98c379` | diff/新增行 |
| deleted | `#e45649` | `#e06c75` | diff/删除行 |
| warning | `#986801` | `#e5c07b` | 警告/诊断行 |

`SyntaxColors::of(kind)` 逐项映射 21 种 `TokenKind`（不再合并类别，方便所有者逐项调色）；
亮/暗由 `DocumentColors::syntax` 与 `is_dark` 一起决定。

## 5. 代码块 UI 规格

**卡片**：沿用 W0 `CodeSpec`：`bg = code_bg`、1px `colors.border`、圆角 8。**不设
`overflow_hidden`**：cpui 对主轴方向自动高度且 `clip` 的容器会把内容尺寸算成 0（卡片高度塌缩），
且卡片子项没有自带背景，圆角裁剪并非必需。新增/使用规格（均入 `TYPOGRAPHY.code`）：

| 项 | 数值 | 说明 |
|---|---|---|
| header_height | 36 | 标题栏高 |
| padding | 12 | 卡片左右/底部内边距；标题栏左右内边距 |
| body_pad_top | 8 | 标题栏下到代码区顶 |
| header_size | 12 | 语言标签字号（UI 字体，颜色 `caption`） |
| gutter_size / gutter_gap | 12 / 12 | 行号字号（mono，颜色 `caption`）/ 行号列右间距 |
| size / line_height | 14 / 22 | 代码字号/行高（W0 已有） |
| 标题栏按钮 | 24×24 | ghost 图标按钮（`icon_button` 规格：圆角 12、图标 small）；两按钮间距 2 |

**标题栏**：左对齐语言标签：识别到的语言显示 `Language.name`（如 `Rust`/`Shell`/`SQL`）；
未知语言显示围栏 info 第一个词原文；无语言显示 `Text`。右侧固定两个 24×24 槽位：

1. **折行切换**（始终可见）：自动换行中显示 `IconName::ArrowLeftRight` + 提示/无障碍名
   “横向滚动”（`CodeScroll`）；横滚中显示 `IconName::Text` + “自动换行”（`CodeWrap`）。
   点击立即切换本块模式（同帧生效）。
2. **复制**（悬停显示）：正常显示 `IconName::Copy` + “复制”（`CodeCopy`）；点击调用
   `Ui::copy_text(value)` 复制块源码原文（纯代码：不含围栏/行号/标题栏），成功后在 1.2s 内
   显示 `IconName::Check` + “已复制”（`CodeCopied`），并 `request_repaint_after` 到期恢复；
   反馈期间即使指针离开仍保持可见。未悬停且不在反馈期时保留 24×24 空槽位（避免按钮跳动）。

悬停判定：卡片 `children_with_response` 的 `rect` 存回本块会话状态（下一帧起用上一帧矩形
+ `ui.pointer()` 判断是否在卡片内），不取容器 `Response::hovered()`，避免指针落在按钮上时
外层热区丢失导致复制按钮闪烁。

**代码区**：标题栏下方，左右/底 `padding`、顶 `body_pad_top`。

- **默认软折行**：逐行渲染。每行 `row(items_start)` = 行号列（≥2 行时）+ `rich_text` 代码行
  （`.w_fill()`、`text_size(size)`、`line_height(line_height)`，每条 run `.mono()` + token 色）。
  行号列宽 = 最大行号位数 × mono 数字宽度（`Font::mono(gutter_size)`，`measure`）+ `gutter_gap`；
  行号右对齐（`text_align(End)`）、`.line_height(line_height)`，与代码首行顶部对齐；折行后的
  续行没有行号。
- **行号条件**：按 `\n` 切行，行数 ≥ 2 才显示；单行不显示行号（但保留代码内边距）。
- **横滚模式**：`ui.scroll().flex_row().w_fill()` 横向滚动容器；内容列宽 = 行号列宽 +
  最长行宽（`Font::mono(size)` 测量所有行取最大，向上取整）；每行 `rich_text`
  `.truncate().w(max_line_width)` 单行不折行（宽度足够所以不省略），行号列仍固定在左并
  随内容横滚（整行在滚动区内）。
- 复制内容永远取原始 `value`，与显示模式、行号无关。

## 6. 会话状态（不改配置 schema）

`preview/code.rs` 的 `CodeSession`（新增 `App::code_session` 字段，`Default` 初始化）：

- `blocks: HashMap<BlockKey, BlockState>`：`BlockKey { start: usize, content_hash: u64 }`，
  `start` 为 `node.range().start`，`content_hash` 对 `(lang, value)` 哈希。`BlockState`
  保存 `wrap: bool`（默认 `true`）、`copied_until: Option<Duration>`、`last_rect: Rect`。
  上限 256 个块；插入新键且已满时清空重收（仅极端会话场景，文档注明）。
- `highlights: HighlightCache`：见 §3。
- 通过 `CodeCtx::new(&mut session, locale)` 构造句柄，沿
  `render_document` / `render_markdown` / `render_block` 递归传递（避免每个函数多两个参数，
  并守住 `md_view.rs` ≤600 行）；`panes.rs` 与 `translate_view.rs` 用 `std::mem::take`
  取出会话再放回（借用纪律）。`locale: aimio_i18n::Locale` 用于标题栏提示与无障碍名。
- UI 文案新增 `aimio-i18n` 条目：`CodeCopy`/`CodeCopied`/`CodeScroll`/`CodeWrap`（zh/en 同步）。

`md_window::estimate` 的代码块高度估算补上 `header_height`（`header_height + padding*2 +
行数 * line_height`），实际高度仍由渲染实测回写。

## 7. 验证与交付

- **高亮单测**（`highlight/mod.rs` tests）：16 种语言关键字/字符串/注释 token 抽查；跨行块注释/
  三引号/heredoc 状态延续；Markdown 标题/强调/加粗/链接；未知语言空 token；字符→字节偏移
  （中文前缀）；别名与显示名；缓存命中（`Rc` 指针相同）与 64 条 LRU 淘汰。
- **主题单测**：`CodeSpec` 新增值断言；`SyntaxColors` 亮/暗映射逐 `TokenKind` 非零且若干类别
  色值不同。
- **布局测试**（新 `crates/aimio-app/tests/code_block.rs`，`offscreen("preview", ...)`）：
  - 多行 Rust 块：语言标签 `Rust`；行号 `1..N` 存在；复制按钮仅悬停后出现；点击后
    `FrameOutput.clipboard == Some(源码)` 且按钮变“已复制”，`advance(>1.2s)` 后恢复“复制”。
  - 单行块：无行号标签，语言标签正确（如 `JavaScript`）。
  - 长行块：默认折行时该行渲染高度 > 单行行高；点“横向滚动”后按钮变“自动换行”且高度回落
    到单行；再点回折行高度恢复（会话内状态保留）。
  - 未知语言块：标签显示原文（如 `text`/`brainfuck`），无高亮崩溃；非代码块回退（math/html）
    不受影响（沿用既有测试）。
- **离屏 shot**：`xtask samples` 样本补一个未知语言纯文本块（` ```text `）；生成
  `tmp/shots/w1-code-light.png` / `w1-code-dark.png`（五块代码样本含多行/单行/长行/未知语言）、
  `w1-code-hover-light.png`（悬停显示复制按钮）、`w1-code-scroll-light.png`（横滚切换）供所有者目测。
- **性能**：`perf -- tmp/samples/long.md` 对比 W0 基线（preview steady p50 1.2 / p95 1.9 /
  max 2.3ms），高亮缓存生效后无明显回退，记录入本节验收记录。
- **门禁**：fmt / clippy（`--offline --workspace --all-targets --locked -- -D warnings`）/
  check / test workspace / `check-size` / `check-secrets`；`govern verify` 既有 15 项历史失败
  不在本轮引入范围。

## 8. W1 验收记录

- [x] 高亮单测（7 例）/ 主题单测（`syntax_palette_maps_every_token_kind_in_light_and_dark`）/
  布局测试（`tests/code_block.rs` 4 例）通过（自动化测试 passed）
- [x] 所有者目测高亮 token 配色与标题栏（2026-12-15 实机目测验收通过；shot：
  `tmp/shots/w1-code-light.png` / `w1-code-dark.png` / `w1-code-hover-light.png` /
  `w1-code-scroll-light.png`）
- [x] 长文档 perf 对比：preview open 17.7ms；steady p50 1.2 / p95 1.4 / max 1.4ms（W0 基线
  p50 1.2 / p95 1.9 / max 2.3ms）PASS
- [x] 门禁：fmt / clippy（-D warnings）/ check / test workspace / check-size / check-secrets 全绿
- 证据分级：自动化测试 passed；高亮配色/标题栏视觉项 passed（2026-12-15 所有者实机目测验收通过）；
  仍保留 `govern verify` 的既有失败项（`.zcode` 偏差豁免 + phase-1 旧占位符/断链，与本轮无关）。
