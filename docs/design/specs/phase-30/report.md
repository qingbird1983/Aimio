# Phase 30 阶段进度报告（写给非技术读者）

- 日期：2027-01-01（实现与自动验证）· 2027-01-01（所有者实机走查通过）
- 本阶段目标（一句话）：让 Aimio 的 Markdown 阅读与编辑支持常用中文笔记方言（WikiLink 双链、Obsidian 图片嵌入、行内标签、`[TOC]` 大纲块），并修好中文标点紧贴粗体/斜体时的解析问题。

## 完成了什么（3~5 条，无行话）

- WikiLink 双链：`[[目标]]`、`[[目标|别名]]`、`[[目标#锚点]]`、`[[#锚点]]` 在预览隐藏语法、编辑态 Smart/光标显示语法且源映射一致；编辑页 Ctrl+单击链接打开（工作区内目标文档新窗口并跳锚点，同文档锚点就地跳转），阅读/译文页按既有链接点击规则同窗口打开并跳锚点；目标缺失显示缺失态，点击只提示「未找到」，不新建文件、不写盘。
- Obsidian 图片嵌入：`![[图片.png]]` 与 `![[图片.png|120]]` 走既有本地图片管线（宽度按 px 生效，坏图/缺失走既有占位）；非图片目标保持字面文本，不做文档嵌入。
- 行内标签：`#标签`、`#2026-Q4`、`#示例/笔记` 显示标签前景色与圆角底色，仅样式、不交互；标题 `# `、URL 片段、代码、邮箱等不误判。
- `[TOC]` 目录块：独占段落的 `[TOC]`（任意位置、大小写不敏感）渲染为大纲列表，条目按标题层级缩进，点击条目滚动到对应标题；无标题时为空块不报错；编辑页 Ctrl+单击条目把光标移到标题。
- 中文定界符 A2/A3：补齐中文标点紧贴强调的解析——`**（括号边界）**` 与第二组全角方括号粗体会拆成两组独立粗体（中间「与」不加粗），支持多组与组内含斜体等格式；A2 既有补判不回归；英文、空格分隔与标准嵌套写法保持标准结果。
- 导出与往返：未编辑块保留原字节，编辑块保留原方言语法；可读文本展开 WikiLink/嵌入/`[TOC]` 条目，HTML 输出 `<a class="wikilink">`、`<img>`、`<span class="tag">`、`<nav class="toc">`。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 | passed（自动） | WikiLink 三种写法、显示文本、预览/编辑标记显隐与源映射：`tests/phase30_dialect.rs`、`m1a_show_markup.rs`、`semantic_normalize.rs`、`source_map.rs`；读取/编辑同源 `LayoutCache`/`Scene` |
| A2 | passed（自动） | 阅读/译文 WikiLink 点击打开文档并跳锚点、同文档锚点滚动：`workspace::links::tests::wikilink_*` 2 条；编辑页 Ctrl+单击 WikiLink 新窗口并带锚点：`richtext::tests_phase30::ctrl_click_wikilink_*`；修复跨文档锚点打开被新文档回顶清除与首帧滚动范围未量出 |
| A3 | passed（自动） | 解析表缺失态注入 `UiState.wiki`（缺失 span 使用 `wiki_missing` token）；缺失点击不跳转、不新建文件、提示「未找到」（中英文 i18n）；`workspace::links::tests::wikilink_resolution_table_marks_missing_*` |
| A4 | passed（自动） | 嵌入图宽几何（120px→120×60 vs Natural 200×100）：`m3_image_pipeline::obsidian_image_embed_px_width_controls_layout_geometry`；L1 非图片/非法参数保留字面：`phase30_dialect.rs`；坏图/缺失沿用既有占位测试 |
| A5 | passed（自动，含已知 shortcut） | 标签样式 token（`tag`/`tag_bg`）与边界反例（标题/URL/代码/邮箱等）：`phase30_dialect.rs` 3 条 + `note_dialect` 单测；**已知 shortcut**：转义 `\#` 在导入 `RichText` 时已去反斜杠，L1/L2 暂无法区分并会按标签着色，已登记 roadmap §3.2 backlog（M5 交接摘要中已向所有者说明） |
| A6 | passed（自动） | `[TOC]` 独占段落任意位置/大小写不敏感/无标题空块零高/缓存失效：`phase30_dialect.rs`；阅读/译文点击滚动与编辑 Ctrl+单击移动光标：`workspace::links::tests::wikilink_local_anchor_and_toc_entry_click_scroll`、`richtext::tests_phase30::ctrl_click_toc_entry_moves_editor_caret_to_heading` |
| A7 | passed（自动） | 导出与编辑往返：`phase30_dialect.rs` 文本/HTML/往返断言 + `roundtrip.rs`/`edit.rs` 既有往返回归；未编辑块原字节保留 |
| A8 | passed（自动） | A3 重切：`tests/cjk_dialect.rs` 4 条（相邻两组、三组/前导尾随、斜体/组内格式、标准与 `****` 保持、节点切片范围一致）；A2 用例 `tests/parse.rs` 2 条不回归；全量等价矩阵 **1612 passed / 0 failed / 1 ignored**（M4 基线 1608 + 4） |
| A9 | passed（自动） | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、`scripts/check-size`（1 项活文档软上限提醒）、`scripts/check-secrets`、`govern.py verify` 全绿；结构守卫 `structure_guard.rs`/`dependency_guard.rs`/`phase29_guard.rs` 随全量测试通过 |
| A10 | passed | 所有者 2027-01-01 实机走查通过（走查样例 `tmp/phase30-walkthrough/`，A1~A8 逐项目测）；安装版重建（版本沿用 0.1.5 不升）：`cargo build --release -p aimio --locked` → `target\release\aimio.exe` 24,463,872 B（2027-01-01 17:21:41，sha256 `88f4fd1263b2c1b429a24ac244993194138fe508381193ad19eabbcc2289a3dd`，exe 版本 0.1.5）→ `ISCC.exe installer\aimio.iss` → `dist\aimio-0.1.5-setup.exe` 8,886,753 B（2027-01-01 17:21:59，sha256 `f646d482118c469de3b83d754efad4eb3c0b8b99c02361b12a40f01cfb19d7f1`） |

