# 工作上下文交接卡

- 更新：2027-01-01（会话主题：Phase-30 M6 验收通过、安装版重建与阶段收尾）

## 当前状态（对照 roadmap 看板）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.5（已发布，Release workflow 成功）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- 分支：当前 `phase-30-markdown-dialects`（自 `main` `8a8f921` 新开，已有 M1 `4ce37be`、M2 `5dd1af4`、M3 `37d3cc4`、M4 `b54c0fa`、M5 `0b367a4`、M6 报告 `e911406`、M6 验收/安装版提交）；`main` 已含 Phase-29 + Q-252 + Phase-30 规划文档 + v0.1.5 发布提交 + CI 记录 `f5c6a43`；分支未推送/未合并。
- `main` CI：`53097830045` 首次 FAIL 于 `aimio-platform` 既有命名管道测试 `a_path_sent_over_the_pipe_reaches_the_listener_and_survives_empty_connections`（CI runner 上 `rx.recv_timeout(2s)` 超时，本地全量通过）；rerun success；最新 CI `53099813637` success。判定既有测试偶发超时（Flaky），已登记 backlog。
- 当前安装版（本地，Phase-30 重建，版本沿用 0.1.5）：`dist\aimio-0.1.5-setup.exe` 8,886,753 B（2027-01-01 17:21:59，sha256 `f646d482118c469de3b83d754efad4eb3c0b8b99c02361b12a40f01cfb19d7f1`）；`target\release\aimio.exe` 24,463,872 B（17:21:41，sha256 `88f4fd1263b2c1b429a24ac244993194138fe508381193ad19eabbcc2289a3dd`，exe 版本 0.1.5）。GitHub Release v0.1.5 资产仍为原 CI 构建：`aimio-0.1.5-setup.exe` 8,847,314 B（digest `sha256:ea9bdea042c4b1d8f28e1362e55418338f054f70cad46d4447fc5515d81f053b`；未随本轮重建发布）。

## 本轮完成了什么（2027-01-01）

1. **Phase-30 规划落盘（所有者三轮 grilling 定稿，确认）**：方案 `docs/design/plans/phase-30-markdown-dialects.md`、设计稿 `docs/design/specs/phase-30/00-markdown-dialects.md`（提交 `fdbd013`）；矩阵台账行、roadmap 已更新。范围：B4 WikiLink、B5 Obsidian 图片嵌入（仅图片含宽度）、B6 行内标签（仅样式）、B2 `[TOC]`（独占段落任意位置）、CJK 定界符 A3；不做 B3/B8/文档嵌入。
2. **v0.1.5 发布**：合并 `phase-29-unified-source-truth` 到 `main`（ff）；版本 0.1.4→0.1.5；本地门禁全绿（1578/0/1）；GitHub Release [Aimio v0.1.5](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.5) 已创建；main CI 记录 `f5c6a43`。
3. **Phase-30 M1 落地（提交 `4ce37be`）**：L1 行内笔记方言归一（`InlineNode::WikiLink{target,alias,anchor}`、`wiki_link_label`、`InlineSource::Text` 映射模型偏移；Obsidian 图片嵌入归一到 `Image` + `ImageSizing::Px`；行内标签 `TextStyle.tag` 样式位）；`[TOC]` 独占纯文本段落归一为 `BlockFamily::TableOfContents`/`LayoutFamily::TableOfContents`；`query::marker_reveal_ranges` 返回方言整段源区间；`tests/phase30_dialect.rs` 8 条。未改 parse `NodeKind`/document 模型。shortcut：转义 `\#` 在 RichText 文本已去反斜杠，L1 暂无法区分转义标签（已记 backlog）。
4. **Phase-30 M2 落地（提交 `5dd1af4`）**：`aimio-workspace::links` 新增 `WikiTarget { Anchor, Document, Missing }`、`resolve_wiki_link`、`resolve_wiki_image`（安全拒绝矩阵、canonicalize 前缀校验、词法规范化、精确→ASCII 忽略大小写、同目录优先→相对路径字典序）；`heading_slugs` 下沉 `aimio-markdown::parse::outline` + `TocEntry`/`toc_entries`；workspace 重导出保持 API；单测 +4。
5. **Phase-30 M3 落地（本轮，已提交）**：
   - `note_dialect.rs` 上移为 crate 顶层（semantic 与导出共用）；`document/toc.rs` 新增 `[TOC]` 识别/`doc_toc_entries`/`doc_toc_signature`；`semantic::fill_toc_entries` 在整篇投影与块级/窗口缓存路径填入条目。
   - `render/colors.rs` 新增 `tag`/`tag_bg`（标签前景/底色）与 `wiki_missing`（缺失态前景）；`inline_spans.rs` 接入；内部链接与 TOC 条目沿用 `colors.link`。
   - 缺失态契约：`typeset::UiState.wiki: HashMap<String, WikiLinkStatus>`（键 = `wiki_link_href` 编码 `[[target#anchor]]`；`WikiLinkStatus { Resolved, Missing }`，默认 `Resolved`）；`UiState::wiki_status`；`BlockCacheKey.wiki` + `EstimateKey.wiki` + `ui_signature` 含解析表签名（缺失态变化只失效受影响块）；WikiLink 经既有 `Item::Link`/`HitRegion::Link`（url=`[[target#anchor]]`）。
   - L3：`LayoutFamily::TableOfContents { entries }` 由 `layout_toc` 排大纲列表（缩进 `level - 1`、`Item::Text` + `Item::Link` url=`#slug`，无标题空块零高）；`BlockCacheKey.toc`/`EstimateKey.toc` 含大纲签名；`cache_estimate` 按条目数估高；M1 段落占位移除。嵌入图宽验证（120px→120×60）。
   - 标记显隐：`inline_markup` `RevealFlags.markup`/`RunState.markup` + `inline_flat.FlatInline.markup`（开/闭标记，含键去重）；Shown/reveal 时合成原语法 `[[target#anchor|`/`]]`，Hidden 只显别名/目标。
   - 导出：新增 `document/export_dialect.rs`（`export_text.rs` 调用），可读文本展开 WikiLink（显示文字）/嵌入（target）/`[TOC]`（按层级缩进条目）；HTML `<a class="wikilink" href="target.md#anchor">`、`<img src alt width>`、`<span class="tag">#tag</span>`、`<nav class="toc"><ul><li class="toc-depth-N"><a href="#slug">…</a></li></ul></nav>`；Markdown 往返保留原方言。
   - 测试：`phase30_dialect.rs` 新增 5 条（共 13 条）+ `m3_image_pipeline.rs` 嵌入图宽 1 条；全量工作区测试、fmt、clippy `-D warnings`、check-size、check-secrets、govern verify 通过。
