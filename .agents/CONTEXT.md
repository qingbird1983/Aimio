# 会话交接接口

- 更新：2026-12-30 · 会话主题：**Q-240 语法覆盖修复批五项实现（A1/B1/B9/C1/C2），待所有者验收** · 分支 `main`
- 下一轮首项：**Q-240 验收跟进**——所有者实机验收五项修复（重点 B1 折叠交互手感：标题栏 chevron 点击、编辑态 chevron 窄区与 CalloutEdit 面板并存）；验收通过后按惯例主动重建安装版（0.1.3 未升）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-240 五项修复已实现（2026-12-30，全仓 118 测试目标全绿）**：
  - **A1 行内公式 `$` 边界**：`parse/mod.rs demote_loose_math_text`——开 `$` 后/闭 `$` 前紧贴空白即降级字面（GitHub 口径）；显式栈遍历（递归会在 2MiB 线程先于 from_mdast 深度折叠爆栈，审计 20·1 同款坑）；双美元行内不校验。
  - **B1 可折叠 Callout**：`CalloutFold`（None/Collapsed/Expanded）从 `parse_head` 出发贯穿到 app；`LayoutFamily/BlockFamily::Callout` 加 fold；标题栏 chevron+窄区 `ActionKind::CalloutFold`（阅读/编辑态都生成，编辑态标题区 CalloutEdit 从 chevron 后起）；实际折叠 = 文档默认 XOR `BlockUiState.callout_toggled`。**已知边界：编辑面板重写 callout 头时 fold 重置**（`set_callout_head`/`format_head` 不携带 fold；如所有者要求保真，需给 format_head 加 fold 参数并保留原值）。
  - **B9 diff 高亮**：`Diff` 语言（`patch` 扩展名）+ `lexer/diff.rs` 行结构分类（`+`/-`/`@@`/`---`/元信息）；TokenKind::Inserted/Deleted/Warning 摘掉 dead_code。
  - **C1 frontmatter**：`document/meta.rs frontmatter_entries` 轻量 YAML 子集（点分嵌套路径/块序列/流式 `[a,b]`/引号剥壳；不支持多行字面量/锚点）；`typeset/blocks.rs` 展开卡改用它。
  - **C2 span color**：`TextStyle.color: Option<u32>`（hex，仅 HTML style 入口）双路径贯通——块级（tree.rs Piece→bridge）+ 段内流式（`Atom::HtmlOpen` Color 帧 + `format_style` 累积）；flatten 的 `styled` 闭包 `Color::hex` 进既有 `FlatInline.color` 槽。
- **待所有者裁决（backlog §3.1 ⏳ 未动）**：笔记方言批（B2~B8 范围与深度）、CJK 标点定界符方言（裁决后先小实验跑等价矩阵）。

## 关键实现事实（下一轮排查/续作用）

- **A1 遍历纪律**：凡在 from_mdast **之前**递归 mdast 树的后处理，一律显式栈（to_mdast 能建出 20k 层树，递归帧更大必爆 2MiB 线程栈；`tests/parse.rs deep_parse_survives_a_small_stack_thread` 是守门测试）。
- **TextStyle.color 语义**：`0xRRGGBB` u32（scene::Color 无 Eq/Hash 不能进 TextStyle）；Markdown 侧恒 None；合并方向 = 内层覆盖（`combine`/`combine_styles` 取 `right.color.or(left.color)`；`format_style` 帧序累积后帧覆盖）。
- **C2 双路径**：块级 HTML 走 `semantic/html/tree.rs`（Piece.color）→ `html_bridge::sourced_piece_node`；段内行内 HTML 走 `inline_atoms`（Atom::HtmlOpen）→ `inline_build::open_html_tag`（strong/em/del/mark 帧并入 color，其余标签 Color 帧）。改行内样式必须两条路径都动，集成测试 `semantic_normalize::html_span_style_color_becomes_text_style_color` 锁口径。
- **B1 交互机制**：复刻 FrontmatterToggle——app 两处（`reading_base/overlay.rs` 阅读态、`richtext/blocks.rs` 编辑态）toggle `callout_toggled: HashSet<BlockId>`，UiState 组装两处（reading_base/mod.rs、richtext/blocks.rs::build_ui_state）注入；scene `build_items.rs` 有 `richtext-callout-fold/expand` 命名。**不要用 bool 单值**（多 callout 各自切换）。
- **判定口径（沿用 research 44）**：CLI `export --to html` 是简化出口；scene/layout JSON 是 summary（无逐项 ops 颜色/高亮 token）——细粒度验证走专项单测，CLI 只能验块级结构（如 B1 折叠高度 53 < 展开 82）。
- TeX 环境已支持：aligned/cases/bmatrix/align/alignat/split/eqnarray/flalign（`tex/parser/command.rs:304-359`）；页内锚点 GitHub slug（`workspace/links.rs`）。
- 既有速查：`cargo test` temp PermissionDenied 时 TEMP/TMP 指仓库内 `target-scratch`；**不要**自动启动 Aimio GUI 或桌面 bat；Bash heredoc 反斜杠坑（写含 `\` 内容一律 Edit/Write 工具）；工作目录漂移注意（Bash cd 后相对路径）。

## 自验（2026-12-30，Q-240 实现轮）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过。
- 全量 `cargo test --workspace` **118 个测试目标全绿 / 0 failed**（新增约 10：A1 2、B1 3、B9 2、C1 2、C2 3，部分并入既有测试文件）。
- `aimio-core` 无头复测：A1 价格片段（InlineMath 只剩 `$E=mc^2$`）、B1 折叠/展开高度（53 < 82）；B9/C2 无 CLI 细粒度出口，以专项测试为证（CLI scene/layout 为 summary 模式）。
- `tmp/q240/` 复测片段已清理。

## 风险 / 待留意

- **B1 编辑面板 fold 重置**：所有者若在编辑页改 callout 类型/标题，原文 `-`/`+` 会被剥掉（format_head 不重组 fold）。验收时留意此点；保真改法 = `format_head` 加 fold 参数 + `set_callout_head` 读原 head 的 fold 回填。
- **CJK 定界符方言（A2/A3，research 44 遗留）**：规范 vs 中文体验裁决项未决；若做方言必须先跑全量等价矩阵（1440 基线中等价写法测试密集），勿直接改。
- **上下标 `^..^` / `H~2~O` 与 GFM 单波浪删除线同族冲突**：裁决笔记方言批时一并定。
- IPC overlapped 重写验收关注点、LayoutCache 失效接语言/主题切换点、本机完整性标签坑（`icacls` 排查）、发布链路代理 7897、cpui 快照补丁 13 文件（按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放）、安装版构建后清理 `target/`——均为长期有效注意事项。