## UI 走查（仅启用 standards/10 且本阶段含 UI 交付时必填；其余写"不适用"）

| 页面/视图 | 目标等级 | 达成等级 | 走查清单（10 §6） | 所有者目测 |
|---|---|---|---|---|
| 阅读/译文页 WikiLink/标签/嵌入图/`[TOC]` | L2 | L2 | Harness/场景查询：显示文字、缺失态 token、链接命中、TOC 条目锚点滚动、嵌入图宽几何 | 通过（2027-01-01） |
| 编辑页 WikiLink/标签/`[TOC]`/CJK 重切 | L2 | L2 | Harness：Ctrl+单击 WikiLink 新窗口/锚点/缺失 toast、Ctrl+单击 TOC 移动光标、缺失态 token、reveal markup、实时解析表刷新 | 通过（2027-01-01） |

> 本阶段无 L3 宣称；L2 完成以所有者实机走查通过为准（A10）。

## 架构接缝核对

- 后端优先（standards/11 / ADR-0016）：方言识别在 `aimio-markdown::note_dialect`（L1 semantic 与导出共用）；目标/文件表纯函数在 `aimio-workspace::links`/`scan`；WikiLink 收集在 `aimio-markdown::document::wiki`；`[TOC]` 识别/条目/导出在 `document/{toc,export_dialect}.rs`；CJK A3 重切在 `aimio-markdown::parse::cjk_emphasis`；App 只做 `workspace/wiki.rs` 解析表缓存、`UiState.wiki` 注入与点击路由，无解析/路径/几何算法；无新增 crate、无新增第三方依赖、无 tokio。
- 单一活文档 + 预览基准（ADR-0023）：预览/编辑/译文/分栏/缩略共用同一 `RichDoc`/`LayoutCache`/`LaidDoc`；方言不新增页面私有排版，缺失态仅经缓存键 `BlockCacheKey.wiki`/`ui_signature` 失效受影响块。
- 后端归属与源映射：未改 parse `NodeKind`/document 模型；`note_dialect` 片段偏移映射回模型文本；A3 新节点范围均通过 `Document::slice` 回原文；源文本唯一真源不变。
- 发现偏差：转义 `\#tag` 标签识别为已知 shortcut（未在 M4/M5 修复，登记 backlog）；混合 `*`/`**` 交叉与 `****` 相邻组保持标准既有结果，不在 A3 重切范围；均如实记录。