6. **Phase-30 M4 App 解析表与点击交互落地（本轮，已提交）**：
   - 后端：`aimio-markdown::document::wiki` 新增 `collect_wiki_links(&RichDoc)`（`WikiLinkRef { href, target, anchor }`，只在普通 `Text` run 识别，跳过代码/行内对象/HTML/frontmatter，含表格单元格）；`aimio-workspace::links` 新增 `parse_wiki_href`/`is_wiki_href`/`resolve_wiki_href`；`scan` 新增 `collect_files`/`scanned_files`（优先复用 `app.scanned` 已扫描树，否则按根扫描）。
   - App：新增 `workspace/wiki.rs`（`WikiLinksState` 缓存，键含文档代次/`text.revision()`/解析代次/扫描代次/工作区与文档路径；无工作区时以文档所在目录为解析根）；`App.wiki_links` 在 `App::ui` 与编辑页首次导入后刷新，阅读/译文 `render_document` 与编辑 `blocks::ui_state` 注入 `UiState.wiki`；点击时按当前文件表重新解析。
   - 交互：`reading_base/action.rs::click_link` 对 `[[...]]` 显式分流（避免 `#`/`:` 误判 scheme）；`workspace/links.rs::open_wiki_link`：`Document` 阅读页同窗口打开+跳锚点、编辑页 Ctrl+单击 `doc_windows.queue` 新窗口；`Anchor` 同文档跳转；`Missing`/锚点未命中仅 toast（i18n `workspace-wikilink-missing`，含「未找到」），不新建不写盘；编辑页 `richtext/hits.rs::open_link_at` 同入口；TOC `#slug` 阅读点击滚动、编辑 Ctrl+单击移动光标到标题。
   - 修复既有跨文档锚点打开缺陷：新文档 `ViewportRestore::Top` 不再清除已请求的锚点跳转（`panes.rs`/`translate_base.rs`），且 `reading_base/shell.rs::clamp_jump_target` 在首帧 `max_offset` 为 0 而目标 > 0 时返回 `None` 保留 `jump_row` 下帧再启动，避免目标被钳到 0。
   - 测试：`document::wiki` 2 条；`links_tests::wiki_href_roundtrip_and_resolution` 1 条；阅读 Harness `workspace::links::tests::wikilink_*` 2 条（解析表缺失态 token、缺失点击不跳转不建文件+toast、跨文档锚点打开滚动、同文档锚点与 TOC 点击滚动）；编辑 Harness `richtext::tests_phase30` 2 条（Ctrl+单击 WikiLink 新窗口/锚点/缺失 toast、Ctrl+单击 TOC 移动光标）；全量 **1608 passed / 0 failed / 1 ignored**；fmt、clippy `-D warnings`、check-size（`app.rs` 600 行整）、check-secrets、govern verify 全绿。
   - 遗留 shortcut：转义 `\#tag` 在 `RichText` 已去反斜杠，L1/L2 暂无法区分（已登记 roadmap §3.2 backlog）。
7. **Phase-30 M5 CJK 括号边界强调（A3）落地（本轮，已提交）**：
   - 新增 `aimio-markdown::parse::cjk_emphasis`（`parse/mod.rs` 挂载，`dialect.rs::split_dialect` 在方言配对完成后调用 `resplit_cjk_emphasis`）：对标准产出的同型 `Strong`/`Emphasis` 按源码定界符重切。标准嵌套（`**（括号边界）**与**[方括号边界]**` 标准为外层 `Strong` 包内层 `Strong(与)`）交替重配为并列组（两个独立 Strong + 中间普通文本「与」）；标准未闭合外层的悬空链（如 `...**[方括号边界]**后文` 留下兄弟文本 `**`）按「前文本悬空定界符 + 同型强调节点 + 后文本闭合定界符」同规则重配。支持 3 组及以上、组内含 Emphasis 等行内节点、单星斜体。
   - 切分条件沿用 A2 `is_cjk_punct`：闭合定界符紧贴 CJK 标点、后跟非空白字符；内容段非空、单行、首尾非空白、不含未配对星号；英文/空格分隔/标准嵌套（`**a **b** c**`）/混合 `*`/`**`/`****` 未配对写法保持标准结果；不改 parse `NodeKind`/document 模型，节点范围均 `Document::slice` 回原文。
   - 测试：新增 `tests/cjk_dialect.rs` 4 条（相邻两组/三组与尾随/前导/斜体与组内格式/标准及 `****` 保持 + 全节点切片/子节点范围一致）；全量工作区测试 **1612 passed / 0 failed / 1 ignored**（M4 1608 + 4，无既有用例回归）；fmt、clippy `-D warnings`、check-size、check-secrets、govern verify 全绿。
8. **Phase-30 M6 总验收与阶段收尾（2027-01-01，本轮提交）**：
   - 阶段报告 `docs/design/specs/phase-30/report.md`：A1~A9 自动通过、A10 所有者实机走查通过（2027-01-01，走查样例 `tmp/phase30-walkthrough/` 覆盖 A1~A8）；阅读/编辑 UI 走查 L2 通过；架构接缝、体量核对、规范复查已记录；设计稿 M6 行、roadmap（Phase-30 移入已完成/已验收）、CHANGELOG、CONTEXT 同步。
   - 自动门禁复跑：fmt、clippy `-D warnings`、全量工作区测试 **1612 passed / 0 failed / 1 ignored**、check-size（活文档 170 篇，1 项软上限提醒）、check-secrets、govern verify 全绿。
   - 安装版重建（版本沿用 0.1.5 不升）：`cargo build --release -p aimio --locked` → `target\release\aimio.exe` 24,463,872 B（2027-01-01 17:21:41，sha256 `88f4fd1263b2c1b429a24ac244993194138fe508381193ad19eabbcc2289a3dd`）→ `ISCC.exe installer\aimio.iss` → `dist\aimio-0.1.5-setup.exe` 8,886,753 B（17:21:59，sha256 `f646d482118c469de3b83d754efad4eb3c0b8b99c02361b12a40f01cfb19d7f1`）；GitHub Release v0.1.5 资产保持原 CI 构建不变。
   - 已知遗留（backlog）：转义 `\#tag` 标签 shortcut、`aimio-platform` CI flaky 测试。

## 下一步（按优先级）

1. Phase-30 已收尾（分支 `phase-30-markdown-dialects` 已提交全部里程碑，未推送/未合并；推送、合并 main、tag 等按所有者指示执行）。
2. 后续候选 backlog：`![[文档]]` 文档嵌入、定义列表 B3、Emoji 短码 B8、转义 `\#tag` 源字节修复、`aimio-platform` 命名管道 CI flaky 测试（加长/重试 `recv_timeout(2s)` 或先等监听就绪）。
3. 新阶段按所有者指示立项（先 grilling/方案/设计稿/看板再动代码）。

## 未决问题

- 无。

## 关键提醒

- 调研 44 有两条过时：B7 上下标、A2 CJK 补充强调已由 Q-241 F1/F2 在 `parse/dialect.rs::split_dialect` 落地；本轮只余 A3。
- Phase-30 矩阵台账行在 `specs/phase-12/02-syntax-coverage-matrix.md`（M1~M6 状态已同步；阶段已收尾）。
- Phase-30 实现注记：方言识别在 L1（`note_dialect.rs`），未改 parse NodeKind / document 模型；CJK A3 在 `parse/cjk_emphasis.rs`（标准嵌套与悬空链按 `is_cjk_punct` 口径重切）；行内标签用 `TextStyle.tag` 样式位（非独立节点）；`[TOC]` 识别为 `BlockFamily::TableOfContents`，M3 已换大纲列表块；缺失态契约 `UiState.wiki`（M3），App 注入在 M4 已接；shortcut：转义 `\#` 标签 L1 暂无法区分（已记 backlog）。
- 测试基线：Phase-30 M1 后全量 1589/0/1，M2 后 1593/0/1，M3 后 1601/0/1，M4 后 1608/0/1，M5/M6 后全量 **1612 passed / 0 failed / 1 ignored**（fmt、clippy `-D warnings`、check-size 通过含 1 项活文档软上限提醒、check-secrets、govern verify 全绿）。