## 体量核对（standards/04 §7）

- 活文档：新增 1 篇（`docs/design/specs/phase-30/report.md`）/ 总数 170 篇（软上限 150，既有超限提醒 +1，按阶段流程新增报告不强行清理）。
- 账本：ADR 新增 0 篇；research 新增 0 篇（既有调研 44 更新/引用）。
- .agents/：工作文件数 2（上限 10）；CONTEXT 行数 < 150。
- 代码：新增文件均 ≤ 600 行（`src/parse/cjk_emphasis.rs`、`tests/cjk_dialect.rs`、`src/workspace/wiki.rs`、`src/document/wiki.rs`、`richtext/tests_phase30.rs`）；`app.rs` 600 行整、`typeset/cache.rs` 600 行整；`scripts/check-size` 硬门禁通过。
- 依赖：新增 0 个（`Cargo.toml`/`Cargo.lock` 无变更）。
- tmp/：文件数 11（含走查样例 `tmp/phase30-walkthrough/` 3 个文件；AI 管理临时产物，不入库）。
- 豁免登记：无。

## 规范复查（standards/09 四问，逐篇结论）

- 有漏洞吗：转义 `\#tag` 在 `RichText` 去反斜杠后无法区分（已知 shortcut，backlog）；WikiLink 缺失仅提示不新建；跨文档锚点跳转已修复（视口回顶与首帧滚动范围）；A3 重切对非匹配/含未配对星号写法保守保持标准结果。整体边界集中在 L1/workspace 纯函数与 `workspace/wiki.rs` 缓存，无 App 业务逻辑回潮。
- 过严吗：无新增过严门禁；`check-size` 活文档软上限提醒属既有问题，按流程不强行清理；CJK A3 条件仅在「闭合定界符紧贴 CJK 标点、后跟非空白」时触发，标准写法保持。
- 过松吗：各里程碑均有后端单测或 Harness 行为测试；M4 的解析表/点击/缺失/滚动与 M5 的 A3 都有专门回归；全量 1612/0/1 无既有回归；UI L2 已由所有者 2027-01-01 实机走查确认（A10）。
- 冗余或矛盾吗：设计稿 §0/§2.1/§2.3/§2.4/§2.5/§4/§5、矩阵台账行、roadmap、CHANGELOG、CONTEXT 已同步；计划文档保留历史验收清单；M6 报告新增并登记进阶段目录（无需额外索引，沿用 specs 目录约定）。

## 已知问题与风险

- 转义 `\#tag` 仍会按标签着色（shortcut；修复需源字节映射方案），已记 backlog。
- M5 A3 重切为保守策略：混合 `*`/`**` 交叉场景与 `****` 相邻未配对组保持 CommonMark/标准既有解析结果，不强行重切。
- `aimio-platform` 命名管道测试在 CI runner 上偶发 `recv_timeout(2s)` 超时（本地全量通过），既有 flaky，已记 backlog。
- 安装版按所有者验收后重建，版本沿用 0.1.5（不升）；其余已知项见上。

## 对下阶段的影响

- 所有者 2027-01-01 已实机走查通过（`tmp/phase30-walkthrough/` 样例）；安装版重建与产物记录见 A10；隔离的已知问题（转义标签、CI flaky）按 backlog 保留。
- Phase-30 收尾后可继续 backlog：`![[文档]]` 文档嵌入、定义列表 B3、Emoji 短码 B8、转义标签源字节修复、`aimio-platform` CI flaky 测试。
- 阶段收尾时无发布版本号变更（沿用 0.1.5）、分支未推送/未合并；后续 2027-01-02 已随 v0.1.6 发布（分支已合并入 `main` 并删除）。

## 文档更新清单

- 新增：`docs/design/specs/phase-30/report.md`
- 修订：`docs/design/specs/phase-30/00-markdown-dialects.md`（§0/§2.1/§2.3/§2.5/§4/§5）、`docs/design/specs/phase-12/02-syntax-coverage-matrix.md`（Phase-30 台账行）、`docs/design/roadmap/00-roadmap.md`（Phase-30 状态/决策日志/backlog）、`CHANGELOG.md`（M4/M5 条目）、`.agents/CONTEXT.md`（M4/M5/M6 交接与当前状态）；本阶段未新增 crate/目录，crate README 未逐轮改写（按根 AGENTS「README 不逐轮改」）
