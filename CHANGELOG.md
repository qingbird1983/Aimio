# 更新日志

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/);
版本语义:阶段交付即版本(M0 = 0.1.0 起步),未经发布不占版本号。

## [Unreleased]

### Added

- **Q-253 升级 cpui 快照 v0.4.3 → v0.5.0（2027-01-02）**：
  - `third_party/cpui` 整体替换为上游 v0.5.0 四 crate 快照（`cpui` / `cpui-icons` / `cpui-render` / `cpui-test`；不含上游新增的 `cpui-desktop` / `cpui-documents` / `cpui-notify`）；本地两组补丁按 0.5.0 重放为 12 文件（A 焦点环宽度 Q-203/ADR-0022 6 文件；B 运行时换字体 Q-225-B 6 文件；`cpui-test/harness.rs` 补丁取消）；`Cargo.lock` 仅 4 个 cpui 包 0.4.3→0.5.0（包数 445 不变）。
  - 0.5.0 三条 Breaking（`integrated_title_bar`、spinner 改 `FrameOutput::wake`、`DragOut::files_later`）均不涉及 Aimio 用法，业务代码零改动。收益（上游宣称，未做本机基准）：大图/渐变/子像素文本/透明边图片/图片缩放与位图共享更快、不透明面板跳过内部边框、悬停重绘限频（#697）；修复中文破折号/省略号/引号换行裁剪、零宽字符与变体选择符、IME 结束组合、多行输入 CJK 段落崩溃、Windows 窗口重绘/键盘钩子/运行时字体、损坏 PNG 内存安全等（清单见[调研 48](docs/design/research/48-cpui-0.5.0-upgrade-evaluation.md) §4）。行为变化：字重取整从最近 100 改为最近 10（代码块 350 字重生效）、无障碍矩形裁到滚动视口、程序性滚动隔一帧。
  - 测试适配：`richtext/tests.rs::editor_rect()` 改用 `last_origin` + 排版总高还原几何；`richtext/tests_phase22.rs` 程序滚动后多 settle 一帧；`input_focus_style.rs` 无标签 switch 焦点环改在 track 内扫描；`layout.rs` 两条长大纲滚动改按可见条目编号推进、`translation_table_uses_the_reading_column` 等待五列表头全部落位；`source_editor.rs::typing_keeps_the_caret_inside_the_viewport` 改读新增测试钩子 `Offscreen::source_scroll_offset()`；`w5_table_lightbox.rs::lightbox_opens_zooms_pans_and_closes` 改读新增 `Offscreen::lightbox_view()`（`Lightbox::view()`）。
  - 文档同步：`third_party/cpui/AIMIO-MD-SNAPSHOT.md`（0.5.0 基线、补丁表 12 文件、0.5 行为提示）、`THIRD-PARTY-NOTICES.md`、`AGENTS.md` / `README.md` / `crates/aimio-app/README.md` / `docs/architecture/overview.md` / `standards/02` / `Cargo.toml` 注释、调研 48 状态与更新记录。
  - 门禁：`cargo test --workspace --locked` **1614 passed / 0 failed / 1 ignored**；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --exclude aimio -- -D warnings`（沙盒拦截 `aimio` 二进制包 build.rs 的 rc/reg，与 cpui 无关）、`scripts/check-size`（1 项既有活文档软上限提醒）、`scripts/check-secrets` 通过。
  - 自检图：10 张标准页离屏自检图已重拍至 `tmp/shots/selfcheck`（不入库）并目视正常（empty / document 分栏 / editor 源码 / preview / gallery / gallery+list / home / library-overview / settings / settings-appearance）。遗留：实机走查（浅/暗、125%/150% DPI、代码块 350 字重、中文标点换行、IME、右键菜单、图片/渐变）待所有者确认；`aimio` 二进制包在本机沙盒下 build.rs rc/reg 被拦，clippy/test 建议本地补跑。
- **CI 触发优化（2027-01-02）**：`ci.yml` 去掉 `push main` / `pull_request` 自动触发，改为仅 `workflow_call`（供 Release 调用）与 `workflow_dispatch`（手动）；`release.yml` 新增 `check` job 调用 `ci.yml` 完整门禁，`release` job `needs: check`——发布 tag 时先验证待发布版本，门禁通过才构建安装包并发布。日常改代码/文档 push 不再消耗 GitHub CI 用时。
- **v0.1.6 发布（2027-01-02）**：合并 `phase-30-markdown-dialects` 到 `main`（Phase-30 Markdown 笔记方言与 CJK 定界符 + 启动链路 WikiLink 同步扫描修复 + CI 测试稳定性与命名管道监听修复；完整分节见发布日志 [.github/release-notes/v0.1.6.md](.github/release-notes/v0.1.6.md)）。版本 0.1.5→0.1.6（`Cargo.toml` / `Cargo.lock`）；main CI 绿（run `53263692131`）；[GitHub Release Aimio v0.1.6](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.6) 已发布（Release workflow run `53265001804` 成功，资产 `aimio-0.1.6-setup.exe` 8,884,430 B，digest `sha256:1c67e77717912052df66596a8ec24b680baffecc7172b0990ec08dd3ba86969e`）；本地最终构建 `target\release\aimio.exe` 24,463,872 B（2027-01-02 15:29:43，sha256 `d32b8e2637f43f401c23155b180dbd607367881674a7c67a74e43f41ab642fbb`，版本 0.1.6）→ `dist\aimio-0.1.6-setup.exe` 8,886,175 B（15:29:49，sha256 `89bc15905f6cde258d1083bad6d133fa259c32776d2cd95e6208d21001a2b456`）。
- **Phase-30 M6 总验收与安装版（2027-01-01）**：
  - 阶段报告 `docs/design/specs/phase-30/report.md`：A1~A9 自动验证通过、A10 所有者实机走查（2027-01-01）通过；架构接缝、体量核对、规范复查已记录；UI 走查阅读/编辑 L2 通过。
  - 全量门禁：`cargo test --workspace --locked` **1612 passed / 0 failed / 1 ignored**、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`scripts/check-size`（1 项活文档软上限提醒）、`scripts/check-secrets`、`govern.py verify` 全绿。
  - 安装版重建（版本沿用 0.1.5 不升）：`cargo build --release -p aimio --locked` → `target\release\aimio.exe` 24,463,872 B（2027-01-01 17:21:41，sha256 `88f4fd1263b2c1b429a24ac244993194138fe508381193ad19eabbcc2289a3dd`，exe 版本 0.1.5）→ `ISCC.exe installer\aimio.iss` → `dist\aimio-0.1.5-setup.exe` 8,886,753 B（2027-01-01 17:21:59，sha256 `f646d482118c469de3b83d754efad4eb3c0b8b99c02361b12a40f01cfb19d7f1`）；GitHub Release v0.1.5 资产保持原 CI 构建不变。
  - 已知遗留（backlog）：转义 `\#tag` 标签识别 shortcut、`aimio-platform` 命名管道 CI flaky；分支 `phase-30-markdown-dialects` 未推送/未合并。
- **Phase-30 M5 CJK 括号边界强调重切（2027-01-01）**：
  - 新增 `aimio-markdown::parse::cjk_emphasis`（`dialect.rs::split_dialect` 在方言配对完成后调用 `resplit_cjk_emphasis`）：对标准产出的同型 `Strong`/`Emphasis` 复查源码定界符——标准嵌套（`**（括号边界）**与**[方括号边界]**` 标准为外层 Strong 包内层 `Strong(与)`）按源码定界符交替重配为并列组（两个独立 Strong + 中间普通文本「与」），支持 3 组及以上、组内含 Emphasis 等行内节点与单星斜体；悬空链（`...**[方括号边界]**后文` 标准把外层定界符留成兄弟文本）按「前文本悬空定界符 + 同型强调节点 + 后文本闭合定界符」链同规则重配。
  - 切分条件沿用 A2 `is_cjk_punct` 口径：闭合定界符紧贴 CJK 标点、后跟非空白字符；内容段非空、单行、首尾非空白、不含未配对星号；英文/空格分隔/标准嵌套（`**a **b** c**`）/混合 `*`/`**`/`****` 未配对写法保持标准结果；不改 parse `NodeKind`/document 模型，所有新节点仍可 `Document::slice` 回原文。
  - 测试：新增 `tests/cjk_dialect.rs` 4 条（相邻/三组/前导尾随文本/斜体/组内含格式/标准与 `****` 保持/切片范围一致）；全量工作区测试 **1612 passed / 0 failed / 1 ignored**（M4 基线 1608 + 4，无既有回归）；fmt、clippy `-D warnings`、check-size、check-secrets、govern verify 通过。
- **Phase-30 M4 WikiLink 交互与解析表注入（2027-01-01）**：
  - `aimio-markdown::document::wiki` 新增 `collect_wiki_links(&RichDoc) -> Vec<WikiLinkRef { href, target, anchor }>`（只在普通 `Text` run 内识别，跳过代码/行内对象/HTML/frontmatter，含表格单元格）；`aimio-workspace::links` 新增 `parse_wiki_href`/`is_wiki_href`/`resolve_wiki_href`，`scan` 新增 `collect_files`/`scanned_files` 供工作区文件表（优先复用已扫描树，未扫描时按根扫描）。
  - App `workspace/wiki.rs` 缓存当前文档 WikiLink 解析结果表（键含文档代次/`text.revision()`/解析代次/扫描代次/工作区与文档路径；无工作区时以文档所在目录为解析根），布局前注入 `UiState.wiki`（阅读/译文/编辑同一入口；编辑页首次导入后立即刷新），点击按当前文件表现解析。
  - 点击路由：阅读/译文 `reading_base/action.rs::click_link` 对 `[[...]]` 显式分流（避免 `#`/`:` 误判为 URL scheme）→ `workspace/links.rs::open_wiki_link`：`Document` 阅读页同窗口打开并跳锚点、编辑页 Ctrl+单击 `doc_windows.queue` 新窗口；`Anchor` 同文档跳转；`Missing`/锚点未命中仅 toast（i18n `workspace-wikilink-missing`：`未找到：{ target }` / `Not found: { target }`），不跳转、不新建、不写盘。编辑页 `richtext/hits.rs::open_link_at` 对 WikiLink 走同一入口；TOC 条目 `#slug` 阅读点击滚动、编辑 Ctrl+单击移动光标到标题（Harness 锁定）。
  - 修复既有跨文档锚点打开缺陷：新文档带 `pending_anchor` 时视口回顶（`ViewportRestore::Top`）会清掉跳转目标，且新文档首帧滚动范围未量出会把目标钳到 0；现跳转优先于回顶（`reading_base/shell.rs::clamp_jump_target` 在 `max_offset` 为 0 且目标 > 0 时保留 `jump_row` 下帧再启动），阅读/译文共用。
  - 测试：`aimio-markdown` `document::wiki` 2 条；`aimio-workspace` `links_tests::wiki_href_roundtrip_and_resolution` 1 条；App 阅读/译文 Harness 2 条（`workspace::links::tests::wikilink_*`：解析表缺失态 token、缺失点击不跳转不建文件+toast、跨文档锚点打开滚动、同文档锚点与 TOC 点击滚动）+ 编辑页 Harness 2 条（`richtext::tests_phase30`：Ctrl+单击 WikiLink 新窗口/锚点/缺失 toast、Ctrl+单击 TOC 移动光标）；`aimio-i18n` 文案一致性通过；全量工作区测试、fmt、clippy `-D warnings`、check-size、check-secrets、govern verify 通过。
  - 遗留 shortcut：转义 `\#tag` 在 `RichText` 已去反斜杠，L1/L2 暂无法区分，已登记 roadmap backlog。
- **Phase-30 M3 排版、场景与导出（2027-01-01）**：
  - `note_dialect.rs` 上移为 crate 顶层模块（供 semantic 与文档导出共用）；`document/toc.rs` 提供 `[TOC]` 识别、`doc_toc_entries`（由 `RichDoc` 标题递归生成）与 `doc_toc_signature`（TOC 块缓存键）；`semantic::fill_toc_entries` 在整篇投影与块级/窗口缓存路径填入条目。
  - L2 token：`DocumentColors` 新增 `tag`/`tag_bg`（行内标签前景与圆角底色）与 `wiki_missing`（WikiLink 缺失态前景）；内部链接与 `[TOC]` 条目沿用 `link`。`Typeset` 行内 span 接入标签/缺失态样式。
  - 缺失态注入契约：`UiState.wiki: HashMap<String, WikiLinkStatus>`（键 = `wiki_link_href` 的 `[[target#anchor]]`；默认 `Resolved`），`BlockCacheKey.wiki` 与窗口键 `ui_signature` 含解析表签名；WikiLink 走既有链接通道（`Item::Link`/`HitRegion::Link` url=`[[target#anchor]]`）。
  - L3：`LayoutFamily::TableOfContents { entries }` 改排大纲列表块（缩进 `level - 1`、条目链接 `#slug`，无标题空块零高；`BlockCacheKey.toc`/`EstimateKey.toc` 含大纲签名）；嵌入图宽验证（`![[ok.png|120]]` → 120×60）。M1 段落占位移除。
  - 标记显隐：`inline_markup` 增加方言 `markup` 开闭标记，Shown/reveal 时按显示文字两侧合成原语法（`[[target#anchor|`/`]]` 等），Hidden 仍只显别名/目标。
  - 导出：新增 `document/export_dialect.rs`（由 `export_text.rs` 调用），可读文本展开 WikiLink/嵌入/`[TOC]` 条目；HTML 输出 `<a class="wikilink" href>`、`<img src alt width>`、`<span class="tag">`、`<nav class="toc">` 列表；Markdown 往返保留原文。
  - 测试：`phase30_dialect.rs` 新增 5 条（13 条全过）+ `m3_image_pipeline.rs` 嵌入图宽 1 条；全量工作区测试、fmt、clippy `-D warnings`、check-size、check-secrets、govern verify 通过。
- **Phase-30 M2 工作区解析（2027-01-01）**：
  - `aimio-workspace::links` 新增 `WikiTarget { Anchor | Document | Missing }`、`resolve_wiki_link`（按名/相对路径/同文档锚点；省略 `.md`/`.markdown` 自动补全；精确→ASCII 忽略大小写；同目录优先→工作区相对路径字典序第一）、`resolve_wiki_image`（仅图片嵌入目标）；盘符/UNC/绝对路径拒绝 + canonicalize 前缀校验 + 词法规范化（`..` 仅允许在工作区根内）。
  - `heading_slugs` 下沉 `aimio-markdown::parse::outline`（`aimio_workspace` 重导出保持 API）；新增 `TocEntry { depth, text, slug }` 与 `toc_entries`（`[TOC]` 块渲染用，M3 接入）。
  - 测试：`links_tests.rs` 新增 3 条（按名/相对/锚点/缺失/同名确定性/大小写、越界与绝对路径拒绝、图片嵌入解析与拒绝）；`parse::outline` 新增 1 条；fmt、clippy `-D warnings`、workspace check 通过。
- **Phase-30 M1 笔记方言 L1 语义归一（2027-01-01）**：
  - 新增 `semantic/inline_dialect.rs`：在普通 `Text` 原子中切出 WikiLink（`[[doc]]`/`[[doc|alias]]`/`[[doc#anchor]]`/`[[#anchor]]`）、Obsidian 图片嵌入（`![[pic.png]]`/`![[pic.png|300]]`，仅图片扩展名且宽度为纯数字）、行内标签（`#tag`/`#a/b`/`#2026-Q4`，`TextStyle.tag` 样式位）；非图片嵌入/非法参数整段保留字面。
  - L1 新 `InlineNode::WikiLink{target,alias,anchor}` 与 `wiki_link_label` 显示文字派生（`InlineSource::Text` 映射回模型偏移）；嵌入归一到既有 `Image`（`ImageSizing::Px`）；`[TOC]` 独占纯文本段落归一为 `BlockFamily::TableOfContents` / `LayoutFamily::TableOfContents`（M1 暂按段落排版，M3 换大纲列表块）。
  - 排版展平/表格宽度/纯文本补齐新节点；`query::marker_reveal_ranges` 返回方言整段源区间（`semantic::inline_dialect::marker_ranges`）；新增 `tests/phase30_dialect.rs` 8 条；`cargo test -p aimio-markdown --locked`、fmt、clippy `-D warnings` 通过。
  - 已知限制（shortcut）：转义 `\#` 在 RichText 文本中已去反斜杠，L1 暂无法区分转义标签，M4 接源映射时按源字节修正。
- **v0.1.5 发布（2027-01-01）**：合并 `phase-29-unified-source-truth` 到 `main`（Phase-29 源码单一真源与统一编辑坐标 + Q-252 审计 47 修复；完整分节见发布日志 [.github/release-notes/v0.1.5.md](.github/release-notes/v0.1.5.md)）。版本 0.1.4→0.1.5（`Cargo.toml` / `Cargo.lock`；exe FileVersion/ProductVersion 0.1.5，`target\release\aimio.exe` 24,346,112 B，13:58:54）；本地门禁全绿（fmt / clippy `-D warnings` / 全量 **1578 passed / 0 failed / 1 ignored** / check-size / check-secrets）；本地安装版 `dist\aimio-0.1.5-setup.exe` 8,850,397 B（2027-01-01 13:59:23，`sha256:c70bf18650c77d01a631aa1bcee9da36aecbc796b870510b8d8ac03704443553`）。GitHub Release [Aimio v0.1.5](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.5)（正式版，body 为手写发布日志）资产 `aimio-0.1.5-setup.exe` 8,847,314 B，digest `sha256:ea9bdea042c4b1d8f28e1362e55418338f054f70cad46d4447fc5515d81f053b`；Release workflow `53097852316` 成功（runner 队列已恢复）。main CI `53097830045` 首次 test 阶段 `aimio-platform` 命名管道测试 `a_path_sent_over_the_pipe_reaches_the_listener_and_survives_empty_connections` 在 CI runner 上 `recv_timeout(2s)` 超时（本地全量通过，非本轮引入），已 rerun 成功（`53097830045` 重跑 success、`53099813637` 成功）；判定为既有 `aimio-platform` 测试在 CI runner 上 `recv_timeout(2s)` 偶发超时（Flaky），登记 backlog。
- **Q-252 修复审计 47 全部 14 条发现（5 Must / 6 Should / 3 Nice，2027-01-01，所有者验收通过；安装版已重建）**：
  - Must：分栏左栏源码编辑器持焦时右栏阅读覆盖层不再处理 Ctrl+A/Ctrl+C（`render_document` 传 `accept_keys`，复制保留原始 Markdown）；删除/替换最后一个可编辑段落只剩不可编辑块时补空段落编辑锚点（不再落 block id 0 导致键入失败）；代码块首/末围栏行被触碰时增量重解析回退整篇（删除闭合围栏与全量一致）；跨块选区经过 HTML/图片/公式等源码型块时按整篇源字节选区替换；`EditPlanner::apply` 用事务源补丁收缩最小 `TextEdit` + 局部增量更新 `SourceMap`（不再整篇 `refresh` 与 `diff_bounds`；2000 块文档每键约 108ms → release 4.3ms）。
  - Should：`typeset_flow` 展开缓存断言改为按块失效（miss 1 / hit 1）；`SourceMap` 反斜杠转义优先匹配（`a\\b` 逐字节往返正确）、代码块内容与语言名同名时从内容区起映射；`SourceMap` 索引化（构建 `(block,cell)` 与按顶层块索引，导入 O(N²)→近线性：2000/4000 块 release 38.6/92.1ms），`xtask bench` 增 import/查询/键入基准；后台整篇解析落地经 `adopt_fresh` 保留旧块 id（展开目标不再跳块）；批量源码替换/多行缩进按累计 delta 平移固定标记。
  - Nice：删除死文件 `planner/{session,store}.rs`（804 行）；删除 `aimio-editor::model` 旧 `EditorState` 历史/选区/替换接口（`Cursor`/`EditGroup`/`apply`/`undo`/`redo`/`indent`/`outdent` 等，`EditorState` 只留视图状态/高亮/布局缓存）；`retain_expanded_block` 去重收口到 `App::retain_expanded_block`；`source_map.rs` 查询拆到 `source_map/query.rs` 守体量。
  - 测试：新增/更新 source_map 转义与代码围栏映射往返、reparse 围栏对拍与 `adopt_fresh`、长文档键入耗时、分栏复制/源码编辑展开块身份保持、跨块选区到 HTML 替换与退格、批量 pin 平移、`typeset_flow` 断言；全量 workspace 测试、fmt、clippy `-D warnings`、check-size、check-secrets 通过。
  - 验收与安装版（2027-01-01）：所有者验收通过；`cargo build --release -p aimio --locked`（4m10s，`target\release\aimio.exe` 24,344,576 B，13:28:25，版本 0.1.4 不升）→ `ISCC.exe installer\aimio.iss`（4.344s）→ `dist\aimio-0.1.4-setup.exe` 8,852,168 B（2027-01-01 13:28:35，sha256 `852d4a9cafa4efec13b82f74c8aef55a7c9fd16948e3eaff2dd5111d60d58f3d`）。
- **Phase-29 取消不可编辑对象单击选中环（2027-01-01，所有者要求）**：
  - 删除编辑页不可编辑块/对象单击选中态：移除 `RichEditorState.selected_block`、`richtext/overlay.rs::paint_selected_ring` 及 `render.rs` 绘制，单击不可编辑区域不再画整块 1px `accent` 圆角焦点环（媒体/代码已有自身悬停蓝色焦点环，避免错位重叠两层不同口径的环）；单击不可编辑对象无附加动作/视觉变化，双击展开统一源码卡不受影响。
  - 守卫：app `structure_guard::phase29_unified_selection_and_display_guards` 禁词新增 `selected_block`/`paint_selected_ring`；测试 `richtext::tests_phase29::clicking_non_editable_block_draws_no_ring_and_double_click_expands` 断言单击不可编辑对象像素不变、双击仍展开。
  - 安装版（2027-01-01）：重建 `dist/aimio-0.1.4-setup.exe` 8,842,034 B（2027-01-01 02:30:36，sha256 `a071ac4cc8db9d61371e9f1515d7a1d65c999f036928920cbb1e7b8c64328e26`）与 `target/release/aimio.exe` 24,313,856 B（02:30:31），版本 0.1.4 不升；**所有者 2027-01-01 验收通过**。
- **Phase-29 M4 验收后修复：双击展开只向下展开不跳 + 展开/收叠动效（2027-01-01，所有者要求）**：
  - 视口稳定：双击展开/收叠、源码按钮切换与 Esc 收起源码卡时锁定当前视口锚点并清 `follow`（`richtext/blocks.rs::keep_source_viewport`），不再把画面滚到源码卡起点；源码卡只在块下方增高/收叠，展开块及其上方内容静止、下方内容按新高度下移/上收。
  - 展开/收叠动效：统一走 `ui::motion::fold`（≈0.2s，`reduce_motion` 直达终态）；每块动画进度经 `BlockUiState.source_fold: Option<u16>`（0..=1000）进入排版缓存键，`source_box`/`media_card::layout_source_card` 按进度裁卡高与可见文本（动画帧不产 `SourceCardMap`/文本行/命中，头部按钮仅在卡高足够时出现）；`SourceDisplay.expanded` 仍是唯一展开态；编辑页与阅读页各自由每块键驱动收叠动画（旧块留在活跃集播完收起，进度归零移除；首见目标键先 `motion::snap(…, 0.0)` 播放入场）。
  - 缓存收敛：块级缓存键按块记录展开布尔（`BlockCacheKey.expanded`/`EstimateKey.expanded`），跨块 `view_hash` 不再哈希 `SourceDisplay.expanded`，展开/收起只重排该块、不使其它块与估算失效。
  - 守卫与测试：app `phase29_unified_selection_and_display_guards` 断言源码卡 fold 进度接线与视口锚点保护；markdown `phase29_guard` 断言 `BlockUiState.source_fold` 存在且源码卡布局读它；新增 `richtext::tests_phase29::{source_card_expand_and_collapse_animate_without_scrolling_viewport, double_click_expand_near_viewport_bottom_keeps_upper_content_still}`、`reading_base::tests_source::base_media_source_toggle_expands_with_fold_animation`、`audit36_markdown::source_card_fold_frames_clip_height_and_only_invalidate_expanded_block`；全量 workspace 测试、fmt、clippy `-D warnings`、check-size、check-secrets 通过。
  - 安装版（2027-01-01）：重建 `dist/aimio-0.1.4-setup.exe` 8,842,676 B（2027-01-01 02:17:10，sha256 `d266a20b84d4372e269e1b1e08497e2cdddd150c5e9e9f1691c300485114895e`）与 `target/release/aimio.exe` 24,314,880 B（02:17:05），版本 0.1.4 不升。
- **Phase-29 M4 分栏右栏选区同步、守卫与收尾（2027-01-01）**：
  - 阅读页/分栏右栏读写唯一规范选区 `TextDoc.selection`：`panes::reading_body` 以 `app.text.selection()` 为输入传给 `render_document`，帧末变化时写回 `TextDoc` 并镜像派生规划器选区；分栏右栏点击/拖选/双击/三击/Ctrl+A 后置 `source_editor.refocus=true` + `follow=true`，焦点归左栏源码编辑器并把光标行滚入视口（reveal），左栏移动光标右栏高亮每帧读取同一选区跟随。
  - 非解锁编辑页（源码页/分栏/锁定阅读）帧首由 `TextDoc.selection` 同步 `EditPlanner.selection` 副本；解锁编辑页内仍由 `handle_input`/`with_editor` 维护两份选区，帧首不覆盖页内对象/浮层选区。
  - 守卫：app `structure_guard::phase29_unified_selection_and_display_guards`（`ReadingBase` 禁持选区字段、阅读页唯一选区与分栏 reveal 接线、禁旧源码展开/块公式浮层状态 `source_open/source_fading/source_media/source_reveal/source_target:/expanded_blocks/MathTarget::Block`、禁 app 自建 `TextDoc`/`EditorState`、禁源码视图 `chars().count()` 估算宽度）；markdown `phase29_guard` 补 `SourceDisplay.expanded: Option<BlockId>` 单开与 `MarkerTransient` 断言。
  - 只读预览（锁定阅读页/分栏右栏）P3 定稿：只画选区高亮，不画折叠光标标记（所有者验收后明确取消折叠光标；`reading_base/selection.rs` 仅承载选区高亮，`overlay.rs` 拆分控 600 行；`selection.is_empty()` 时不绘制覆盖层）。
  - 测试：`split_source_sync_tests::split_right_preview_selection_syncs_to_left_source_editor`（右栏点击/拖选写会话选区、焦点回左栏、`follow` 消费、左栏移动后右栏同段落区域像素随选区高亮变化）；`reading_base::tests::base_selection_copy_and_double_click_work` 增断言阅读选区即 `TextDoc.selection`；全量 workspace 测试、fmt、clippy `-D warnings`、check-size、check-secrets、xtask 测试通过。
  - 验收与安装版（2027-01-01）：所有者验收通过（M4 主体；随后要求取消折叠光标）；重建 `dist/aimio-0.1.4-setup.exe` 8,839,748 B（2027-01-01 01:50:40，sha256 `f4338ff857141030abe10616c7478a16399da2c034bf50685c7b437a9697ef74`）与 `target/release/aimio.exe` 24,307,200 B（01:50:34），版本 0.1.4 不升。
- **Phase-29 M3-3 删除旧 `RichEditor` 接口、markdown 测试迁规划器口径（2027-01-01）**：
  - `document/history` 重命名为 `document/planner`，`RichEditor` 改为纯规划器 `EditPlanner`（派生 `RichDoc` + 选区 + 待定样式 + 待提交 `TextEdit` 队列）：删除 `History`/`store`/`session` 与 `from_source`/`reload`/`export`/`undo`/`redo`/`edit_source_block`/`release_editing_session`；新构造 `EditPlanner::new(doc)` / `EditPlanner::from_markdown(source)` 与只读 `source()`；`document::mod` 只导出 `EditPlanner`。
  - 全仓类型与构造入口统一为 `EditPlanner`；app `release_document_page` 改为清待定样式并把选区回到文首（等价旧会话回收），不再依赖被删方法。
  - markdown 集成测试迁到规划器 + `TextEdit` 口径：`editor.export()` 改 `source()`；源码块编辑测试经 `tests/common::PlannerSourceBlockExt::apply_source_block` 调用纯规划函数 `set_source_block` + `EditPlanner::apply`；撤销/重做与历史断言从 markdown 测试迁出（合并/撤销重做/IME 不合并/100 步上限由 `aimio-editor::text_doc_tests` 覆盖），单步命令改断言 `take_pending_edits()` 数量与 `EditKind`，依赖撤销恢复的前置状态改为重建规划器。
  - 守卫：新增 `crates/aimio-markdown/tests/phase29_guard.rs`（禁旧 `RichEditor`/`History`/历史与源码块事务接口回潮）；app 结构守卫更新为禁止 `EditPlanner::from_source`/`edit_source_block`/`.history.`/`editor.export/undo/redo`。
  - 测试：`text_doc_tests::ime_commits_are_never_merged_and_history_caps_at_limit`；全量 workspace 测试、fmt、clippy `-D warnings`、check-size、check-secrets 通过。
- **Phase-29 M3-2 正文编辑接 `TextDoc`、删第二副本（2027-01-01）**：
  - `TextEdit`/`diff_bounds` 归 `aimio-markdown::document`（`document/text_edit.rs`，`aimio-editor` 重导出）；`RichEditor` 改作派生规划器（`RichEditor::planner`/`planner_from_source` + `take_pending_edits()`）：每次 `apply` 产出最小 `TextEdit` 入队，正文编辑统一经 app `commit_editor_edits` 写入唯一真源 `TextDoc`。
  - 删除 `App.editor` 字符串副本与 `sync_rich_to_app` 导出回写路径（全量读取改 `app.text.text()`）；`ensure_rich_session` 更名 `ensure_derived_doc`（仅从 `TextDoc` 导入派生文档）；正文撤销/重做（快捷键与右键菜单）统一走 `TextDoc::undo/redo` + `history_step`（平移固定标记 + 增量重解析重建派生文档）；`RichEditor` 规划器实例关闭自身历史记录。
  - `TextDoc` 撤销步改为顺序补丁层：一次撤销步可含多次提交，保持连续键入合并、行内辅助/配对同组、块规则独立步，undo/redo 后断组；`adopt_doc` 清空待提交 `TextEdit` 队列。
  - 光标移动/点击/拖选后同步 `TextDoc` 选区以断开连续键入分组。
  - 测试：`text_doc_tests::{typing_after_undo_or_redo_starts_new_step, typing_merges_non_append_rules_into_one_step}`；app 结构守卫 `structure_guard::unified_source_truth_has_no_second_editor_copy`；全量 workspace 测试、fmt、clippy `-D warnings`、check-size、check-secrets 通过。
- **Phase-29 M3-1 增量重解析（2026-12-31）**：
  - 新增 `document::{ReparsePlan, plan_reparse, reparse_blocks}`：段落/标题/代码块内纯文本编辑只重解析受影响顶层块（局部 `import` 单块 + `reparse_blocks` 校验单块覆盖全文且同块类/同语言/标题级别），随后平移到编辑点之后块的 `source` 与 `SourceMap`；段落/标题增删换行、跨块、不可局部块类或校验失败自动回退整篇。
  - `source_map/splice.rs`：`splice_incremental`（移除旧块叶 + 后续块叶偏移平移 + 局部新叶按 id 映射并入）、`remap_ids`（整篇路径按 fresh→final 块 id 重映射）、`complete_empty_leaves`（空段落锚点补叶）。
  - 整篇路径 `reparse_preserving_ids` 改为单次 `import` + `reassign`（旧块继承 id、新增块分配新 id、记录 fresh→final id 映射）直接用 fresh 的 `SourceMap` 重映射，删除二次整篇解析（原 `refresh` 双解析）；`RichDoc::new(next_id)` 语义不变。
  - App 源码卡提交/撤销重做/IME 预编辑临时文档改走 `diff_bounds` → `plan_reparse` → `reparse_blocks`（`richtext/input_source.rs`、`richtext/overlay.rs`）；结构守卫同步改为检查 `plan_reparse`/`reparse_blocks`。
  - 测试：`crates/aimio-markdown/tests/phase29_reparse.rs`（段落局部重解析+后续块偏移、结构敏感回退、代码块插行、300 步随机编辑与整篇重解析对拍结构/`SourceMap` 一致）；全量 workspace 测试通过。
  - 安装版：所有者验收 M2 通过；按验收态提交 `d89e0e4` 在独立 worktree 构建 `dist/aimio-0.1.4-setup.exe`（版本 0.1.4 未升）。
- **Phase-29 M2 收尾：不可编辑对象选中态与右键固定标记（2026-12-31，所有者定样式/手势）**：
  - 不可编辑对象单击选中态：编辑页单击不可编辑块/对象（图片、公式/Mermaid 渲染体、HTML/frontmatter 等）仅设置 `RichEditorState.selected_block`，覆盖层绘制整块 1px `accent` 像素对齐圆角发丝焦点环（与媒体/代码悬停环同口径，圆角取 `TYPOGRAPHY.code.radius`，不改布局/不触发重排）；点击可编辑区、源码卡、键入/导航或双击展开源码卡时清除；源码卡 Esc/收起同步清除。点击可编辑区的落光标路径不变。
  - 手动固定/取消标记入口：编辑页渲染区可编辑文字处右键菜单新增「固定显示标记 / 取消固定标记」（`richtext-marker-pin`/`richtext-marker-unpin`，中英）；打开菜单时记录 `query::marker_reveal_ranges` 候选区间（`RichEditorState.menu_pin`），点击按 `SourceDisplay::{has_pin_for, pin_reveal_ranges, unpin_reveal_ranges}` 固定或取消；不可编辑对象/空白处不显示该项；预览与编辑共用 `SourceDisplay.marker_pins`。
  - 纯逻辑归核心：`SourceDisplay` 新增 `has_pin_for`/`pin_reveal_ranges`/`unpin_reveal_ranges`（区间相交/端点相接判定、去重、空区间忽略）。
  - 重构（守 600 行）：`PreeditState`/`preedit_state` 自 `richtext/render.rs` 移入 `richtext/overlay.rs`（`overlay::paint_selected_ring` 一并入覆盖层）；`context_menu::render`/`open_context` 透传 `CpuiText` 以定位右键可编辑位置。
  - 测试：`richtext::tests_phase29::{clicking_non_editable_block_selects_it_and_double_click_expands, context_menu_pins_and_unpins_markers}`；`typeset::display::tests::marker_pins_toggle_and_match_by_overlap`。
- **Phase-29 M2 收尾：源码卡 IME 预编辑、撤销重做 pin 平移与上下标标记（2026-12-31）**：
  - 源码卡焦点下 IME 预编辑文本插入临时源文本并经 `reparse_preserving_ids` 重建临时派生文档（块 id 与展开态保持）交给基座排版占位，覆盖层在源码卡画预编辑下划线；预编辑不写 `TextDoc` 不入撤销，提交后按原路径写入。
  - `diff_bounds` 自 app 迁入 `aimio-editor::text_doc`（公开为 `aimio_editor::diff_bounds`）；`App::shift_pins_after` 在 `TextDoc::undo/redo` 后用前后最小差异平移 `SourceDisplay.marker_pins`，源码页 `EditorCommand::Undo/Redo` 与源码卡 `input_source::undo/redo` 均接上。
  - typeset 行内合成标记补齐 `sub`/`sup`（`~`/`^`），由 `marker_reveal_ranges` 源区间 reveal 与 `marker_pins` 同口径驱动（`RevealFlags`/`RunState` 增 `sub`/`sup`）。
  - 测试：`phase29_markers::sub_and_sup_markers_reveal_by_source_range`；`richtext::tests_phase29`（源码卡双击选词/三击选块、源码卡 IME 预编辑只进排版不改文档、源码卡撤销重做平移 pin）；`editor::commands::tests::undo_and_redo_shift_marker_pins`；`text_doc_tests::diff_bounds_finds_minimal_utf8_replacement`。
- **Phase-29 M2 过渡源码展开状态清理（2026-12-31）**：
  - 删除编辑页 `RichEditorState.source_open`/`source_fading`/`source_media`、`ReadingBase.source_target`、`UiState`/`BlockUiState.source_reveal`/`source_media` 与 `source_open_block`/`source_open_media` 辅助：统一源码卡展开只认 `SourceDisplay.expanded`，阅读页与编辑页同源，不再保留旧目标槽与渐退/展开量化进度（同帧切换/收起，源码卡按完整高度排版）。
  - 源码卡 `source_active` 焦点环由展开块 + 活动源码焦点直接判定；`media_card::layout_source_card` 去掉 `reveal` 参数与裁剪逻辑。
  - 测试夹具 `display_for_ui` 只做 `frontmatter_open` 兼容，旧 `source_reveal` 用例迁移到显式 `SourceDisplay`；删除越界 `source_media` 过渡回归测试。
- **Phase-29 规划立项（2026-12-31，方案/设计稿/ADR-0026 定稿，分支 `phase-29-unified-source-truth`）**：确立源码文本单一真源（`TextDoc`）、源字节统一坐标、唯一文本编辑内核与共享显示状态；所见即所得编辑页统一手势（单击可编辑区落光标、不可编辑区仅选中、双击任意块在下方展开本块源码且单开、源码块外单击收叠、Ctrl+单击链接、公式/Mermaid 浮层统一并入、行号取源码页真实行号、设置页 `editor_expand_kinds` 块类开关）。文档：[方案](docs/design/plans/phase-29-unified-source-truth.md) / [设计稿 00](docs/design/specs/phase-29/00-unified-source-truth.md) / [ADR-0026](docs/design/adr/ADR-0026-source-text-single-truth.md) / [调研 46](docs/design/research/46-winc-unified-editor-refactor-evaluation.md)。代码尚未开工（待 M1）。
- **Phase-29 M2：统一块级源码卡收拢与源码卡直写 `TextDoc`（2026-12-31，提交 `3794b64`）**：
  - 全部顶层块（含媒体/HTML/Mermaid/公式/frontmatter）共用块下方唯一一张统一源码卡（`LaidBlock.source_card: SourceCardMap` 记卡正文 `text_range` ↔ 整篇源字节 `source_range`）；删除独立 `<img>` 标签源卡、Mermaid 卡内源码区、`layout_block_source_chrome`；`MediaSourceToggle` 一律块级目标（payload 空），媒体槽只保留缩放按钮。
  - `query::source_card_hit`/`source_card_caret_rect`/`source_card_selection_rects`/`in_source_card` 统一源码卡命中与矩形；源码卡只认 `source_card` 行、模型 `hit_editable_pos` 排除源码卡区域。
  - `aimio-editor::source_box` 改为块源区间内选区钳制的 `TextEdit` 构造器；删除旧 `SourceContext`/`source_context` parse 式 API 与 App 源码卡 `edit_source_block` 调用路径。
  - 编辑页新增源码卡焦点态（`source_focus`）：点击/拖选/双击选词/IME/退格/删除/Enter/Tab/撤销重做/Home·End/复制剪切粘贴均直接 `TextDoc::apply(TextEdit)`，再经 `document::reparse_preserving_ids` + `RichEditor::adopt_doc` 重建派生 `RichDoc` 并保留顶层/子块身份，保持展开态与光标；Esc 收起并把模型光标移出块；HTML 表格单元格原地编辑也改走 `TextDoc`。
  - 测试：`phase29_block_source` 全块类映射与块身份保持；`richtext::tests_phase29` Mermaid/公式统一卡编辑+撤销；Phase-22 旧专用源码卡测试按统一卡口径迁移；全量 workspace 测试、fmt、clippy `-D warnings`、check-size、check-secrets 通过。
- **Phase-29 M2 手势总表冲突清理（2026-12-31）**：
  - 渲染区双击统一走 `double_click_expand_target`（含可编辑文本块），删除渲染区双击/三击选词选块回退；源码卡内双击选词/三击选块保留。
  - 单击行内/块级公式渲染体不再弹公式浮层；删除块公式专用浮层（`MathTarget::Block`、`open_block`、`block_math_at` 等），`inline_edit.rs` 只保留行内公式锚定浮层（右键「编辑公式」或对象选区 Enter 打开）；块公式编辑走统一源码卡。
  - 删除 `open_media_source_if_folded`（键盘进入媒体块不再自动展开源码卡）；进入折叠代码块仍自动展开。
  - 删除 `richtext-block-math-label` 文案；旧测试迁移为统一卡/Enter 浮层口径，测试中重放同点单击改为 `Harness::advance` 超过双击阈值。
- **Phase-29 M2 语法标记显隐区间化（2026-12-31）**：
  - 新增 `query::marker_reveal_ranges`（光标接触的行内样式/链接/行内代码与标题 `# `、引用 `>`、列表/任务标记、代码围栏首行的整篇源区间）与 `SourceMap::to_source_range`（显示区间→源码区间，不跨闭标记）。
  - typeset 统一由 `SourceDisplay.marker_pins` + `MarkerTransient.reveal_ranges` 驱动行内标记与块级前缀显隐（`MarkVisibility::Shown` 仍全显）；预览 `Hidden` 同样显示固定 pin；删除 `BlockUiState.caret`，编辑页按显示选区生成瞬态 reveal；`SourceDisplay.shift_edits` 接到正文同步/源码页/源码卡编辑。
  - 测试：新增 `phase29_markers`（reveal 覆盖、preview pin 与 edit reveal 同文本/同高度/tops、无关 pin 不显）；`m1a_show_markup` 改由 `marker_reveal_ranges` 驱动。
- **Q-251 文件夹卡片盖板透明渐变修复（2026-12-31 所有者实机验收通过，安装版已重建）**：文件夹卡绘制拆两层——底层（灰盖 + 纸堆）→ 缩略内容 → 上层（口袋 + 高光 + 名称计数），半透明口袋重新盖在内容之上；前纸缩略区不再裁到口袋上缘，缩略延伸到口袋下方透出；暗色玻璃基色按原版口径取独立 `#2C2C2E`（亮色仍 `theme.surface`），修掉同色叠同色导致的盖板呈实色（暗色尤甚）。规格同步 [gallery-cards.md](docs/design/ui/gallery-cards.md) §2.3 / §3.3 / §11；新增单测锁缩略区跨过口袋上缘。
- **v0.1.4 发布（2026-12-31）**：自 v0.1.3 以来累计交付（Q-239 审计 43 全部发现、Q-240/Q-241 Markdown 语法覆盖、Q-242 双栏源码→预览同步、Q-243/Q-244 宫格缩略统一管线、Q-245 预览图片交互与查看器右键菜单、Q-247~Q-250 审计 45 全部 44 条发现；完整分节见发布日志 [.github/release-notes/v0.1.4.md](.github/release-notes/v0.1.4.md)）。版本 0.1.3→0.1.4（`Cargo.toml` / `Cargo.lock`；exe FileVersion/ProductVersion 0.1.4）；本地门禁全绿（fmt / clippy `-D warnings` / 全量 **1510 passed / 0 failed / 1 ignored** / check-size / check-secrets）；本地安装版 `dist\aimio-0.1.4-setup.exe` 8,792,349 B（`sha256:c70f0126f38a7db1a12720e9be5505fa88ac57c7727530a4c5a5e5f33aceee4a`）。[GitHub Release Aimio v0.1.4](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.4)（正式版，body 为手写发布日志）资产 `aimio-0.1.4-setup.exe` 8,792,349 B，digest `sha256:c70f0126…ee4a`。**远端 CI 与 Release workflow 均停在 queued**（GitHub-hosted runner 未分配；对照旧成功运行 rerun 也 queued，非工作流内容问题），Release 经 `gh release create` 手动创建；期间修复工作流两处：`Swatinem/rust-cache` 由 annotated tag 对象 SHA 改为 v2.9.3 解引用 commit SHA（`d1527c8f…`）、发布步骤幂等化（已存在 release 时 `upload --clobber` + `edit` 标题/说明）。推送经本机代理 7897。
- **Q-245 预览页图片交互、放大查看器升级与预览右键菜单（2026-12-30 所有者实机验收通过，安装版已重建）**：
  - **预览悬停与点击**：预览页图片槽也登记媒体悬停（`UiState.media_hover` 由上一帧排版几何瞬时计算），图片上出现 1px `accent` 焦点环 + 右上 16px 放大按钮；预览主画布在 `paint_ops` 之后叠加共享 `preview::media_chrome`；普通图仅双击打开查看器（单击不动作；2026-12-30 所有者复核修订），链接图左键/双击打开链接（`click_link` 语义），悬停放大按钮与右键「放大查看」仍可放大。
  - **查看器升级**（`preview/lightbox/` 拆为 `mod`/`render`/`toolbar`/`gallery`/`tests`）：改用顶层 `ui.overlay(Place::Fill)`（屏蔽正文滚轮/点击，滚轮穿透根因修复；`w5_table_lightbox` 改为真实滚动偏移断言）；缩放统一绝对比例 10%~800%（复用 `media::image::viewer` 几何，删除旧 1x~3x 双乘）；图集（文档顺序、循环翻页、`‹ 1/n ›`、键盘 ←/→、切页后台加载本地/data/远程并复用解码/缓存管线、加载中/失败占位）；顶部 `文件名 · alt` / `Mermaid · label` 胶囊（过长省略+完整 tooltip）；顶部胶囊/底部工具条/旋转面板改用深色玻璃底（`tokens::lightbox_panel` 68% 黑 + 1px 浅边，图片放大到 800% 铺满时仍压在图片之上且文字可读）；底部工具条（翻页/缩放/旋转翻转/打开源文件/关闭，禁用置灰 + tooltip）；Mermaid 查看器白底圆角+12px 留白；关闭按钮移入工具条最右，Esc/遮罩/工具条关闭（双击打开的遮挡第二击不误关）。
  - **旋转与翻转**：核心新增 `media::image::viewer::Orientation` 与 `media::image::transform::transform_rgba`（90°/180°/270°、水平/垂直翻转纯函数 + 单测）；查看器按需变换并缓存，仅静态位图可用，GIF/图表禁用，重构尺寸/缩放/平移收界；快捷键 `R`。
  - **预览右键菜单**（`reading_base/context_menu.rs`，复用 `ui::menu_system::context`）：空白=全选；选区=复制/复制为纯文本/全选；图片=放大查看、打开链接（仅链接图）、复制图片（后台 PNG 编码写系统剪贴板 `Ui::copy_image` + `ClipboardImage::from_png`，失败/成功 toast）、复制更多▸（复制相对路径/绝对路径/Markdown）、另存为…（系统保存对话框：本地源复制原字节、远程/data 编码 PNG）、在文件夹中显示、用默认应用打开；不可用置灰；`Ctrl+A` 与菜单全选改为全文全选（核心 `query::document_range_hit`，覆盖已排块）。
  - **后端归属**：核心新增 `semantic::gallery`（`ImageGalleryItem` 图集收集/匹配，与排版同源覆盖块图/行内/链接图/HTML/表格）、`document::image_markdown`、`media::image::encode`（直接依赖 `png`，已在 Cargo.lock）、`query::document_range_hit`；`aimio-workspace::image_menu` 产出菜单数据（相对/绝对路径、默认另存名、复制 Markdown 文本，纯计算 + 单测）；`Item::Image`/`HitPayload::ImageLightbox` 携带 url/raw_alt/title/link。
  - **测试**：新增 `tests/q245_preview_image.rs`（6 条：悬停按钮/图集/顶部/键盘、缩放边界+旋转+打开源文件、图片右键复制/另存、空白·选区菜单与 Ctrl+A 全文、链接图点击与右键菜单、Mermaid 白底+禁用旋转）与核心/工作区单测；`w5_table_lightbox` 更新关闭按钮/缩放口径与滚轮隔离真偏移回归；本地门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、全量 `cargo test --workspace --no-fail-fast` **1467 passed / 0 failed / 1 ignored**、`scripts/check-size`、`scripts/check-secrets` 均通过（实现 `35584ba` + 复核修订 `c3ee50f`：普通图仅双击放大、查看器胶囊/工具条深色玻璃底）；2026-12-30 所有者实机验收通过，安装版已重建 `dist\aimio-0.1.3-setup.exe` 8,652,798 B（2026-12-30 21:38:59，FileVersion/ProductVersion 0.1.3 未升）；详见 `.agents/CONTEXT.md`。
- **v0.1.3 发布（2026-12-30）**：自 v0.1.2 以来累计交付整合发布（正式版）：侧栏与工作区导航改造（Q-231 资料库/详情文件树、Q-232 左上导航按钮组与页面历史、Q-233 工作区彩色标识与切换下拉、Q-234 详情首行胶囊与工具区）、Q-235 图标体系统一第一步、Q-236 顶栏与侧栏视觉微调、Q-237 侧栏滚动容器化与树区留白 8px、Q-238 预览 / 编辑体验修复批次（仅译文列表回填、超宽表右边线、代码块标题栏间距、预览仅隐藏表格复制、公式统一浮层+多行输入+面板自适应+按钮右下角）、译文缓存写失败弹窗与原子写重试；workspace 版本 0.1.2→0.1.3（`Cargo.toml` / `Cargo.lock` / exe 版本资源 0.1.3）；发布日志 [.github/release-notes/v0.1.3.md](.github/release-notes/v0.1.3.md)（新增/修复/优化分节）。本地门禁全绿（fmt / clippy / 全量 **1412 passed / 0 failed / 1 ignored** / check-size / check-secrets）；本地安装版重建 `dist\aimio-0.1.3-setup.exe` 8,535,430 B（2026-12-30 01:25，FileVersion/ProductVersion 0.1.3）。main CI `52574671792` 全绿；tag `v0.1.3`（`17c3974`）触发 Release run `52574699295` 成功（8m36s）：[Aimio v0.1.3](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.3)（正式版，非 prerelease，body 为手写发布日志），资产 `aimio-0.1.3-setup.exe` 8,530,248 B，digest `sha256:c93151016e0e49ae08026ea2b7f055bb238292462527bb563ac22f0cf318bf1c`。推送经本机代理 7897（HTTPS remote）。
- **Q-237 侧栏滚动容器化与树区头部留白（所有者点名两条；2026-12-29 所有者实机验收通过，安装版已重建）**：
  - **滚动容器化**：「资料库」分组头与工作区详情页根行（胶囊首行）不再随列表滚动——超长工作区列表 / 文件树滚动时固定区不动，滚动只发生在下方行列表容器内（此前分组头/根行是列表第 0 行，跟着内容一起滚出视口）。行模型拆分纯逻辑 `aimio-workspace::sidebar::split_sections`（`SidebarSections { fixed, scroll }`；不改 `build_rows`/`build_workspace_detail_rows` 签名，CLI 树输出不受影响）；`tree.rs` 拆固定区渲染 + 滚动区虚拟列表，单行渲染与交互外移 `tree_row.rs::render_one` 固定区/滚动区共用（点击/小三角/行尾 +/详情工具区/右键/胶囊切换面板语义不变）；Q-204-J 选中高亮块坐标系改为「固定区行 + 滚动区行」拼接（游走从根行滑入滚动区保持连续），行高缓存与 reveal 定位随滚动段适配。
  - **树区头部留白 8px**：`sidebar::render` 头部（44，与顶栏对齐）之后插入 8px 非交互留白（`SIDEBAR_TOP_GAP`）——根视图「资料库」行与详情页根行一并下移 8px，与左上主页图标拉开间距，两种视图口径一致；留白属固定区，滚动时保持。
  - 文档：[方案](docs/design/plans/q-237-sidebar-scroll-container.md)；[layout-standards](docs/design/ui/layout-standards.md) §3 侧栏滚动条安全距离复核（维持已验收 8px 内边距例外，原 Q-108 备注收口）。
  - 自验（2026-12-29）：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；全量 `cargo test --workspace` **1408 passed / 0 failed**（基线 1405 + 新增 3：`split_sections` 拆分单测〔根视图/折叠态/详情视图〕、详情根行滚动固定 Harness 断言、首行 y = 顶栏 44 + 8 两视图断言；既有侧栏测试零适配通过——固定行仍挂 TreeItem、断言动态取 rect）；`shot` 自查：根视图（资料库行下移留白）与详情视图（根行胶囊+工具区下移、文件树滚动区正常）截图核对。验收（2026-12-29）：所有者实机验收通过；本地安装版重建：release 构建 → ISCC（4.9s）→ `dist\aimio-0.1.2-setup.exe` 8,533,779 B（0.1.2 未升；仅本地，未推送）。**not run**：push。
- **Q-235 图标体系统一·第一步（方案 A 修执行；实现完成，待所有者目测验收）**：
  - 按钮族三态色板收口（icon-system §2）：`ui/buttons.rs` 全族（`icon_button` / `toolbar_button` / `lock_button` / `sidebar_toggle_button` / `refresh_button`）静息图标由 `foreground` 回归 `muted_foreground`（浅灰），悬停图标变前景色并与悬停底色同帧发生——墨色公式 `ui/button_glyphs.rs::button_ink`（新文件，自绘字形与墨色唯一实现，自 buttons.rs 外移守 600 行）在绘制闭包内读 `p.response().hovered()`，调用处零散写；禁用按钮悬停不变（恒静息半透明）。
  - `lock_button` 悬停/按压底色由 `muted` 系统一为按钮族口径（前景 6%/10% 叠加）。
  - gallery 卡片悬停钮收敛：图标 11px 私有值砍掉归 13 小档（小字号+2，随 reveal 缩放）；卡片内第二份三点公式删除，合一进 `button_glyphs::paint_more` 白名单唯一实现；三点/新建钮墨色走 `button_glyphs::hover_button_ink`——图标画布被动（`pointer_events_none`，点击须穿透）自身悬停恒假，由指针几何判定（图标画布 rect 外推按钮盒），与容器 `.hover()` 同帧同变。
  - 审计 41 全部 4 条顺带收口（[调研 41](docs/design/research/41-ponytail-audit-2026-12-29.md)）：`full_scan_done` 从 `rescan` 发起处移到 `poll_scan` 全量落地成功分支（发起即置位会让被作废的扫描永久卡死快速打开按需补扫，单测锁口径）；页面历史 `entries` 封顶 256 条超限从头成批丢弃（游标同步平移，纯逻辑单测）；侧栏选中行号改为 path 直接比对（不再每行构造完整 `PaintRow`）；工作区颜色表按 `(scan_epoch, workspaces.len())` 缓存进 `ui.local`（键同快速打开索引，不再每帧重建）。
  - 文档：[icon-system.md](docs/design/ui/icon-system.md) §2 实现口径 / §3.2 白名单四处实现路径同步（`ui/button_glyphs.rs`）。
  - 自验（2026-12-29）：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；全量 `cargo test --workspace` **1404 passed / 0 failed**（基线 1400 + 新增 3：按钮悬停变色 Harness 断言〔静息浅灰/悬停加深/禁用不变〕、`full_scan_done` 落地置位、历史上限截断；既有 layout `translation_table` 一例并行竞争单跑即过）；`scripts/check-size` 通过（buttons.rs 拆分后 458 行 + button_glyphs.rs 196 行）、`scripts/check-secrets` 通过；`shot` 自查：文档页顶栏静息浅灰/悬停图标+底同变、设置页导航未破坏、宫格卡片三点钮静息浅灰/悬停加深、深色主题成立（顶栏区域拆分前后逐字节一致）。**not run**：安装版重建（待所有者验收后按惯例重建）、push。

### Changed

- **Q-236 顶栏与侧栏视觉微调（2026-12-29 所有者验收通过，含胶囊压线误截修复；安装版已重建）**：
  - 侧栏开关字形 16×14 → **16×16 正方**（`button_glyphs::paint_sidebar_toggle`；框/竖线随改，两态共圆心不变，Harness 方形断言更新）。
  - 锁按钮图标放大一级：小字号+2 → **工具条档（字号+5）**，与相邻翻译图标同级（`buttons::lock_button`）。
  - 文档页顶栏锁后的竖分隔线取消（锁与翻译组同属文档动作组）。
  - 工作区详情页顶栏不再显示「新建（+）」按钮（普通目录宫格保留；入口集中在侧栏与三点菜单）。
  - 源码页顶栏隐藏锁与翻译组，只留「更多」（布局入口；`title_bar::bar` 源码分支）。
  - 顶栏高度 48 → **44**（`BAR_HEIGHT`；窗控盒随 44×44；nav_buttons/布局标准同步）。
  - 详情首行首字母彩标（所有者两轮反馈收敛）：终态 **24×24（高亮 28 − 4）、左缘 = 高亮左缘 + 2**，该行内容缩进 2、槽宽/胶囊宽公式随动（`sidebar/paint.rs`；滑动高亮测试采样点移到彩标与文本空隙、墨迹扫描窗从高亮左缘起扫）。
  - 左上按钮组（开关/主页/后退/前进）右移对齐树行图标槽中心（`nav_buttons.rs`：left = NAV_ICON_LEFT + 槽/2 − 16，设置页开关同函数自动跟随）。
  - 工作区名右键菜单归一：详情首行**不再弹右键菜单**，三点菜单补齐为六项（刷新/新建文件/新建文件夹/复制路径/从资源管理器打开/移除工作区〔danger〕）；资料库列表页工作区行右键保留。
  - **修复：详情首行仓库名胶囊压线误截断**——`font_system().measure` 与实际渲染存在 ~4px 字距差，名字宽度恰好压线时即使侧栏很宽也显示省略号；胶囊宽比测量值多留 6px 余量、文本改填胶囊剩余空间（拉宽侧栏即完整显示仓库名，只有拉窄到放不下才截断；新增 crate 内 Harness 测试 `pill_tests`：长名工作区宽 800 完整 / 窄 240 截断 + 宽态截图留档）。
  - **修复：工作区「刷新」实为全局重扫**——`MenuAction::Rescan` 带根参数改走 `refresh_workspace(root)`（只扫该工作区并合并回填，单测已有；原实现 `rescan` 全量）。三点菜单刷新与右键菜单刷新统一单根。
  - 文档：[layout-standards](docs/design/ui/layout-standards.md) 顶栏 44；[icon-system](docs/design/ui/icon-system.md) 窗控盒 44×44、开关字形 16×16。
  - 自验（2026-12-29）：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；全量 `cargo test --workspace` **1404 passed / 0 failed**（断言更新：源码页无锁/翻译按钮、三点六项、详情页顶栏无 +、首行右键无菜单、顶栏 44 分界与采样、彩标中心、开关方形）；`scripts/check-size` / `scripts/check-secrets` 通过；`shot` 自查：文档页（顶栏 44/锁放大/无分隔线/按钮组右移/开关 16×16）、源码页（锁与翻译隐藏）、宫格页（非详情 + 保留）。验收（2026-12-29）：所有者实机验收通过（「完美」）；本地安装版重建：release 构建 → ISCC（4.6s）→ `distimio-0.1.2-setup.exe` 8,530,071 B（0.1.2 未升；仅本地，未推送）。**not run**：push。

### Fixed

- **CI 测试稳定性（2027-01-02）**：CI runner 4 核并发下时序敏感测试偶发超时（缩略图等待、命名管道、列表扫描）；`ci.yml` test 步骤限制 `RUST_TEST_THREADS=2`，缩略图等待测试超时 20s→60s，`aimio-platform` 管道测试接收超时 2s→5s；修复监听线程在「客户端抢先连上又立即关闭」竞态（`ConnectNamedPipe` 返回 `ERROR_NO_DATA` 等非 pending 错误时仍等事件直至 10s 连接超时）导致空探测连接后转发停顿的真实缺陷；移除 roadmap §3.1 既有 CI flaky 条目。
- **启动链路：打开文档不再递归扫描文档所在目录（2027-01-01，Phase-30 M4 回归修复）**：
  - 根因：`workspace/wiki.rs::sync_wiki_links` 在缓存键变化时无条件取工作区文件表，文档没有 WikiLink 也照扫；无工作区文档的根回退到文档所在目录，位于大型目录（用户本机某目录含约 33 万条目，50k 预算扫描约 1–2 秒）时在首帧与每次解析阶段变化时同步递归扫描，双击打开文档要等 1–2 秒才出窗口内容。
  - 修复：先收集链接，空链接直接记录缓存键返回、不碰文件系统；非空时文件表按（根、`scan_epoch`）缓存在 `WikiLinksState`，文档 revision/解析代次变化不再重扫目录。
  - 测试：`workspace::links::tests::document_without_wikilinks_does_not_scan_its_directory`、`wikilink_file_table_is_cached_until_scan_epoch_changes`；`cargo test -p aimio-app` 全绿；实测 `target\release\aimio.exe` 打开目标文档冷启动到窗口标题出现 94–226 ms（3 次）。
  - 所有者实机验收通过（2027-01-01）；安装版重建（版本沿用 0.1.5 不升）：`cargo build --release -p aimio --locked` → `target\release\aimio.exe` 24,464,896 B（2027-01-01 17:55:39，sha256 `119bf1b923053d926e686d934f6e4e2ee1e08f1191ceccfbee1d3667404aac2d`）→ `ISCC.exe installer\aimio.iss` → `dist\aimio-0.1.5-setup.exe` 8,886,175 B（18:02:28，sha256 `e3a797a44273d9080ca49f9f6df29f2b53e7836bda8df1e2fdae123ae74f149f`）。
  - 已知遗留（已登记 roadmap §3.2 backlog）：首次出现 WikiLink 且无已扫描工作区的文档仍同步扫描目录一次；有 WikiLink 文档点击时仍实时扫描文件表。
- **Q-247 ~ Q-250 修复审计 45 全部 44 条发现（6 Must / 12 Should / 2 Nice + 24 附录；2026-12-31 所有者验收通过，随 v0.1.4 发布；[调研 45](docs/design/research/45-ponytail-audit-2026-12-30.md)）**：
  - **Q-247 Must 6 条**：方言转义补 `^`（字面 caret 往返不再变上标丢字符）；`split_dialect` 未配对定界符不再 O(n²)（首个失败候选即停）；窗口化排版全选/选区对离屏占位块回退 `RichDoc` 模型纯文本（Ctrl+A/滚动后选区保留整篇与模型文本）；翻译投影跳过独占 `<br>` 还原段、callout 单元剥离头行与正文对齐；CLI 分发层统一禁止 `--output` 指回 `--input`（除 `edit --in-place`）；源码编辑器 CRLF 行范围排除 `\r`、删除/移动把 `\r\n` 当整体、Enter/粘贴沿用文件换行风格。
  - **Q-248 翻译/文档域**：文档导入识别 `<sub>/<sup>` 回退并还原样式位（含跨粗体/删除线与 `~$x$~` 保留字面 `~`）；SSE `finish_reason` 按值判定（`stop` 收尾、`length`/`content_filter` 协议错误、空串不结束），错误文本截断 200 字；免费源 markup 切点空白抽成 Keep 不丢空格、链接扫描嵌套括号/徽标/行内代码、短路引用拒绝 `]` 后续；导出层表格形状校验回退原表、纯注释判定、callout 标题导出；`is_local_endpoint` 大小写/userinfo；Microsoft `decode_html` 实体窗口线性化；frontmatter 仅闭合 `---` 才识别、`...` 不算；图片 scheme 大小写/协议相对统一；更新图大写 scheme、IPv6 IPv4-compatible/translated 与 240/4 SSRF 拦截、缓存清理 10 分钟节流。
  - **Q-249 图片/缩略/预览域**：宫格缩略任务预算按实际低清位图（32MiB/288KiB，大屏 60 卡覆盖）；缩略离屏栅格化继承主窗 waker、远程 retry 按退避时间节流且让位新卡、`set_remote_image` 置 pending；`remote_watch` 按本帧需求替换（滚出视口释放 inflight）；右键菜单快照直接持图片内容（不按旧 `AssetId` 索引重排后的 scene）；大图 PNG 逐行流式降采样 / JPEG DCT scale-to-fit（`decode/scaled.rs`，`aimio-markdown` 直接依赖 `zune-jpeg 0.5.17`，统一本地/缩略读取上限 64MB）；`save_image_as` 后台线程 + 原子写 + 失败保留既有目标；`cpui_bitmap` 按像素 `Arc` 缓存（LRU 24 条/96MB，切文档清理）；GIF `stored_width` 用首帧实际像素宽；译文视图开启延迟本地图片解码；图片菜单根相对/点段路径归一；预览占位图不登记空媒体槽、空按钮不画悬停环；复制图片/远程另存按查看器档（长边 2560）按需高清解码。
  - **Q-250 CLI/编辑器/配置/工作区域**：配置缺 `version` 但含新结构键拒绝迁移（新增 `ConfigError::MissingVersion`）、剥离 UTF-8 BOM、`ProxyMode` 宽容读取、非括号多冒号代理地址拒绝；原子写临时名改短名（长文件名可保存）；主页最近条目按配置签名+5s TTL 缓存；大小写敏感目录纯大小写改名先确认同文件再两步 rename；保留设备名检查首段（`NUL.tar.gz`）；batch 内层 `output` 显式拒绝；CLI schema/help 同步 `batch --summary` 与 `help --command`；`find` 动作改 GUI-only 并同步动作标准矩阵；`--paragraph-spacing 0` 接受；宫格与列表统一显示名排序键；编辑器多行 `outdent` 选区坐标按原位置+累计删除量映射；`settings show` 无 scheme 代理 userinfo 脱敏；Split/Source↔Preview 切换保留滚动锚点；清理零调用 API（`encode_content_png`、`workspace_entry_from_listing`、`plan_tasks`，-约 60 行）。
  - **测试与门禁**：新增/更新回归测试覆盖每条发现；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、全量 `cargo test --workspace --no-fail-fast` **1510 passed / 0 failed / 1 ignored**、`scripts/check-size`（1 项既有活文档软上限提醒）、`scripts/check-secrets`（1310 文件通过）；依赖准入表补 `zune-jpeg 0.5.17`（原经 cpui 传递，无新增包）。**not run**：安装版重建、push / 发布（见 v0.1.4 发版记录）。
- **Q-244 宫格缩略图统一管线（缩略图部门；2026-12-30 实现并合入 main，所有者实机验收通过「可以用，像素够用了」；顺带修正文件夹前纸横版条带比例）**：
  - **统一产物**：所有卡片缩略内容（文档/文件夹前纸、PNG/JPEG/WebP/SVG/GIF）统一产出**固定低清位图**——文档卡 `256×288`、文件夹前纸横版条带 `256×160`（贴图时按条带宽等比缩放、顶对齐裁切，悬停纸张上移露出更多行）、图片按宽 `256` 等比、GIF 只取首帧（新增核心 `media/image/thumb.rs::decode_thumb_scaled_raw`，GIF 首帧不合成全帧；阅读/查看器全帧动画不受影响）。卡片缩略区只贴位图 + 骨架/类型占位。
  - **文档离屏栅格化一次**：后台预取只读前缀 + 解析 `RichDoc`；UI 帧按预算（每帧 ≤2 张）用 cpui `Offscreen`（固定档位 target 各一槽复用；复用转场快照离屏机制）套现有 `LayoutCache`/`Scene`/`CpuiPaint` 画一次成位图并缓存，随后释放 `RichDoc`；保留缩略内文本/图片无障碍节点（贴图时等比映射）。主题/排版偏好/文档字体变化（渲染键）→ 整批作废重建。
  - **统一缓存与内存**：一张缓存表（文档/图片同表），按实际位图字节记账（32 MiB / 256 条，LRU 且保护本帧在用；替换/移除先扣旧再计新，消除旧计数泄漏）；切目录/离开宫格/切列表原地清空并取消在途任务。图片后台解码上限 4 在途、文件 stamp 1s 节流变化才重解。
  - **窗口缩放不再重解/重排**：固定低清档与卡片尺寸/窗口/DPI 解耦，拉大拉小只缩放位图（可能略糊）；删除旧矢量缩略每帧重排/`frozen`/`reflow_budget`/`ImageThumbs` 独立缓存；预取任务只解析走文档缩略的路径（`md`/未登记文本），不再把图片路径当文档解析造成「预取↔图片解码」互相覆盖死循环。
  - **顺手修复**：① 预取把图片路径反复解析并与图片解码互相覆盖条目 → `wants_doc_thumb` 过滤 + 图片条目由 `render_image` 独占；② 缩略位图就绪切换命中目标导致按下/释放跨帧丢点击 → 卡片命中层移到缩略层之上（命中目标恒为同一画布；悬停按钮仍在其上）；③ 缩略位图（`ui.image`）每帧新建的持续重绘隐患（`ThumbBitmap` 跨帧复用）；④ 静止帧不再有 `request_repaint`（新增回归测试）；⑤ 所有者实机反馈：文件夹前纸缩略图只有纸张中间一小块 → 前纸改用横版条带档位（`ThumbVariant::FolderFront`）按宽贴顶裁切，不再拿竖版文档位图 contain 在横条带里。
  - 回归/新增测试：`gallery/thumb/image_tests.rs`（22 张 1280×820 SVG 同屏稳定、GIF 110 帧只解首帧、换卡片尺寸复用位图不重解、预算 LRU 保护本帧、替换/移除记账不漏）、`gallery/thumb/pipeline_tests.rs`（文档缩略离屏栅格化一次且含实际排版内容、换尺寸复用位图、文件夹前纸用 256×160 横版档位且换尺寸复用、渲染键失效、端到端静止零重绘）、`media/image/thumb.rs`（GIF 首帧缩略解码）；`decode.rs` 保持 ≤600 行（`thumb.rs` 新文件）。结构守卫更新（缩略经 `raster::rasterize_doc` 走基座）。
  - 自验（2026-12-30）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；全量 `cargo test --workspace` **1450 passed / 0 failed**（退出码 0）；`check-size`（仅既有活文档软上限 WARN）/ `check-secrets` 通过。验收（2026-12-30）：所有者实机确认统一缩略管线「可以用，像素够用了」；前纸比例修正后复验通过，分支合入 main；安装版重建 `dist\aimio-0.1.3-setup.exe` 8,567,513 B（0.1.3 未升；仅本地）。**not run**：push / 发布。
- **Q-243 含大量 SVG 的文件夹宫格图片缩略卡片持续闪烁（所有者反馈；2026-12-30 实现完成，待所有者验收）**：
  - **根因**：图片卡缩略缓存 `ImageThumbs` 的预算记账 `estimate_bytes` 按 `content.size()`（原图**逻辑尺寸**，SVG/PNG 为 1280×820 等）估内存，而非按解码后**实际存储像素**（缩略只按卡片宽约 200px 解码，单张 ~120KB）。22 张图的文件夹被高估成 ~74MB，超过 64MB 预算 → `enforce_bounds` 每批解码完成就逐出最早就绪的可见卡片 → 下一帧重新解码 → 再逐出，循环不止（卡片在占位图标 ↔ 缩略图之间反复切换闪烁）。改为按 `ImageContent::bytes()`（存储位图字节 / GIF 帧总字节）记账。
  - **顺带**：① `replace_entry` 替换带在途解码的旧条目时归还在途名额（原泄漏 `in_flight` 计数）；② cpui `Bitmap` 存入 `ImageThumb` 跨帧复用（原每帧 `cpui_bitmap` 新建 → 新 key 被视为新图片，每帧触发缩放/损坏重绘，且违反 cpui `Bitmap` 文档「跨帧保留，仅像素变化时重建」口径）。
  - 回归测试（`gallery/thumb/image_tests.rs`，红-绿验证过）：22 张 1280×820 逻辑尺寸 SVG 同屏渲染全部就绪且稳定留在缓存（修前 15/22 就绪并循环逐出）；存储字节按实际像素记账；替换在途条目归还名额。
  - 自验（2026-12-30）：`cargo test -p aimio-app --lib image_tests` 10/10 通过；全量 `cargo test --workspace` **1423 passed / 0 failed**；`scripts/check-size`（既有 163 篇 WARN）/ `check-secrets` 通过。**not run**：实机验收（由所有者打开本机 ArcMD 图片文件夹目测）、安装版重建（待验收后按惯例）、push。
- **Q-242 双栏源码编辑 → 预览同步（所有者反馈：双栏下编辑源码文字，右栏渲染预览不显示/不及时跟着变；2026-12-30 实现完成，所有者验收通过）**：
  - **防抖门控回归（Q-171 引入）**：`translate/mod.rs::debounce_source` 的 `if !mutated || self.editor == self.source` 在停手后的无信号帧清掉 `source_dirty_at`，200ms 计时永远不到期 → `apply_source` 不触发（`source`/大纲/翻译单元/预览解析全不更新）。改为门控只在 `!mutated && source_dirty_at.is_none()` 时 O(1) 早退，仅 `editor == source` 清计时；停手后到期帧照常 `apply_source`。
  - **整篇解析落地同步非编辑会话活文档**：`richtext/bridge.rs::install_parsed_rich` 原只在 `live_prefix` 首屏升级时替换活文档，普通文档丢弃新 `RichDoc`，分栏右栏继续渲染旧活文档（`rich_editor.editor.doc`）。新增：解锁编辑页（`layout == Preview && !page_locked`）仍不替换（保块 id/光标/撤销历史）；锁住阅读/源码/分栏下整篇解析文本与活文档不同时用 `RichEditor::new(rich)` 替换并同步 `synced_text`/`live_prefix`/aria/`focus_reset`；文本相同不替换（保住锁回后的块身份）。`base_reading.reset_doc()` 与译文投影重建沿用 `apply_parse_full` 既有顺序。
  - 滚动同步：实测无需改 `scroll_sync`（替换当帧 `reading_body` 用新布局重建 `viewport.record`，旧字节锚点让编辑器主导重对齐），由滚动回归测试锁定不跳顶/不反拖。
  - 回归：新增 6 条 Harness（`crates/aimio-app/src/workspace/split_source_sync_tests.rs`）：分栏输入/删除右栏跟随（磁盘未改 + dirty）、连续两批输入落最新、源码布局编辑后回预览显示新文、>32KB 长文档首屏前缀解析后同步、编辑页解锁期间后台解析不换活文档（块 id 保留+含编辑）、分栏滚动后编辑两侧不跳顶；既有 `editing_lock_keeps_single_live_document_and_disk_boundary` 保持绿。
  - 文档：[方案](docs/design/plans/q-242-split-source-preview-sync.md)。
  - 自验（2026-12-30）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；全量 `cargo test --workspace` **1447 passed / 0 failed / 1 ignored**（基线 1441 + 新增 6）；check-size / check-secrets 通过。验收（2026-12-30）：所有者实机验收通过；本地安装版重建：release 构建（3m57s，`target\release\aimio.exe` 23,029,760 B，16:25:41，FileVersion 0.1.3）→ ISCC（4.5s）→ `dist\aimio-0.1.3-setup.exe` 8,554,970 B（16:25:51；0.1.3 未升；`sha256:0f9cc73c…3f5138`；仅本地，未推送）。**not run**：译文开启下的分栏源码编辑专项测试（方案可选项未补）、push。
- **Q-241 验收反馈语法覆盖二批（所有者实机验收 Q-240 时实测 9 项反馈；2026-12-30 实现完成，待所有者验收）**：
  - **任务列表复选框随嵌套缩进（D1）**：复选框 x 此前按 `text_x - indent` 计算，恒等于层起点——子任务文字缩进而复选框不缩进。改与其他列表标记同锚（左缘距正文起点 `marker_offset`，`blocks_table.rs`），命中区 `Item::Task` 同步；补嵌套三级步进一致回归。
  - **链接引用定义行不再渲染（D2）**：`[ref]: url "title"` 此前排成可见源码卡。两态（阅读/编辑）均零高（GitHub 口径，定义只服务解析）；两态几何仍一致（ADR-0023 块表同构），`editable_pos` 与源码事务（`edit_source_block` 编辑/撤销）模型级保留，维护入口待所有者裁决是否恢复摘要行（Phase-20 M2「定义源码卡默认展开」让位，`phase23_guard` / `w4_content` / `phase20_m2` / 尾随空格等旧断言随新口径更新）。HTML 与纯文本派生出口同样跳过。
  - **HTML 注释不可见（D3）**：块级注释 `<!-- … -->` 渲染层此前由 tokenizer 跳过后块高 0（阅读态本就不可见），本批补守护测试锁定；HTML 与纯文本派生出口同步跳过纯注释块（源码保留）。
  - **`<u>`/`<ins>` 下划线（D4）**：`TextStyle` 加 `underline` 槽——行内 HTML（`inline_build` Format 帧）与块级 HTML（`tree.rs` Piece，合并条件同步）双路径贯通，L3 `Span.underline` 画细线（几何与链接下划线同口径：基线下 descent×0.4）。下划线唯一入口是 `<u>`/`<ins>`；上下标（方言与 HTML 两条路）只做基线偏移+缩小字号、不带下划线（守护测试锁定）。
  - **下标/上标方言语法（F1，Obsidian 口径）**：`H~2~O` 此前被单波浪删除线吞成 H+删除线 2+O、`x^2^` 原样。解析层关闭 `gfm_strikethrough_single_tilde`（`~~…~~` 双波浪仍标准删除线）；`parse` 层新增 `split_dialect` 方言拆分（照 `==高亮==` 的 flatten/配对骨架）：`~x~` → `NodeKind::Subscript`、`^x^` → `NodeKind::Superscript`（同一行内、非空、首尾非空白、未转义；上标内容避开 `[^脚注]` 语境；含转义定界符的 Text 段保守不拆）。`Marks`/`TextStyle` 加 sub/sup 槽，import/export 全链贯通（markdown 序列化 `~x~`/`^x^`、roundtrip 失败自动退 `<sub>/<sup>` HTML 形式），L3 复用既有 sub/sup 排版（字号 0.72 + 基线偏移）。
  - **CJK 定界符方言（F2）**：`**《女人啊》**MV`、`:*“中文引号紧贴斜体”*测试` 此前因 CommonMark flanking 规则失效（闭合定界符前置 CJK 标点要求后置也是空白/标点）整段字面。`split_dialect` 补判：`*…*`/`**…**` 内容含 CJK 且首或尾紧贴 CJK 标点时产出 Strong/Emphasis（方言不嵌套；纯英文不补判交给标准；`*star * 内*` 这类标准本可解析的写法不受影响）。所有拆出节点仍能 `Document::slice` 回原文。
  - **`<u>`/`<ins>` 行内下划线闭合溢出（所有者验收实测）**：`close_html_tag` 配对表漏了 `u`/`ins`，`</u>` 落进颜色帧通配分支找不到对应帧，下划线从 `<u>…</u>` 一路延续到段尾（后续上下标、下标全被画线）。补 `"u" | "ins"` 配 `underline` 帧；`typeset_flow` 贯通测试改为 `<u>下划线</u> 后续文本` 并断言后续文本无下划线。
  - **待所有者裁决（本轮实测确认未实现，量大单列）**：`![[...]]` Obsidian 嵌入（图片/文档双链资源解析，跨 workspace）与 `<details>/<summary>` 折叠交互（容器 HTML）。
  - 自验（2026-12-30）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；全量 `cargo test --workspace` **1441 passed / 0 failed / 1 ignored**（118 targets；含修复后复跑）；`aimio-core` 无头复测七项全过（D2 定义隐藏 / T5 CJK 加粗斜体 / T6 上下标与双波浪删除线 / D3 注释隐藏）；check-size / check-secrets 通过。验收（2026-12-30）：所有者实机验收通过（含行内 `<u>` 下划线闭合修复）；本地安装版重建：release 构建（4m37s，`target\release\aimio.exe` 23,029,760 B，15:42:59）→ ISCC（4.5s）→ `dist\aimio-0.1.3-setup.exe` 8,555,773 B（15:44:25；0.1.3 未升；仅本地，未推送）。**not run**：push。
- **Q-240 Markdown 语法覆盖修复批（自测总档实测盘点 [调研 44](docs/design/research/44-syntax-coverage-inventory.md) 五项；2026-12-30 实现完成，待所有者验收）**：
  - **行内公式 `$` 边界收紧（A1）**：解析库 math(text) 照搬 code(text) 状态机无边界规则，价格文本 `午饭花了 $10 ,晚饭花了 $20` 中间中文被吞进公式。按 GitHub 数学语法收紧——开 `$` 右侧与闭 `$` 左侧有一侧紧贴空白即降级回字面文本（`parse/mod.rs demote_loose_math_text`，显式栈遍历防深树栈溢出〔审计 20·1 同款坑〕；双美元 `$$…$$` 定界显式不校验）；合法公式 `$E=mc^2$` 不受影响。
  - **可折叠 Callout（B1）**：Obsidian 方言 `[!NOTE]-`（默认折叠）/ `[!NOTE]+`（默认展开可折叠）此前 fold 标记字面留在标题。`parse_head` 剥离标记并返回 `CalloutFold`，贯穿 document→semantic→typeset→scene→app 全链（`LayoutFamily/BlockFamily::Callout` 加 fold 字段；标题栏 chevron + 窄区点击切换〔阅读/编辑态都生成，编辑态标题区保留 CalloutEdit 面板〕；折叠态只渲染标题栏不排子块；实际折叠 = 文档默认 XOR `BlockUiState.callout_toggled` 用户切换）。已知边界：编辑面板重写 callout 头时 fold 标记重置（`set_callout_head`/`format_head` 不携带 fold）。
  - **diff 语法高亮（B9）**：```` ```diff ```` 此前无词法分支整块纯文本。新增 `Diff` 语言（id/`patch` 扩展名）+ `lexer/diff.rs` 行结构分类——`+` 插入绿 / `-` 删除红 / `@@` hunk 头琥珀 / `---`/`+++`/`diff`/`index`/`\ No newline` 注释灰 / 上下文不着色（与 GitHub diff 渲染对齐）；`TokenKind::Inserted/Deleted/Warning` 摘掉 dead_code。
  - **frontmatter 嵌套/列表展开失真（C1）**：展开键值卡此前逐行 `split_once(':')`——`tags:` 下列表项整行丢弃、`author:` 嵌套缩进丢失。新增手写轻量 YAML 子集 `frontmatter_entries`（零新依赖）：嵌套映射合并为点分路径（`author.name`）、块序列逐行归属最近键、流式序列 `[a, b]` 拆多行、引号剥壳；不支持多行字面量/锚点/列表项内嵌映射（按标量原样）。
  - **行内 HTML `span style` 颜色（C2）**：`<span style="color:…">` 此前颜色被通配透传臂丢弃。`TextStyle` 加 `color: Option<u32>`（0xRRGGBB 字面色，仅 HTML style 入口产出）——块级 HTML（Piece→bridge）与段落行内流式 HTML（`Atom::HtmlOpen` 新增 Color 帧）双路径贯通，flatten 后进既有 `FlatInline.color` 槽位（L2 消费端原已就绪）；值支持 `#rgb`/`#rrggbb`/`rgb(r,g,b)`/CSS 基本命名色小集合，嵌套内层覆盖。
  - 自验（2026-12-30）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；全量 `cargo test --workspace` **118 个测试目标全绿 / 0 failed**（新增：A1 边界复现+规则矩阵 2、B1 parse_head 单测+semantic 归一+layout 折叠切换 3、B9 diff 分类+语言解析 2、C1 YAML 子集 2、C2 build_tests 2+semantic 集成 1；深树 `deep_parse_survives_a_small_stack_thread` 2MiB 栈场景在 A1 遍历改造后仍绿）；`aimio-core` 无头复测：A1 价格片段 InlineMath 只剩合法公式、B1 折叠 callout 高度 53 < 展开 82（CLI scene/layout 为 summary 模式，B9 高亮 token 与 C2 逐项颜色无 CLI 出口，以专项单测/集成测试为证）。**not run**：安装版重建（待所有者验收后按惯例重建）、push。
- **侧栏微调：详情首行首字母彩标中心与下方文件夹图标中心竖向对齐（2026-12-30 所有者反馈并验收通过）**：彩标左缘 = 高亮 + 5（`sidebar/paint.rs`，Q-236 二轮 +2 → +5），彩标中心（高亮 +17）与目录行图标槽中心（高亮 14 + 缩进 8 + 槽半宽 9）竖向对齐，胶囊宽公式随 row_pad 自适应；Harness 断言同步（`sidebar_tree` 旧「彩标左移约 3px」改中心对齐 ±2、`reveal_tests` 滑行采样点 42→45 移入新空隙、墨迹扫描注释更新）。自验（2026-12-30）：fmt / clippy 通过；`aimio-app` 全量通过（sidebar_tree / reveal / pill Harness 像素级断言）；check-size / check-secrets 通过。验收（2026-12-30）：所有者目测通过；release 构建（4m25s）→ ISCC（4.5s）→ `dist\aimio-0.1.3-setup.exe` 8,544,610 B（0.1.3 未升；仅本地，未推送）。**not run**：push。
- **Q-239 修复审计 43 全部 44 条编号发现（2026-12-30 所有者验收通过；安装版已重建，0.1.3 未升）**：
  - **Must 3**：`resolve_link` 补与 `resolve_local_file` 同款路径拒绝矩阵（UNC / 盘符 / 绝对路径 / `..` 逃逸；Ctrl+点击恶意文档不再触发内网凭据外泄与任意盘文档打开，补拒绝矩阵测试）；表格 cell 对象（图片 alt / 链接 url·title / 行内公式 tex / 行内 HTML）重序列化转义 `|`（tex 用 `\vert `、HTML 用 `&#124;`，一次 cell 编辑不再塌表丢内容，补 4 对象往返稳定测试）；TeX `^/_/'` 长链平铺进既有 Row（树深 O(1)，5000 个 `^` 不再栈溢出崩进程，补长链测试）。
  - **Should 17**：侧栏扫描线程补 waker 唤醒；设置页清缓存磁盘删除后台化（线程+mpsc+waker）；Google 免费源多段响应拼接（缺文本拒绝写缓存，补解析单测）；`refresh_catalog` 写盘失败上抛（`CatalogError::Save`）；legacy 译文缓存不再回读（清理面批量删 recent 残留）；update digest 注释与行为对齐；重命名大小写折叠改全 Unicode；IPC 重写 overlapped + 连接/读双超时（补僵死客户端存活测试）；管道名拼会话 id + 创建失败诊断；`lenient_enum` 非字符串回 Default（补类型错误用例）；check-secrets 补 `rs iss` 与盘符泛化（存量 6 文档盘符路径改写去标识）；release.yml 加 tag↔exe 版本比对；宫格旧 scan 树管线成批删除（约 200 行）+ `Highlights::sync` / `create_document` 删除 + 两处注释修正；CLI 契约补 `--paragraph-spacing`；`mark_pending` 扣减记账（补测试）；LayoutCache 失效接语言/主题切换。
  - **Nice 24**：CLI 启动设 UTF-8 码页；source_box 三入口补 char_boundary 校验；错误消息空格清理；CI action pin SHA；首帧等待 100ms→16ms；翻译批次换新计数 Arc；选区翻译取消句柄挂 App+提示；API key 移进点击分支；子窗口 remember 队列回根写盘；译文视图静止不挂节拍；保存前目标被外部删除改报错；文件名拦保留设备名；根匹配两入口统一 key；三处取舍留档；`edit_block` 登记测试公共面；LayoutCache 64MiB 字节高水位；`move_horizontal` 游标化（摊销 O(1)）；SSRF 补 NAT64 变体；代理探测 204 验证；update 死 API 收回 crate 内；下载层 mock 端到端测试×5；`hosts_match` IPv6 bracket。
  - 文档：[调研 43](docs/design/research/43-ponytail-audit-2026-12-30.md)（44 条明细）。
  - 自验（2026-12-30）：fmt / clippy -D warnings 通过；全量 **1420 passed / 0 failed**（基线 1412 + 净增 8）；check-size 通过（6 个超限文件按 tests/类型组拆分：links/files/platform 测试外移、inline 对象出口拆 `inline_objects.rs`、cache 支持类型拆 `cache_support.rs`、document 缓存作用域拆 `document_cache_scope.rs`）；check-secrets 通过（1280 文件，扫描面含 rs/iss）。验收（2026-12-30）：所有者通知验收通过；release 构建（4m17s）→ ISCC（5.0s）→ `distimio-0.1.3-setup.exe` 8,544,549 B（0.1.3 未升；仅本地，未推送）。**not run**：push。

- **Q-238 预览 / 编辑体验修复批次（所有者点名 5 条；2026-12-30 全部实现完成，待所有者验收）**：
  - **仅译文模式有序列表未回填**：`aimio-translate::projection::project_blocks` 递归容器（列表 / 引用 / callout / 脚注定义）后把子块变化通过 `semantic_hash(block)` 回写到祖先容器 `origin_hash`；此前顶层容器缓存键不变，`typeset` 排版缓存复用旧布局，仅译文视图显示原文（对照 / 分栏因宽度变化换缓存而正常）。补 `nested_list_translation_refreshes_container_origin_hash` 回归。
  - **代码块空白缩小**：`CodeSpec.body_pad_top` 12 → 4（标题栏语言胶囊行与下方代码内容间距；卡头 36 + 4 = 代码区起卡顶 40，随 `z` 等比缩放）；同步 `visual-baseline.md` 代码块规格。
  - **预览模式隐藏表格右侧悬停复制按钮（仅表格）**：核心 `UiState.hide_table_copy`（默认 false）；仅表格右上复制按钮在排版期不生成，代码块 / Mermaid 顶栏复制按钮保留（含成功态反馈）；阅读基座（预览 / 译文 / 对照）置 true，编辑页默认 false。
  - **编辑模式公式编辑统一为行内同款浮层**：`MathEdit` 目标扩展为行内 `DocPos` / 块 `BlockId`，块公式点击本体、键盘导航进入或按 Enter 打开同一公式浮层（TeX 输入 + 实时预览；块公式按 `display` 排版预览，锚定公式本体不重复叠加画布原点，补普通/滚动后浮层坐标回归；悬停不画媒体槽焦点环）；输入框 `TextField` 新增 `multiline` / `max_rows`（多行走自适应高度外框，不套单行定高 frame），浮层输入框 `multiline(1).max_rows(6)` 随超长 TeX 折行增高、超过 6 行内部滚动且不压下方预览，面板宽随渲染公式自适应（上限窗口宽-8，超宽公式预览等比缩放，`paint_math_box` 增 `scale`），Enter 仍提交（IME 组合期间交给输入法），应用 / 取消按钮行靠面板右下角，补长公式折行+面板放宽+不重叠回归并 shot 自查长公式浮层截图；提交经 `edit_source_block` 一步撤销写回并移出光标，Esc/外点取消；块公式不再登记源码卡 / 源码按钮 / 源码直改路径（`source_box` / `blocks` / `source_context`），核心新增 `query::block_math_at` / `block_math_rect`（含嵌套公式块定位），`normalize_caret` 允许块公式作为键盘停靠点；i18n 新增 `richtext-block-math-label`。
  - **超宽表格（>5 列横滚）右边线缺失**：横滚表外框 `Item::Border` 改为固定可视区宽度（此前按总宽绘制，初始右线落在列宽外被裁；滚动后外框又随内容平移/裁剪）；`scroll_clip::apply` 对宽恰等于滚动区的视口框 `Border` 不平移不裁剪，内部列线/表头背景仍随内容滚动；补回归 `wide_table_viewport_frame_keeps_left_and_right_borders`（初始与滚到最右左右边框像素均在）。
  - 文档：[方案](docs/design/plans/q-238-preview-edit-bugfix.md)、[visual-baseline](docs/design/ui/visual-baseline.md)、[editing-flow-checklist](docs/design/ui/editing-flow-checklist.md) D06、architecture 概览与模块表同步。
  - 自验（2026-12-30）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；全量 `cargo test --workspace` **1412 passed / 0 failed / 1 ignored**（基线 1408 + 新增 projection 回归 1、块公式滚动后浮层锚点回归 1、宽表视口框边线回归 1、长公式浮层输入折行回归 1；相关旧测试按新口径更新：仅表格预览隐藏复制、块公式浮层与无源码卡、公式源码卡测试改用 HTML/Mermaid 载体）；`scripts/check-size`（1 项活文档软上限提醒）、`scripts/check-secrets` 通过；shot 自查：长公式浮层（1200×800，面板随公式放宽、渲染完整；超长公式输入折行、预览等比缩放不裁不重叠）、8 列宽表预览（初始左右外框边线均在）。安装版已重建：`dist\aimio-0.1.2-setup.exe` 8,535,380 B（2026-12-30 01:14，0.1.2 未升，待所有者验收）。**not run**：push。
- **译文缓存写失败弹窗修复（Q-232 轮）**：
  - 关窗时缓存写失败弹窗显示原始 key `cmd-cache-write-failed`：补 zh-CN/en-US `commands.ftl` 文案（「写入译文缓存失败：{ $error }」），`files/save.rs`、`workspace/document.rs`、`translate/translate_run.rs` 三处调用统一走同一条带 `$error` 的消息。
  - 错误文本附路径：`save_cache` 失败时 `<path>: cache io error: ...`；`save_config` 失败时通知带配置文件完整路径（附图：关窗缓存写失败 `...\cache\translation\ws-997ca3d8995e0beb\model\c20d8db24a7f14ec.json` 目录当时未创建；运行中 dev exe 配置写入失败通知 `配置写入失败：读写配置文件失败：拒绝访问。 (os error 5)`）。
  - `aimio_config::write_atomic` 在 Windows 对 `PermissionDenied`（os error 5：杀软/索引器/其它句柄瞬时占用目录或目标时，建目录、建临时文件、rename 覆盖都可能触发）整段流程退避重试最多 6 轮（40/80/160/320/640/1280ms，最长约 2.5s，每轮独立临时文件）；非 Windows 与其它错误保持立即返回。
  - 自验（2026-12-29）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`aimio-config --lib` 23 passed（含 atomic 并发写压力用例）、`aimio-i18n --lib` 2 passed、`aimio-app --lib` 403 passed；全量结果见 Q-232 条。
- **Q-230 修复审计 40 全部 12 条编号发现（实现完成，待所有者验收）**：
  - 图片缩略内存预算（Must 1）：宫格图片卡缩略缓存 `ImageThumbs` 补 `enforce_bounds`（条数 128 / 估算位图字节 64MB，超限按就绪序逐出最早条目，与 md 微缩同一模式）与解码在途窗口（≤8 线程）；补 8 条单测/Harness 测试（逐出顺序/字节记账/在途不逐/上限封顶）。此前同目录滚动 entries 只增不减（竖长图单张可达数十 MB），GB 级常驻直到切目录；设计稿「内存预算沿用缩略缓存上限」承诺兑现。
  - typeset 缩放基准统一（Should 2）：`Typography` 新增 `z()`（正文字号/标准字号 15，标准档=1.0），typeset 层 18 处局部装饰 `z = body.size/16.0` 统一改经 `z()`、代码卡胶囊与行内下划线 `/14.0` 按新代码默认 13 重定标——Phase-27 缩放基准只改了规格表，默认档装饰常量（表格块距/callout 内距/Mermaid 卡距等）曾整体隐性缩小 6.25%、与设计稿「标准档 z=1 保持现状」矛盾；两路审计子代理独立发现互证；新增 `z()` 基准一致性断言，依赖旧口径的 13 处测试断言按等比更新；`xtask selfcheck --shots` 视觉自查通过。
  - EXIF 方向（Should 4）：新增 `aimio-markdown::media::image::orientation`（手写最小 EXIF 读取，零新依赖）——JPEG 解码后按 orientation 2/3/4/6/8 转正像素与逻辑尺寸（缩放前应用，`ScaleTo` 目标按转正后宽高；5/7 transpose 类罕见不支持留档）；手机竖拍照片（orientation=6/8）此前在查看器与缩略图中横倒；9 条单测（双字节序 TIFF/四种旋转像素映射）+ 2 条端到端（Pillow 生成的 EXIF6 真 JPEG 经 CpuiCodec 解码转正 2×1→1×2）。
  - update 无代理直连超时（Should 3）：`fetch_latest_resilient` 的直连尝试超时改按 `proxy.is_some()` 分支——短超时只服务于「有代理可回退」的快探，无代理用户直连是唯一路径恢复默认 15s/30s（此前 4s/8s 会掐断慢速直连下原本能成功的检查）；补超时选择单测。
  - CLI `edit --in-place` 红线收口（Should 5）：写盘判定加 `state.changed`——只有真实生效的编辑才写回原文，零 op 时即便导出与原文不一致（roundtrip 不保真形态：setext 标题、连续空行压缩等）也不再静默改写（39 号 Should 4 残留收口）；复现测试（setext 原文零 op 不被改写）先红后绿。
  - 链接目标升级（Should 11）：正文相对链接指向应用内已开放格式（文本/代码/图片）改走应用内子窗口打开（与侧栏/宫格双击同口径），未开放格式（PDF 等）仍交系统默认程序；安全不变量保持——可执行类绝不进 LocalFile，应用内代码类脚本（bat/cmd/ps1/js）链接由「不响应/交系统」降险为只读查看器显示（不执行）；相关既有断言按新口径更新。
  - 护栏测试（Should 6 / Nice 9/10）：设计稿 Phase-28 D1 的「扩展名表 ↔ `file_kind`」漂移锁测试补齐（78 个开放扩展名逐项断言落对应大类）；`next-path --base` 非单路径组件拒绝与 `rows` 不存在工作区 warnings 两处 Q-222 修复补回归测试（顺带把 `valid_component` 注释如实化——Windows 11 放开保留名，`con` 类合法）；bridge 拖拽挂起闸补端到端测试（`engage_block_drag`/`release_block_drag` 测试钩子）。
  - 图片缩略每帧 stat 节流（Nice 12）：`ImageThumbs::render` 的 `fs::metadata` 重查至少间隔 1s（纯函数 `stamp_due` 单测），不再每帧对每张可见卡同步 stat。
  - 自验（2026-12-29）：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；全量 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1` **117 targets / 1385 passed / 0 failed / 1 ignored**（基线 1357 → 1385，+28 新测试）；`scripts/check-size` 通过（briefs/tmp/活文档 3 项既有提醒；EXIF 端到端测试外移 `md_base/exif_tests.rs` 后单文件回到 600 行内）；`scripts/check-secrets` 通过（396 文件）；`xtask selfcheck --shots` 通过（默认档表格块距/卡片几何目测正常）。无新增依赖（EXIF 手写解析）；roadmap §1.1 同步。**not run**：安装版重建（修复轮无 UI 新能力；所有者验收后按惯例重建）、`git push`。

### Added

- **Q-234 工作区详情首行调整（2026-12-29 所有者实机验收通过；安装版已重建）**：
  - 详情首行工作区名胶囊：徽标 + 名字 + `ChevronDown` 小三角组成胶囊，悬停/选中底色宽按名字实测宽计算（上限留出右侧工具区），不再铺满整行；小三角紧跟名字后（间隔 4），胶囊内右留白 8；长名字按上限截断。
  - 切换面板修正：左缘锚定胶囊左缘（`menu_system::dropdown_anchored`，`x = 行左 + 14`）；面板过滤当前详情工作区（`same_path`），仅剩当前工作区时不展开空面板。
  - 首行右侧工具区（三个 24 盒 `icon_button` 间距 2，**右缘 = 侧栏宽 − 14 与下面目录行高亮右缘右对齐**，点击不触发行激活/切换面板）：**刷新**（自绘 `refresh_button`，点击调用 `sidebar::refresh_workspace(root)` **只重扫当前工作区根并合并回填**：替换 `app.scanned` 中该根项、只清该根下 `dir_cache`/`sidebar_loaded`/节点快照，其他工作区不动；在途扫描时登记 `scan_pending` 落地后全量补扫。图标在扫描在途期间用 `motion::spin(ui, active)` **循环旋转不停**（0.6s/圈，`ui.elapsed()` 相位 + 每帧 `request_repaint`），扫描结束停在静止刷新形状，`reduce_motion` 不转；`active = app.scan_rx.is_some()` 经 `PaintContext.scanning` 传入）、**折叠所有目录**（`CollapseAll`，清掉当前工作区根及以下 `expanded`，详情树根铺开、所有子目录回到平铺根目录）、**三点菜单**（`More` 自绘三点，`Align::Start` **面板左缘对齐三点按钮左缘**弹出：新建文件 `FilePlus` / 新建文件夹 `FolderPlus` / 分隔线 / 复制当前目录路径 `Copy` / 从资源管理器打开 `ExternalLink`；分别复用 `MenuAction::NewDocument` / `NewFolder` / `CopyPath` / `Reveal`，作用当前工作区根目录）。
  - i18n（zh-CN/en-US）新增 `workspace-new-file` / `workspace-copy-dir-path` / `workspace-open-in-explorer` / `workspace-collapse-all`；刷新复用 `workspace-refresh`，更多复用 `menu-more`。
  - 拆分：扫描调度自 `sidebar/mod.rs` 拆到 `sidebar/scan.rs`（`rescan` / `refresh_workspace` / `start_scan` / `poll_scan`，`App` 新增 `scan_full` 瞬态字段）；文档：`icon-system.md` §2 补首行工具区口径；`motion-standards.md` §3 补刷新旋转预设行（扫描期间循环、结束停）。
  - 测试（2026-12-29）：`motion` 单测锁 `SPIN_SECONDS=0.6`；`tree_tests` 补 `pill` 断言；`reveal_tests` 详情首行选中底色采样改到胶囊内；`sidebar/scan.rs` 2 条 crate 内测试（单工作区刷新只合并目标根且保留其他工作区结果/缓存；注入在途 `scan_rx` 后刷新按钮持续循环旋转、扫描结束回静止）；`workspace_switcher` 3 条 Harness（圆点/徽标同色 + 面板过滤当前项/左缘=胶囊左缘 14/切换/关闭；长短名字胶囊宽度不同且不铺满；工具区右对齐目录行高亮右缘、折叠/三点菜单左对齐三点且四项齐全/新建文件夹落盘/新建文件草稿保存/刷新重扫）。自验：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；全工作区 118 个 lib/集成/文档测试 target **1400 passed / 1 failed / 1 ignored**（唯一 failed 为既有 `aimio-workspace` path 别名环境假设项，系统 temp 下复跑 `aimio-workspace --lib` **89 passed**）；`scripts/check-size` 通过（3 项既有提醒）、`scripts/check-secrets` 通过（401 文件）。验收（2026-12-29）：所有者实机验收通过；重建前复跑 fmt / clippy `-D warnings` / 全量 118 targets **1400 passed / 1 failed（既有 `aimio-workspace` path 别名环境项，系统 temp 下 `aimio-workspace --lib` 89 passed） / 1 ignored** / check-size（仅 briefs 1 项既有提醒）/ check-secrets（401 文件）；本地安装版重建：release 构建（4m53s）→ ISCC（4.344s）→ `dist\aimio-0.1.2-setup.exe` 8,528,690 B（0.1.2 未升；仅本地，未推送）。**not run**：push/发布。方案：[q-234-workspace-detail-header-pill-toolbar.md](docs/design/plans/q-234-workspace-detail-header-pill-toolbar.md)。
- **Q-233 工作区彩色标识与切换下拉（2026-12-29 所有者实机验收通过；安装版已随 Q-234 批次重建）**：
  - 工作区标识色：`Config.workspace_colors`（路径 → `#rrggbb`，`#[serde(default)]` 不升 FORMAT_VERSION）；添加工作区时随机生成低饱和彩色（H 0~360、S 0.38~0.52、L 0.42~0.52，`RandomState` 不新增依赖），启动 `normalize_and_save` 对旧配置缺色工作区补齐并写回，移除工作区清色（重新添加生成新色），路径移动/删除同步迁移/清理；查询按 `same_path` 容错，缺色渲染时按路径 FNV 确定性回退。纯逻辑 `aimio-workspace::workspace_color`（生成/补齐/清色/首字母），`Config::default` 外移到 `aimio-config/src/default.rs` 守 600 行。
  - 侧栏标识：资料库展开后的工作区行前改为 8×8 彩色圆点（居中 18px 图标槽）；工作区详情首行前改为 18×18 圆角彩色标（radius 4）内白色首字母（首个字母数字转大写，空→`?`，11px），行尾 `ChevronDown`（`ICON_SM`）提示可展开；两处同色。
  - 工作区切换下拉：点击/键盘激活详情首行，复用 `ui::menu_system::dropdown` 在行下方展开列出全部已添加工作区（`app.workspaces` 顺序），每项图标槽为同色 8×8 圆点 + 工作区名；选择另一工作区走 `open_workspace_detail` 切到该工作区详情页（左栏文件树 + 右栏宫格），同项仅关闭；外部点击/Esc 关闭、键盘上下游走/Enter/Space 选中沿用菜单系统。`Item` 新增 `MenuBadge::Dot`（`Item::dot(color)`）与圆点绘制；`OpenMenu.dropdown` 区分下拉与同一 trigger 上的右键菜单（避免互串）。
  - 测试：`workspace_color` 3 条单测（低饱和 hex / ensure 稳定与失效 / 首字母）、`boot::normalize_and_save_fills_workspace_colors_once`、`workspace_switcher` Harness 像素与交互全流程（圆点/徽标同色、下拉列出并切换、同项/Esc/外部点击）、`sidebar_tree` 对齐改按图标墨迹中心与 `gallery/roots_tests` 详情首行点击后 Esc 关闭面板；`fmt` / `clippy` / 全工作区 **1396 passed / 1 failed / 1 ignored**（118 个 lib/集成/文档测试 target；唯一 failed 为 `aimio-workspace` path 别名用例的环境 temp 假设，系统 temp 下复跑 `aimio-workspace --lib` **89 passed**）/ `scripts/check-size` 通过（3 项既有提醒）/ `scripts/check-secrets` 通过（400 文件）。验收（2026-12-29）：所有者实机验收通过（与 Q-231/232/234 同批）；安装版已随 Q-234 批次重建。**not run**：push/发布。方案：[q-233-workspace-color-badges-and-switcher.md](docs/design/plans/q-233-workspace-color-badges-and-switcher.md)。
- **Q-232 左上导航按钮组与页面历史（2026-12-29 所有者实机验收通过；安装版已随 Q-234 批次重建）**：
  - 左上固定按钮组排布改为 侧栏开关 / 主页 / 后退 / 前进（32×32 图标按钮，间距 4，左缘 12）：除设置页外任何页面常显（侧栏隐藏、只读查看器也显示）；侧栏收起时主区顶栏左侧内边距 52→160 为按钮组让位；设置页只保留侧栏开关（折叠设置导航），主页/后退/前进不显示（2026-12-29 所有者反馈修正）。
  - 按钮盒与悬停统一（2026-12-29 所有者反馈修正）：`toolbar_button`（32）/ `icon_button`（24）改走自绘盒（`icon_button_in`），与 `sidebar_toggle_button` 同盒同尺寸；悬停/按压底按 icon-system §2 用 `foreground` 6% / 10%（原官方 ghost 悬停 `muted` 在侧栏 muted 底与顶栏不可见，且 32 盒与自绘并存）；禁用态不上悬停底；同类图标按钮间距 4。
  - 「主页」移出侧栏分区列表（`RowKind::SectionHome` 移除，侧栏普通列表只剩「资料库」分区头；CLI `workspace rows` 不再输出 `section-home`）；主页按钮在主页时禁用，点击走既有 Switch 页面转场。
  - 应用内页面历史（`workspace/history.rs`，UI 瞬态不持久化）：快照 = 主页 / 资料库根视图 / 宫格目录（含工作区详情侧栏）/ 文档（含只读查看器与详情侧栏）/ 空态；每帧末尾观察当前状态自动记录（不在各入口埋点），后退/前进沿游标恢复并走页面转场（无历史时按钮禁用）；设置页不入历史；目标文档切换撞上未保存确认时挂起 pending，确认落地后再推进游标（取消则放弃）。
  - 动作注册：`aimio-actions` 新增 `nav-home` / `nav-back` / `nav-forward`（Group::App、默认未绑定、GuiOnly、Global；`action-standards.md` §5.1/§5.2 同步），`shortcuts_defs.rs` 同步枚举并接入全局动作分发（设置页屏蔽）；按钮 tooltip 走注册表 label + 已录制快捷键；i18n 新增 `nav-home`/`nav-back`/`nav-forward`。
  - 同步修复：译文缓存写失败弹窗缺文案/无路径/Windows 瞬态 `PermissionDenied` 见本页 Fixed 首条；`sidebar_tree` 详情页图标对齐用例在点击后移开指针（避免行程落在目录行触发悬停三角）；`aimio-actions` 测试外移到 `src/tests.rs`、左上按钮组外移到 `shell/nav_buttons.rs`（单文件 ≤600 行）。
  - 测试（2026-12-29）：`history.rs` 新增 3 条 Harness 用例（左上按钮常显与主页迁移、主页→根视图→详情→子目录→文档历史回退/前进含前进回文档同路径短路、设置页保留侧栏开关、隐藏主页/后退/前进且不入历史）；`title_bar_actions` 新增 1 条（四按钮同盒 32×32、间距 4、悬停底色可见）；`layout` / `input_and_dialogs` / `phase17_home_quick_open` / `sidebar_tree` / `gallery/memory.rs` / `gallery/roots_tests.rs` / `aimio-workspace::sidebar` / `aimio-cli domains` 按新入口同步；自验：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；全工作区 105 个 lib/集成 target **1391 passed / 1 failed（测试环境 temp 盘假设，非代码）/ 1 ignored**，该 1 项（`aimio-workspace` path 别名用例，假设 temp 在 `C:`）在系统 temp 复跑 `aimio-workspace --lib` **86 passed**；`scripts/check-size` 通过（3 项既有提醒）、`scripts/check-secrets` 通过（399 文件）。验收（2026-12-29）：所有者实机验收通过（与 Q-231/233/234 同批）；安装版已随 Q-234 批次重建。**not run**：push/发布。方案：[q-232-topbar-nav-buttons-and-history.md](docs/design/plans/q-232-topbar-nav-buttons-and-history.md)。
- **Q-231 侧栏交互改造（2026-12-29 所有者实机验收通过；安装版已随 Q-234 批次重建）**：
  - 资料库分区头展开/收叠触发收窄到首列小三角热区（图标槽约 18px 宽）：点击行本体只进资料库根视图，不再切换展开状态；行尾 `+`、右键与收起/展开动画不变；键盘 Enter/Space 同行本体（不 toggle）。
  - 资料库展开后**只列已添加的工作区名（文件树功能移除，无折叠/无文件子行）**；点工作区名进入该工作区详情页（与根视图点工作区卡片/列表行同一逻辑：右栏进该工作区宫格 + 左栏切详情侧栏）。普通资料库列表不再按需加载目录树数据；「定位到侧栏」改为进入目标工作区的详情侧栏并展开祖先链 + 选中 + 滚动。
  - 工作区详情页左栏文件树：左栏隐藏「主页 / 资料库」分区头，首行当前工作区名（无 chevron、悬停不换三角、不可折叠），其下直接铺开该工作区根目录树（根目录条目与工作区名同列不缩进、根层无引导竖线；根层不写 `expanded`、按需加载），子目录起每级 +16 且点击展开/收叠沿用现有树行语义；面包屑回「资料库」根视图、切主页、打开其他工作区或移除该工作区时退出（设置页往返保留）；详情模式下侧栏联动、侧栏树点击与打开文档更新选中/展开保持。行模型纯逻辑 `aimio-workspace::sidebar`：`build_rows` 仅分区头 + 工作区名列表（`RowKind::Workspace { root, label }`），`build_workspace_detail_rows` 负责详情文件树；CLI `workspace rows` 输出与规格同步（`rows` 只列工作区名、新行类型序列化）。新增模型单测 + Harness 行为测试（详情侧栏进入/根行不可折叠/子目录展开收叠/面包屑退出、资料库行本体 vs 小三角热区、工作区名点击进详情与列表无文件树），旧资料库树相关用例按新口径更新。
  - 自验（2026-12-29）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`aimio-workspace --lib` 86、`aimio-app --lib` 400、相关集成套件（layout 55 / sidebar_tree 2 / sidebar_standard 3 / gallery_list_view 6 / gallery_card_click 1 / title_bar_actions 2 / display_filter 3）与全工作区 105 个 lib/集成 target（1386 passed / 0 failed / 1 ignored，含 CLI 子进程套件）+ doctests；`scripts/check-size` 通过（3 项既有提醒）、`scripts/check-secrets` 通过（398 文件）。环境注：本机 target 下 exe 写系统 temp/仓库 tmp 被拒（PermissionDenied），全量用例复制 exe 到仓库根下 `target-scratch` 并以之为 TEMP/TMP 运行；`aimio-workspace` 路径别名 1 项假设系统 temp 在 `C:`，普通 temp 复跑 86 passed 全过。验收（2026-12-29）：所有者实机验收通过（与 Q-232/233/234 同批）；安装版已随 Q-234 批次重建。**not run**：push/发布。方案：[q-231-library-chevron-and-workspace-detail-sidebar.md](docs/design/plans/q-231-library-chevron-and-workspace-detail-sidebar.md)。
- **v0.1.2 发布（2026-12-29）**：自 v0.1.1 以来累计交付整合发布（正式版）：Phase-27 文档阅读偏好与字体切换（Q-225-A/B）、Q-226 代码块与 Mermaid 卡片统一、Phase-28 多格式内容查看（Q-227~229）、更新检测代理 403 修复与启动更新提示、Q-230 修复审计 40 全部 12 条 + CLI 小能力（`--paragraph-spacing` / `batch --summary`）；workspace 版本 0.1.1→0.1.2（`Cargo.toml` / `Cargo.lock` / exe 版本资源 0.1.2）。**发布日志机制上线**（所有者要求：每版发布编写发布日志，按新增项/修复项/优化项分节、按实际取舍）——`.github/release-notes/{tag}.md` 存在时 `release.yml` 用作 GitHub Release body，否则回落 `--generate-notes`；v0.1.2 起生效。本地门禁全绿（fmt / clippy / 全量 117 targets **1385 passed** / check-size / check-secrets；版本号变更零影响），本地安装版重建 `dist\aimio-0.1.2-setup.exe` 8,501,318 B（FileVersion/ProductVersion 0.1.2）。main CI run `52350886481` 全绿；tag `v0.1.2`（`f0b392f`）触发 release run `52353449424` 成功（10m52s）：[Aimio v0.1.2](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.2)（正式版，非 prerelease；body 为手写发布日志），资产 `aimio-0.1.2-setup.exe` 8,481,585 B，digest `sha256:e441e526470b53120f3351b38af276e84cbc7828d79a82a282e97ec363e3c541`。推送经本机代理 7897（直连 GitHub 持续 reset）。
- **Q-230 随修复轮的 CLI 小能力**：`layout`/`scene` 新增 `--paragraph-spacing`（0–24，schema 同步；与 app 预览同一 `from_reading_with_spacing`，此前段距恒 8 与预览几何不一致，块间距行为测试锁定）；`batch` 新增 `--summary`（JSONL 流末尾追加 `{requests,ok,failed}` 汇总行，`run_line` 布尔由此真正消费；默认流保持纯逐行）。报告：[40-ponytail-audit-2026-12-29.md](docs/design/research/40-ponytail-audit-2026-12-29.md)。

- **Phase-28 多格式内容查看（Q-227 格式模型与多格式浏览面 / Q-228 文本·代码只读查看器 / Q-229 图片只读查看器，2026-12-28 实现，2026-12-29 所有者实机验收通过，安装版已重建）**：
  - Q-227：`ContentFormat` 增 `Txt`/`Code`/`Image` 与设置分组 `FormatCategory::{Document, Code, Image}`（配置值 `md`/`txt`/`code`/`image`，扩展名表与 `of_path` 单一真源在 `aimio-config::display`）；`AVAILABLE` 四项、`DEFAULT_DISPLAY = [Md]`（全新/旧配置缺省只勾 `.md`）；`aimio-workspace` 扫描/快速打开收全部已开放格式、`filter::format_of` 转发 `of_path`、`dir_view` 节点版本 4→5 且摘要带 `by_format`/`count_for`（纸源 `first_doc` 只取 md）、`Document` 增 `Viewer { name }` 态；`aimio-gallery` 多格式卡片/列表（`file_display_name`：md 去后缀、其它保留全名；`entries_from_listing(..., formats)`/工作区根视图按所选格式过滤与计数、纸源/叠层只取 `.md`）；设置 › 显示改为摘要按钮 + 分类弹窗（`settings-display-formats`，三组勾选、空选提示、完成按钮，勾选即写配置并 `scan_epoch += 1`）；宫格图片卡后台解码缩略图（`gallery/thumb/image.rs`，`ScaleTo::Width(卡宽)`、缓存随 `ThumbStore`、失败/未就绪画图片占位），文本/代码用类型占位卡；系统「打开文件」对话框过滤器扩为已开放格式全集 + 所有文件（`FileRequest::OpenSupported`）；i18n zh-CN/en-US 文案同步。
  - Q-228：`aimio-workspace::viewer` 新增 `DocumentKind`/`document_kind`/`ViewerError`/`TEXT_VIEW_MAX_BYTES`（5 MiB）/`load_text_view`（严格 UTF-8、去 BOM、上限校验）；`aimio-editor` 高亮支持语言切换（`Highlights::sync_for`、`EditorState::highlight_language`/`set_highlight_language`，语言变化丢弃旧 token 整份重算）；app 新增 `workspace/viewer/`：`open_document`/`switch_to` 按 `document_kind` 分派（同路径短路对失败查看器不短路、切文档清理会话并关查找条）、后台读盘 + `ui.waker()` + 代次校验、文本查看器复用源码编辑器只读路径（行号/等宽/软折行/选区与复制/高亮/Ctrl+F 只读查找，不显示替换开关）、只读状态栏（只读 · N 行）、错误页（非 UTF-8/过大/读失败/解码失败 +「用默认程序打开」）；只读门控（顶栏去锁与翻译组、更多菜单仅「打开文件」、快捷键只放行打开/添加文件夹/侧栏/设置/文本查找、大纲不挂、不 dirty、标题无星号）。
  - Q-229：`aimio-markdown::media::image::viewer` 图片查看纯几何（`MIN_SCALE=0.1`/`MAX_SCALE=8.0`/`FIT_MARGIN=48`、`fit_scale`/`clamp_scale`/`wheel_scale`/`zoom_around`/`clamp_pan`/`image_rect` + 单测）；`aimio-workspace::viewer::load_image_view_bytes`（256 MiB 上限）；图片查看器页（后台读盘 + `decode_bytes_scaled_raw(..., ScaleTo::Edge(2560), &CpuiCodec)`、整页主题画布居中、初始适应窗口不放大、滚轮（以指针为锚）/`+`/`-` 缩放 10%~800%、`Ctrl+0`/`0`/双击复位、放大后按住拖动平移、GIF `GifPlayer` 播放且 `reduce_motion` 停首帧、只读状态栏 `只读 · 宽 × 高 · 缩放%`、错误页）；初始单档解码等偏差与取舍记设计稿 D10 实现后记与报告。
  - 测试与自验（2026-12-28）：新增 `aimio-app/tests/viewer.rs` 5 条（文本只读/复制/查找/高亮/切回 md；文本错误态；图片适应/缩放/边界/拖动/复位/小图；图片错误态；只读门控与恢复）、`display_filter.rs` 扩为设置弹窗交互 + 多格式宫格浏览；后端单测（config 格式表与默认、workspace `viewer`/scan/quick_open/dir_view、gallery 多格式与纸源、editor 语言切换、markdown 几何）与 CLI `domains.rs` 扫描口径更新。`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`cargo test --workspace --locked --offline --no-fail-fast` **117 targets / 1357 passed / 0 failed / 1 ignored**；`scripts/check-size` 通过（3 项既有提醒）；`scripts/check-secrets` 通过（395 文件）；`govern.py verify` 通过；A1~A12 自动验证项全过。
  - 验收与安装版（2026-12-29）：所有者实机验收通过（A1~A12 全过，含 UI 走查 L2）；`cargo build --release -p aimio --locked --offline`（3m55s，`target\release\aimio.exe` 22,766,592 B，2026-12-29 00:07:32）→ ISCC（4.229s）→ `dist\aimio-0.1.1-setup.exe` 8,497,720 B（2026-12-29 00:07:43；版本 0.1.1 未升；仅本地，未推送）；细节与逐场景结果见 [报告](docs/design/specs/phase-28/report.md)。
- **Phase-28 多格式内容查看立项（规划定稿，未实现，2026-12-28）**：首轮开放文本类（`.txt`/`.text`/`.log`/`.rst`/`.adoc`/`.org` 与常见代码/配置/数据扩展名）与图片类（`.png`/`.jpg`/`.jpeg`/`.webp`/`.gif`/`.svg`）只读查看；格式按类别建模（`md`/`txt`/`code`/`image`；文档类 / 代码类 / 图片类），默认显示只勾 `.md`，设置 › 显示升级为按钮 + 弹出分类勾选；图片卡显示缩略图、文本/代码用类型占位卡；非 Markdown 一律只读查看器；PDF 顺延下一轮独立评估。实现拆 Q-227（格式模型与多格式浏览面）、Q-228（文本/代码只读查看器）、Q-229（图片只读查看器）。方案：[phase-28-multi-format-viewing.md](docs/design/plans/phase-28-multi-format-viewing.md)；设计稿：[00-multi-format-viewing.md](docs/design/specs/phase-28/00-multi-format-viewing.md)；[ADR-0025](docs/design/adr/ADR-0025-multi-format-viewing-content-categories.md)。
- **Q-226 代码块与 Mermaid 卡片外观与交互统一（2026-12-28 所有者验收通过，安装版已重建）**：
  - 代码块折叠：顶栏语言名左侧新增折叠三角（展开 `ChevronDown` / 折叠 `ChevronRight`），折叠后只留顶栏一条（不排正文/行号/滚动区/文本叶，复制仍复制完整源码）；折叠/展开经 `ui::motion::fold`（`("code-fold", block.id)` 逐块 key、中途可反向、`reduce_motion` 直达终态），`BlockUiState.code_folded: u16` 量化进度进缓存键；`code_collapsed` 按文档会话保存、切文档重置；编辑页折叠移出块内光标，键盘进入折叠块自动展开；Mermaid 折叠同步收起源码卡。
  - 顶栏与按钮：去掉语言名/自动换行/复制的常态显示底色（`BlockChrome.fill: Option<Color>` 改 `None`），保留悬停底色 `code_pill_hover`（`hover_fill`；新增 `UiState.lang_hover`，阅读/编辑每帧经 `query::language_hover_at` 命中语言名，常态不画底色、悬停才画）；移除顶栏发丝分隔线；横向滚动/自动换行文案与图标互换（自动换行=`Text`+「自动换行」悬停显；横向滚动=`ArrowLeftRight`+「横向滚动」常显蓝色 `code_active_pill_ink`、无常态激活底）；复制成功=绿色 `Check`+「已复制」无常态底；a11y 标签随状态一致；删除不再消费的 `code_header_divider`、`code_active_pill_fill` 调色板字段。
  - 悬停焦点环：代码块/Mermaid 卡片新增 `LaidBlock.hover_ring`，场景按 `UiState.block_hover` 发射 1px 像素对齐圆角 `ui_accent` 发丝环，不重排不触发缓存 miss。
  - Mermaid 统一卡片（`typeset/diagram_card.rs` + `typeset/code_card.rs` 公共骨架）：预览/编辑/分栏/译文均渲染代码家族卡片（顶栏 `Mermaid` 语言名、折叠、自动换行/横向滚动、复制、放大显示 `CodeZoom`），编辑另保留源码按钮（展开时源码在图下方同卡内联展开，见下）；默认自动换行按列宽缩放适配，横向滚动按自然宽度并登记 `ScrollRegion`；放大复用共享 `open_media_zoom_in` 打开 lightbox；`finish_block_chrome` 跳过 Mermaid 自动媒体按钮、`query::media_hover_at` 跳过 Mermaid（悬停走块命中）；解析失败仍走原错误回退路径。
  - 验收反馈修正（2026-12-28）：① 编辑页 Mermaid 展开源码改为**同一卡片内联展开**——卡片向下扩大，图在上、源码在下，中间 1px 常规发丝分隔线（`code_border`，非蓝色）；整卡只有一个 `Border` 与等高的 `LaidBlock.hover_ring`（源码激活时外框整卡 accent，分隔线保持常规灰）；源码区复用 `layout_source_card(..., inline = true)`（只排文本/复制/关闭按钮与编辑映射，不画独立卡底/边框），`finish_block_chrome` 整体跳过 Mermaid 槽；app 编辑覆盖层跳过 Mermaid 媒体槽环，避免出现图中/源码两个蓝框。② 横向滚动容器口径修正：代码块 `ScrollRegion` 取「卡片正文整宽（含左右内边距）到卡片底（含 `code_bottom`）」，`content_w = code_left + line_w + code_right`，cpui 横滚条落在底部留白贴块下边、不再压最后一行代码；宽表块底预留 12px（条最宽 10 + 距边 2）滚动条区；规则记入 `layout-standards.md` §4 与 `visual-baseline.md`。
  - 核心/查询/测试：新增 `ActionKind::{CodeFold, CodeZoom}`；i18n 新增 `preview-code-fold`/`preview-code-unfold`/`preview-code-zoom`（zh/en）；新增核心测试 `crates/aimio-markdown/tests/q226_code_mermaid.rs`（无常态底色/悬停底色、文案图标互换、折叠进度高度与悬停环、Mermaid 卡片/横滚/折叠/内联源码/激活整卡外框、横滚容器贴卡片底与条下安全区、宽表预留条区）与 app Harness 测试（折叠动画中间帧/复制全文、`reduce_motion` 直切、语言名悬停、Mermaid 预览放大/折叠、编辑折叠光标与键盘展开、Mermaid 编辑折叠+顶栏按钮、展开源码同卡单框）；旧测试按新口径更新。
  - 自验（2026-12-28）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（1338 passed / 0 failed / 1 ignored）、`scripts/check-size`（通过；3 项既有提醒）、`scripts/check-secrets`（通过，391 文件）；离屏截图自查：编辑页 Mermaid 展开源码为单卡大蓝框 + 常规分隔线，预览代码块横滚条贴卡片底边不压末行。方案：[q-226-code-block-mermaid-chrome.md](docs/design/plans/q-226-code-block-mermaid-chrome.md)。
  - 验收与安装版：2026-12-28 所有者实机验收通过；`cargo build --release -p aimio --locked --offline`（4m03s）→ `ISCC.exe installer\aimio.iss`（5.093s）→ `dist\aimio-0.1.1-setup.exe` 8,501,150 B（`target\release\aimio.exe` 22,728,704 B；版本 0.1.1 未升；仅本地，未推送）。
- **Phase-27 外观 › 文档阅读偏好（Q-225-A/B，2026-12-28 所有者验收通过，安装版已重建）**：
  - Q-225-A：配置 `FORMAT_VERSION` 8（旧默认 `split`/`16`/`1.625` 迁到 `preview`/`15`/`1.4`，其它自定义值保留）；`DefaultLayout` 增 `Edit`（新文档解析就绪自动解锁所见即所得编辑页），默认 `Preview`；正文字号档位 小13/标准15/大17/特大19、行距 紧凑1.2/标准1.4/宽松1.6、新增段落间距 紧凑4/标准8/宽松12（均带自定义 `− 数值 +` 步进器，点自定义不改值并显示当前生效值）；缩放基准 `z = 字号/15`；段落间距进入核心布局缓存键；设置页「外观 › 文档」顺序按确认调整（默认显示 → 文档字体 → 代码字体 → 字号 → 行距 → 段落间距 → 正文宽度 → 其余）；zh-CN / en-US 文案同步；CLI schema 默认值同步为 15/1.4。
  - Q-225-B：代码默认规格参照 quiet-md 改为 13/20/字重 350（行内代码仍 0.875×正文，行号/语言胶囊/卡头规格不变）；新增文档字体/代码字体下拉（`reading_font` / `reading_code_font`，默认跟随主题；启动后台预扫 `installed_fonts()`，加载态禁用、限高滚动+搜索、别名/中文匹配、等宽排前并标注、`FontSpec::check` 校验不可用留在原值并提示、配置缺失回退跟随主题并提示）；`FontSet` 在 8 个 KaTeX 栈后追加文档栈 `Custom(8)` / 代码栈 `Custom(9)`，核心 `FontRole` 增 `Ui`/`Source`（行号/语言胶囊/按钮/公式 `\text`·`\mathsf`/Mermaid 指标走系统 UI，公式/Mermaid 源码框与 Definition 走系统等宽，源码编辑页不变）；`cpui` 快照最小桥接：`FontSet::MAX_STACKS` 8→10、`Context`/`Ui::set_fonts` 帧末 `Renderer::set_fonts` 并 `repaint`、runner 使全部共享字体渲染器失效重绘、cpui-test Harness 跟随、重导出 `installed_fonts`（已记 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 与上游候选）；`App::LayoutCache` 按 `FontSystem::revision()` 清排版/公式/图表缓存，预览/译文/编辑/多文档窗口即时重排。
  - 测试：新增 `settings::fonts` 6 项（加载/搜索/选择即时生效/不可用保留原值/缺失回退提示/设置页顺序/目录排序别名）、`preview::fonts` 3 项（栈顺序/缺失回退/运行时换字 Harness）、`md_base::cache` 字体 revision 失效 1 项；旧排版断言按 `z = 字号/15`、新默认布局与 21px 行高更新。自验：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（0 failed / 115 组 ok）、`scripts/check-size`、`scripts/check-secrets`、`govern.py verify` 全部通过。方案：[phase-27-document-appearance-prefs.md](docs/design/plans/phase-27-document-appearance-prefs.md)。
  - 验收与安装版：2026-12-28 所有者实机验收通过；`cargo build --release -p aimio --locked --offline`（4m20s）→ `ISCC.exe installer\aimio.iss`（4.41s）→ `dist\aimio-0.1.1-setup.exe` 8,490,647 B（`target\release\aimio.exe` 22,707,200 B；版本 0.1.1 未升；未推送）。
- **v0.1.1 发布（2026-12-28）**：自 v0.1.0 以来累计交付整合发布（正式版）：动作注册表与 CLI 主功能命令/域命令与 GUI bridge（Q-205-A/B、Q-206）、审计 39 修复（Q-222）、宫格返回重开同文档预览白屏修复、测试默认并行恢复（Q-223）、长函数与贴顶文件清理（Q-224）；workspace 版本 0.1.0→0.1.1（`Cargo.toml` / `Cargo.lock` / exe 版本资源 0.1.1）。main CI run `52210815813` 全绿（含默认并行 `cargo test --workspace --locked --no-fail-fast`，Q-223 并行 CI 首次验证）；首轮 CI 暴露 `aimio-workspace` 路径测试在 windows-latest 8.3 短名 TEMP 下的期望假设并修复（`7a67e3d`，经验 P-073）。tag `v0.1.1`（`df7ecae`→`7a67e3d`）触发 release run `52212161375` 成功：[Aimio v0.1.1](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)（正式版，非 prerelease），资产 `aimio-0.1.1-setup.exe` 8,424,027 B，digest `sha256:ad0dd38345a41d2e2526afabf8cbf09751058a328ec3addaf32e5679ba580d2e`。
- **Q-223 测试并行恢复（2026-12-28 所有者验收通过）**：
  - 复现与归类（三轮压测）：全量默认并行 15 轮复现 1 例 `list_page_snapshots_stay_list_for_workspace_and_roots`（diff=5272 px）；`aimio-app --lib --test-threads=64` 30 轮复现 `disjoint_window_cancels_the_stale_prefetch_thread`（19/30）、快照状态（5/30）与偶发 `0xc0000374` 堆损坏崩溃；12 核 CPU 忙循环加压复现 layout 4 条（editor_context_menu / outline_panel / outline_trigger / gallery_hover）与 source_editor 1 条。四类根因：① 转场快照槽 `SNAPSHOT` 是进程级 `Mutex`（局部测试锁覆盖不全）；② 未等真实后台（`settle` 只推虚拟时间、`common::wait_idle` 只看文档 pending，未含宫格根/目录、文件夹摘要、本地图片与缩略图预取；固定 2~5s 超时先到）；③ 测试自身时序假设（预取取消用例依赖真实线程在途与分步滚动相邻窗口相交）；④ 系统剪贴板跨线程读（同 P-049，多测试同时开菜单仍撞堆损坏）。
  - 修复：`gallery/snapshot.rs` 的 `SNAPSHOT` 改 `thread_local`，删除 `settings_transition_tests::LOCK` 与 `tests/layout.rs::TRANSITION_LOCK`，新增并发回归 `concurrent_page_snapshots_do_not_cross_talk`；`App::background_pending()`（文档 / 宫格根与目录 / 文件夹摘要 / 本地图片）+ `Offscreen::thumbnails_pending()`（预取在途），`tests/common::wait_idle` 与 `boot_offscreen::wait_idle` 统一等待真实后台，全仓 lib/集成 UI 测试初始 `Harness::with + settle` 改条件等待、固定短超时统一 `WAIT_MS=30s`，`gallery_card_click` 的 1400ms 固定睡眠改条件等待，`disjoint_window...` 空闲后注入占位在途通道并一步滚到底；系统剪贴板读取统一经 `ui::clipboard_text` 进程锁串行（`richtext/context_menu.rs`、`editor/commands.rs`）。`.github/workflows/ci.yml` test 步骤去掉 `--test-threads=1` 恢复默认并行。
  - 自验：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；默认并行全量连续 10 轮 115 targets **1312 passed / 0 failed / 1 ignored**（`tmp/q223-full-final-r1..10.log`）；`aimio-app --lib` 64 线程 30 轮 0 失败 0 崩溃（`tmp/q223-lib-stress64-fixed4.log`）；12 核忙循环加压 layout 5 轮 0 失败（`tmp/q223-burn-layout-fixed2.log`）；`scripts/check-size` / `scripts/check-secrets` 通过。**未跑**：GitHub CI 并行流水线（未 push，待所有者验收/推送后验证）。不改 exe 行为，按方案不重建安装版。经验：P-010 / P-049 增补。2026-12-28 所有者验收通过（验收时未 push）；2026-12-28 v0.1.1 发布时 CI 并行已通过（main CI run `52210815813`）。
- **Q-224 长函数清理（2026-12-28 所有者验收通过）**：
  - 重扫勘误（修正 raw string 误报）：非测试 `fn` ≥200 行 27 个；≥300 行 7 个（`tex/table.rs lookup` 488 保留既有长度豁免，其余 6 个全拆）；非测试文件 ≥590 行 9 个全外移留余量。另拆 4 个 200+ 余量函数（`typeset/inline_spans.rs build_spans`、`document/flow/list.rs outdent_item`、`document/edit/ops.rs apply_link`、`tex/parser/command.rs command_node`）。剩余 17 个 200~299 函数登记去向（roadmap §3.1 代码卫生行），留后续 Q 分批清理。
  - 拆分与外移：`typeset/code.rs layout_code` 拆为行循环/卡底/胶囊/卡头按钮；`typeset/blocks_table.rs` 的表格排版整段外移 `typeset/table_layout.rs`（`layout_table` 拆为单元格/行背景/单元格内容/复制按钮）；`richtext/mod.rs render` 外移 `richtext/render.rs`（preedit/布局/画布收尾/覆盖层）；`richtext/context_menu.rs render` 外移 `context_menu/menu.rs`（状态收集/菜单构建/命令执行）；`reading_base/overlay.rs layers` 拆为命中区与选择复制；`richtext/input.rs handle_input` 拆为指针/IME/按键并外移 `input/keys.rs`；贴顶文件外移：`app.rs` 的 `cpui::App` 实现→`app_runner.rs`、`dir_view.rs` 节点缓存→`dir_view/cache.rs`、`query/mod.rs` 命中/锚点→`query/page.rs`、`ui/menu_system.rs` 面板渲染→`menu_system_render.rs`、`document/history/mod.rs` 历史存储→`history/store.rs`、`document/model.rs` 的 `impl RichDoc`→`model/rich_doc.rs`。公开路径经 `pub use` / 原模块不变，行为等价。
  - 守卫与测试适配：`tests/structure_guard.rs`、`tests/q201_guard.rs` 的外移文件路径同步（断言未放宽）；修复 Q-223 放宽超时暴露的 `tests/layout.rs::translation_refills_translated_text` 时序假设（mock 翻译先于首帧完成时原文标签不再出现，改为等原文或译文任一标签）。
  - 自验：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；默认并行全量连续 3 轮 **1312 passed / 0 failed / 1 ignored**（`tmp/q224-final-r1..3.log`）；`scripts/check-size` / `scripts/check-secrets` / `govern.py verify` 通过；单源文件均在 600 行内。**not run**：安装版重建（方案约定，无 exe 行为变化）。经验：P-072。2026-12-28 所有者验收通过（封存，无安装版）。
- **Q-206 T2 域命令（`workspace` / `translate` / `settings`）与 T3 GUI-bridge（2026-12-27 所有者验收通过，安装版已重建）**：
  - `aimio-core workspace --input <dir|spec|-> [--action scan|rows|path|link|save-as|validate-name|next-path|targets]`：复用 `aimio-workspace` 公开入口做工作区扫描（树/计数/截断）、侧栏行（单目录或 JSON 规格 + 展开/格式过滤）、路径规则（`--root`/`--compare`）、链接解析（`resolve_link` + `open_target`）、文件动作计划（`save-as` / `validate-name` / `next-path` / `targets`）；全部只读，不创建/改名/移动/删除文件；目录缺失 `NOT_FOUND`、非目录/坏规格 `INVALID_INPUT`。
  - `aimio-core translate --input <md|-> [--action plan|render|export] [--cache <path>] [--view both|translation|source]`：复用 `aimio-translate` 公开切块/缓存计划/视图渲染/译文派生导出；`export` 收口译文派生文件（`derived_path` + 显式 `--output` 原子写且禁止指向原文件，纯译文文件配 `--format text`）；不调用 provider、不读环境凭据、无网络。
  - `aimio-core settings [--input <config.json>] [--action show|validate|path]`：新增 `aimio-config::Config::load_read_only`（同迁移/归一规则但绝不写回旧版本配置）；`show` 把 `providers[].api_key` 非空值替换为 `<redacted>` 并标 `api_key_set: true`；`validate` 不输出配置内容；`path` 不读文件；显式缺失 `NOT_FOUND`、坏 JSON/版本不符 `INVALID_INPUT`、`--input -` 拒绝；`--output` 禁止指向输入配置（`--output` 指向源/配置的校验抽为 `commands::ensure_output_not_source`，`export`/`translate`/`settings` 共用）。
  - T3 GUI-bridge：`aimio-actions::GUI_BRIDGE_ACTIONS`（`toggle-sidebar` / `settings` / `quick-open` / `layout-source` / `layout-split` / `layout-preview`，均 ⊆ `GuiOnly`）+ `is_gui_bridge`；`aimio-platform` 新增 bridge 消息前缀 `\u{1}bridge:<id>`、`Incoming.bridge`、`send_bridge_to_running`（空串/控制字符拒绝）；`aimio.exe --bridge <action-id>` 在已有实例运行时经 IPC 转发、无效 id 报错退出 2；app 新增 `pending_bridge` 队列与 `apply_pending_bridge`（每帧消费，投递到落点会话）；`save`/`save-as`/`open-file`/`add-folder`/`new-document` 保持纯 GUI-only 不桥接。
  - 自描述与文档：`COMMAND_DOCS` 18 命令、三命令 input/output schema、`capabilities.features`（`workspace-scan-rows-path` / `translate-units-cache-export` / `settings-config-validate`）与 `security.writes`、`HELP_TEXT`、`crates/aimio-cli/README.md`、`aimio-actions` / `aimio-platform` / `aimio-config` README、动作标准 §5/§6/§7（§5.2 加 GUI-bridge 列）、Phase-25 方案 §8、roadmap 同步。
  - 守卫/测试：`crates/aimio-cli/tests/domains.rs` 5 条（workspace 扫描/路径/链接、rows/文件计划、translate plan/render/export、settings 脱敏只读、capabilities/schema/help + 注册表 Core 命令 ⊆ 命令表）；`aimio-actions` 文档矩阵守卫（解析 §5.1/§5.2 比对 id 与 CLI 列）+ bridge 白名单 ⊆ GuiOnly；`aimio-platform` bridge 分类/发送测试；`aimio-app` `single_instance` bridge 分派覆盖白名单与路由测试；`aimio-config/tests/load_read_only.rs` 只读迁移测试；`tests/cli.rs` 命令清单/计数 18。
  - 自验（2026-12-27）：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test -p aimio-cli` 20 passed（cli 6 + dependency_guard 2 + domains 5 + edit_export_batch 7）；`cargo test -p aimio-actions` 6 passed；`cargo test -p aimio-platform` 5 passed（lib 3 + dependency_guard 2）；`cargo test -p aimio-config --test load_read_only` 1 passed；全量 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1` 114 targets **1295 passed / 0 failed / 1 ignored**（`tmp/q206-test.log`）；`scripts/check-size --quiet` 通过（2 项既有提醒：briefs、tmp）；`scripts/check-secrets --quiet` 通过；`govern.py verify` 全部通过。
  - 安装版（2026-12-27 验收后重建）：`cargo build --release -p aimio --locked --offline`（4m07s，`target\release\aimio.exe` 22,321,152 B，23:32:58）→ `ISCC.exe installer\aimio.iss`（4.281s）→ `dist\aimio-0.1.0-setup.exe`（8,435,525 B，23:33:08）；版本 0.1.0 未升。
- **Q-205-B CLI 主功能命令化（2026-12-27 所有者验收通过）**：
  - `aimio-core edit --input <md|-> --ops <json|-> [--in-place]`：顺序应用 JSON ops（`replace_all` / `toggle_format` / `set_link` / `apply_link` / `insert_text` / `delete_selection` / `paste` / `set_block_kind` / `move_block` / `delete_block` / `block_markdown` / `edit_source_block` / `set_code_language` / `set_callout_head` / `table_edit`），复用 `aimio-markdown::document` 公开编辑事务；位置协议 `{block, offset, children?, cell?}` + `selection{anchor,caret}`；JSON 输出 `data.{changed,ops_applied,markdown,results,block_count,semantic_hash,in_place}`，`--format text` 输出纯 Markdown；`--in-place` 原子写回输入文件（保留末尾换行，与 stdin/`--output` 互斥），失败 op 立即返回带 `op_index`/`op`/`applied_before` 的稳定错误且不写盘；`--ops -` 支持 stdin。
  - `aimio-core export --input <md|-> --to <markdown|text|html>`：后端新增 `aimio-markdown::document::{export_plain_text, export_html}`（`document/export_text.rs`，纯逻辑归后端，不读 AST）；输出规范化 Markdown / 可读纯文本 / 语义化 HTML 片段；`--output` 原子写派生文件并拒绝指向原输入文件；`--format text` 输出派生内容。
  - `aimio-core batch --input <jsonl|->`：每行 `{"id","command","args"}` → 每行一个响应 envelope（`id` 在最前）；`args` 布尔 `true` 转 flag、`false`/`null` 省略、对象/数组序列化为 JSON 字符串；复用既有 `dispatch`，坏行/未知命令/失败命令逐行隔离；默认且仅支持 `--format jsonl`，支持 `--output` 原子写。
  - 自描述与文档：`commands/schema.rs` 拆为 `commands/schema/{mod,input,output}.rs`；`COMMAND_DOCS` 15 命令（新增 `edit`/`export`/`batch`）、input/output schema、`capabilities.features`（`edit-ops`/`export-markdown-text-html`/`batch-jsonl`）与 `security.writes`、`HELP_TEXT`、`crates/aimio-cli/README.md`、动作标准 §5/§7、Phase-25 方案 §7（Q-205-B 追加方案，不另立文档）同步；`Cargo.lock` 无变更、无新增依赖。
  - 测试：`crates/aimio-cli/tests/edit_export_batch.rs` 7 条（edit 序列/行内与块操作/源码·表格·callout/写入边界与失败原子性/export 三格式与源保护/batch 隔离/schema·能力·help）；`aimio-markdown::document::export_text` 单测 2 条；`tests/cli.rs` 更新命令清单与 schema 计数 15。
  - 自验（2026-12-27）：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test -p aimio-cli` 15 passed；全量 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1` 112 targets **1286 passed / 0 failed / 1 ignored**（`tmp/q205b-test.log`）；`scripts/check-size --quiet` 通过（2 项既有提醒：briefs、tmp）；`scripts/check-secrets --quiet` 通过（383 文件）；`govern.py verify` 全部通过。
  - 验收：2026-12-27 所有者验收通过；CLI（`aimio-core`）不随 GUI 安装包分发，安装版已随同批 Q-206 验收重建。
- **Q-205-A 动作注册表统一（2026-12-27 所有者验收通过；按所有者要求暂不构建安装版）**：
  - 新 crate `aimio-actions`（零依赖、零 UI、零 IO）：`ACTIONS` 为动作唯一真源，字段含 `id`（小写连字符）/ `label`（i18n key）/ `group` / `default` / `cli`（`Core(命令名)` 或 `GuiOnly(理由)`）/ `gate`，附 `action` / `specs_in_group` / `canonical_id` 查询；单测覆盖 id 唯一与连字符、默认键位不冲突、分组覆盖、旧下划线 id 归一。
  - app 同源：`shell/shortcuts_defs.rs` 保留 `cpui::actions!` 生成的 `Action` 枚举作 keymap 类型句柄（测试锁定与注册表一一对应），`DEFS`/`Def` 删除、快捷键页与键位查询直接消费 `ACTIONS`；更多菜单、块菜单、源码/富文本右键菜单、顶栏/侧栏/首页提示的键位查询与静态标签改为注册表取（`shortcuts::label` 统一取显示名）。
  - 动作 id 统一连字符（配置覆盖键如 `save-as` / `block-move-up`）；`aimio-config` 新增 `Config::normalize_shortcut_ids` 在读取与写盘时把旧下划线键归一为连字符（新旧键并存新键优先，其余项保留），v0.1.0 用户录制升级不丢。
  - 补齐四个可录制动作（默认空、Document 组、快捷键页可见可录制）：`export-translation`（导出译文）、`export-to`（导出到…）、`block-delete`（删除块）、`block-copy-markdown`（复制 Markdown）；`handle_actions` 接通导出与块级快捷键（块快捷键仅富文本编辑页聚焦时对光标顶层块生效，与块菜单共用 `run_delete_block` / `run_copy_block_markdown`）。
  - CLI 分类预登记 + T3 GUI-only 登记表：`action-standards.md` §5 重写为逐动作覆盖矩阵（默认键位 / gate / CLI 分类）与 T3 GUI-only 登记表（11 个窗口态动作）；`edit` / `export` 为 Q-205-B 目标，`translate` 为 Q-206 目标，`scene`（find）为 T0 已有入口。
  - 守卫/测试：`aimio-actions` 单测；`shortcuts_defs::tests::action_enum_matches_the_registry_one_to_one`；`shortcuts_tests` 新增四个新动作注册/可录制断言并统一连字符 id；`aimio-config` 旧下划线键加载/写回测试；`structure_guard::action_ids_used_in_menus_and_shortcuts_exist_in_registry` 锁定菜单/快捷键查询字面量必须是注册表 id；`tests/action_registry.rs` 断言设置 › 快捷键页显示四个新动作；`Cargo.lock` 仅新增 workspace 成员 `aimio-actions`，无新增第三方依赖。
  - 方案：[phase-25-action-registry.md](docs/design/plans/phase-25-action-registry.md)；文档：动作标准 §1/§2/§5/§6/§7、`crates/aimio-actions/README.md`、根 `AGENTS.md` 仓库地图、架构总览同步。
  - 自验（2026-12-27）：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1` 111 targets **1277 passed / 0 failed / 1 ignored**（`tmp/q205a-test2.log`）；`scripts/check-size --quiet` 通过（2 项既有提醒：briefs 82>30、tmp >20）；`scripts/check-secrets --quiet` 通过（383 文件）；`govern.py verify` 全部通过（残留/占位符/断链 0）。实机快捷键页与菜单目测未做（快捷键页四新动作由 offscreen 测试锁定，待所有者按 standards/10 走查）。
- **Q-221 正名 Aimio、关于页应用内更新接线与 v0.1.0 测试版发布（2026-12-27）**：
  - 应用身份：exe 产物 `aimio.exe`（bin 名 `aimio`，`ProductName`/`FileDescription` = Aimio）；窗口标题与主页品牌 `Aimio`；配置/缓存目录 `%APPDATA%\Aimio`（XDG `aimio`）；env 前缀 `AIMIO_*`；单实例管道 `Aimio-single-instance`；`AppUserModelID` = Aimio；品牌资产 `assets/brand/aimio.{ico,png,svg}`。
  - 安装器：`installer/aimio.iss`（沿用原 Aimio 身份：AppId / `{autopf}\Aimio` / 显示名 Aimio / `.md` 关联 `Aimio.md`），产物 `dist/aimio-{版本}-setup.exe`，与更新通道资产约定一致。
  - 应用内更新：设置 › 关于加入「应用更新」卡；`aimio-update` 提供默认下载目录 `%TEMP%\Aimio-update`，更新源查询 `GET /releases?per_page=10`（跳过 draft，含 prerelease，按版本号取最高——`/releases/latest` 会排除 prerelease 导致测试版渠道不可用）；app 新增 `settings/update` 状态机与后台线程 + mpsc + Waker：启动自动检查（release、开启 `auto_check`、非 mock）/ 手动检查重试 / 下载进度 / 下载完成 / 立即安装并重启（有未保存修改时拒绝）/ 失败提示；取消下载回落可用版本。复用已有 i18n 文案，无新增依赖。
  - CI/发布：`.github/workflows/ci.yml` 改 `windows-latest` 跑全门禁五连（test 串行 `--test-threads=1`）；新增 `.github/workflows/release.yml`，push tag `v*` 构建 release + Inno 安装包并发布 GitHub Release；v0.1.0 标 prerelease（测试版）。CI run `52101149956` 全绿；tag `v0.1.0` → `8ff4550`，Release run `52102321788` 成功：[Aimio v0.1.0 测试版](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.0)（prerelease，标题含测试版），资产 `aimio-0.1.0-setup.exe` 8,414,377 B，digest `sha256:5226d6947b23f8ca34e7d500c09a6f7567f90a7aea73310358a5a97447095480`。
  - 发布链路修复：`aimio-update` 更新源改用发布列表（含 prerelease）；`harvest_dir_load` 先清理已完成句柄再统一收割结果（修复慢盘上结果送入通道后随通道丢弃、宫格目录永不加载的竞态）并每帧 `poll_dir_load`；`aimio-workspace::workspace_root_for_original` + `gallery::open` 兜底解析 Windows 8.3 短路径/路径别名（CI 的 `RUNNER~1` 临时目录）；测试固定中文 locale、隔离 SVG 缓存用例、面包屑测试点 `Role::Link` 命中区并推进虚拟时钟；新增 `Offscreen::gallery_debug_state()` 诊断钩子。
  - 文档：新增 [ADR-0024](docs/design/adr/ADR-0024-rename-aimio-and-release-channel.md)；README/AGENTS/架构/规范/UI 文档与 roadmap 同步；`crates/aimio-update/README.md` 同步列表接口；旧 `%APPDATA%\Aimio-MD` 不迁移。
  - 自验：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1`（1268 passed / 0 failed / 1 ignored；并在短名 `%TEMP%` 模拟 CI 下复跑通过）、`check-size`（2 项既有提醒）、`check-secrets` 通过；新增 `settings_update` 状态判定单测 4 条、更新列表解析 3 条、目录收割/路径别名回归 2 条；联网调用 `fetch_latest` 实测解析到 v0.1.0 资产与 digest。
- **Q-220 交互与视觉反馈修复（2026-12-27 验收通过，安装版已重建）**：
  - 验收与安装版：2026-12-27 所有者验收通过（含后续补齐所见即所得光标按落点字号自适应高度）；`cargo build --release -p aimio --locked --offline`（3m46s）→ `ISCC.exe installer\aimio-md.iss`（4.16s）→ `dist\aimio-md-0.1.0-setup.exe` 8,384,761 B（`target\release\aimio-md.exe` 22,093,312 B，0.1.0 未升）。
  - 悬停气泡收口：移除侧栏/文件树、资料库列表行、大纲目录栏、面包屑（宫格与文档顶栏）、设置页说明/状态/路径/模型/供应商/快捷键与「启动时打开」/免费源/模型商下拉的到达式 tooltip；仅保留图标按钮与链接悬停气泡、查找条提示；移除 `truncated_text_keeps_full_tooltip` 守卫并同步组件/布局规范。
  - 编辑器光标：富文本光标竖条按落点文字实际字号（标题/正文/代码各自字号，`query::caret_font_size`）取字高并随游走弹簧过渡高度，在行盒内垂直居中；源码与富文本游走弹簧改为 `motion::caret_spring()`（临界阻尼、频率 45）；目标位移/重新聚焦重置闪烁相位，游走期间保持可见。
  - 菜单/面板高亮：菜单面板高亮块改 28 高、上下各留 1、左对齐内容列，修正高亮比文字偏上 4px；「启动时打开」下拉改标准菜单项；免费源/模型商自绘下拉、资料库列表行悬停、目录面板当前项补共享高亮块游走。
  - 源码页：文字/行号在行高内垂直居中；光标与排版测量改用字体真实 `metrics.cell`（不再按物理像素取整），消除光标压字漂移。
  - 侧栏展开/收起图标外框 18×14 → 16×14；资料库根目录宫格/列表显示菜单隐藏「文件夹优先」「仅此文件夹」及二级面板（进入工作区恢复）。
  - 自验：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、全量 `cargo test --workspace --locked --offline --no-fail-fast`（1259 passed / 0 failed / 1 ignored，`target\test-out-q220.txt`）、`check-size`（2 项既有提醒）、`check-secrets`（380 文件）通过；新增根视图菜单、品牌下拉、列表悬停游走、光标字号核心测试。方案：[q-220-ui-interaction-polish.md](docs/design/plans/q-220-ui-interaction-polish.md)；roadmap §1.1/§4 同步。
- **Q-222 修复审计 39 全部 20 条编号发现与未编号小项（2026-12-28 验收通过，安装版已重建）**：
  - 验收与安装版：2026-12-28 所有者验收通过；`cargo build --release -p aimio --locked --offline`（4m00s）→ `ISCC.exe installer\aimio.iss`（5.078s）→ `dist\aimio-0.1.0-setup.exe` 8,437,220 B（`target\release\aimio.exe` 22,321,664 B，0.1.0 未升）；Q-222 封存。
  - 数据安全（Must 1）：应用内更新「安装」的脏检查从主窗口扩展到全部文档子窗口（`any_unsaved`：任一 `doc_windows.sessions` 有未保存编辑即拒绝安装并提示）——cpui `Ui::quit()` 是硬退（`event_loop.exit()`）不走关窗确认，原守卫只查主窗口会静默丢子窗口未保存编辑；补多窗口 dirty 守卫测试。
  - 更新下载：接通「取消下载」按钮（`CancelToken` 存入 `UpdateUi`，下载中可取消并回落可用版本；迟到的旧 Cancelled 不打断新一轮下载）；下载完成的大小改在后台线程取好随结果带回，收割帧不再做 `fs::metadata` IO；删除零写入点的 `UpdateSettings::skip_version` 字段（旧配置里的该键按未知字段忽略、写盘自然消失）与 9 个零引用文案 key（更新对话框 7 + downloaded-ready/no-notes），`settings-update-cancel-download` 从死 key 转活。
  - CLI 写盘与脱敏（Should 2/3/4）：`envelope::atomic_write` 删自造实现改转发 `aimio_config::write_atomic`（临时名 `.aimio-tmp` 可被启动清扫识别、rename 前 fsync、父目录自动创建，写原文共同路径与 GUI 同强度）；`settings show` 的 `redact` 补代理 userinfo 打码（`socks5://user:pass@host` → `socks5://<redacted>@host`，无 userinfo 原样）；`edit --in-place` 零改动不重写原文（内容逐字节一致时不动 mtime）、`--output` 接入 `ensure_output_not_source`（不得指回源文件）、in-place 与 `--output` 共用同一份按源末尾换行补全的写盘文本。
  - bridge（Should 5/6/7）：`--bridge` 转发失败立即报错退出 2，不再落 focus/notify 链（那会拉前台+弹「已在运行」+以 0 谎报成功）；`apply_pending_bridge` 消费端复用本地键两道闸（拖拽排序整队挂起、quick-open 弹层打开只消费 quick-open 其余挂起留下帧）；`--bridge` 校验抽 `validate_bridge_args` 纯函数（白名单六动作通过、写盘动作与未知 id 拒绝），新增 `tests/bridge.rs` 5 条端到端（toggle-sidebar/quick-open/三 layout/非法 id 丢弃/弹层挂起闸）。
  - 路径与更新（Should 8/9/10）：工作区根匹配排序 key 统一为剥 `\\?\` 前缀长度（canonicalize 虚增 4 字符曾使浅在线根翻转判胜离线深根，补在线/离线一致性与嵌套根三入口测试）；`workspace_root_for_original` 补单测（别名拼写原样返回/不可达根跳过/不可解析路径 None——8.3 短名修复核心此前零护栏）；update tag 不可解析分支改报 `NoInstallerAsset`（不再误导为缺 `tag_name`）并补怪异 tag 跳过测试。
  - Nice 批量：键位冲突守卫 `mod-` 归一 `ctrl-`（同义写法判同键，改名 `normalized_shortcut_shape`）；删除零接线的 `HtmlCache`（模块注释如实化，structure_guard 改锁 `blocks_of`）；`EditPlan::doc_hash` 公开化，CLI op 循环每 op 3 次全文档 `semantic_hash` 降到 0 次自算；`set_callout_head` 的 `kind` 省略即清除 callout、新增 `toggle_task` op（后端能力接入 op 集）；batch 删除永不输出的 summary data、失败判定改 `run_line` 返回布尔（除根字符串匹配）。
  - 未编号小项：`next-path --base` 接 `valid_component` 校验（计划路径不得越出目录）；`workspace rows` 对不存在的工作区路径补 warnings（行为保持 GUI 空行口径）；`table_edit` 行列越界诚实报错（删 `usize::MAX` 死防御）；删除线注释键位改真源 `Ctrl+Shift+D`；`same_spelling` 注明 ASCII 折叠在大小写敏感 FS 的方向安全多拒；`export_text` 补代码块转义/引用/任务列表断言。
  - 自验（2026-12-28）：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；全量 `cargo test --workspace --offline -- --test-threads=1` 115 targets **1310 passed / 0 failed / 1 ignored**（`tmp/q222-test.log`，基线 1295 → 1310）；`check-size` 通过（briefs 82>30、tmp 312>20 既有提醒）；`check-secrets` 通过（384 文件）。无新增依赖。报告：[39-ponytail-audit-2026-12-27.md](docs/design/research/39-ponytail-audit-2026-12-27.md)；roadmap §1.1 同步。
- **Q-219 修复审计 38 全部发现（2026-12-27 验收通过，安装版已重建）**：
  - 验收与安装版：2026-12-27 所有者验收通过；`cargo build --release -p aimio --locked --offline`（3m51s）→ `ISCC.exe installer\aimio-md.iss`（4.589s）→ `dist\aimio-md-0.1.0-setup.exe` 8,382,070 B（`target\release\aimio-md.exe` 22,073,344 B，0.1.0 未升）。
  - 编辑页每帧成本：`richtext/blocks.rs` 折叠源码块判断改收 `&BlockKind`，`media_reveals` 遍历不再逐块 `find_block`（O(N²)→O(N)）；`richtext/find.rs` 查找高亮帧首建块 id→(top,bottom) 表，按块几何预筛视口外命中（省 `path.clone()` 与量测），`tests_m1a` 补视口外裁剪断言。
  - 数据安全：`aimio-workspace::document` 补 `modified_since` 拒绝正例测试（载入后 `set_modified` 改 mtime → true）。
  - 清理：`preview/document_theme.rs` 的 `DocumentColors` 只保留实际读取的 8 个字段（删零读镜像字段与 `#[allow(dead_code)]`，同步测试断言，删测试辅助 `md_base::core_color`）；`aimio-markdown` 删 5 个零调用导出（`decode_bytes`、`RemoteImageService::is_pending`、`ImageCache::local_entry`、`LayoutCache::{math_cache,diagram_cache}`）。
  - 路径口径单一化：`fold_path_text`/`folded_path` 合并为 `aimio_translate::folded_path`（保留原大小写）；新增 `aimio_translate::{same_spelling, same_path_resolved}`（归一 + canonicalize 兜底，`None == None` 不判同），gallery `same_path` 与 translate 导出改引共享实现；workspace 无 IO `same_path` 保留并注释区分；`workspace_root_for`/`workspace_root_for_normalized` 抽共享 `longest_root` 骨架。依赖方向为 workspace→translate，故共享实现落 translate、workspace 重导出（审计建议放 workspace 会成环）。
  - Nice：`aimio-config::GallerySettings::set_accessed_at` 加半年过期 + 200 条上限；`aimio-update::download` 下载前清扫该资产遗留 `.part-*` 半成品；`aimio-app::bg_pool` panic 时 `eprintln!` 留痕（消息提取单测）。
  - 未编号小项：带掉两处低风险每帧分配——编辑器右键菜单未打开时不再每帧构建菜单项与文案（`menu_system::context_would_open` 提前返回）；列表行每帧时间文本只算一次，渲染时间列与全文 tooltip 共用。其余（侧栏行模型每帧重建、`ui_signature`、`byte_to_anchor`、`locale` TODO、`projection.rs` 参数 struct）按审计 38 结论保留不动 / 知情决策 / 留单独 Q。
  - 自验：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test --workspace --locked --offline --no-fail-fast` 107 targets 1257 passed / 0 failed / 1 ignored（`target\test-out-219c.txt`；首轮并行 `source_editor` 光标游走偶发失败单跑通过，复跑全量通过，已记 roadmap §3.1）；`check-size`、`check-secrets` 见 CONTEXT 记录。无新增依赖。报告：[38-ponytail-audit-2026-12-27.md](docs/design/research/38-ponytail-audit-2026-12-27.md)；roadmap §1.1/§4 同步。
- **Q-218 修复审计 37 可删/可简化项（2026-12-27 验收通过，安装版已重建）**：
  - 验收与安装版：2026-12-27 所有者验收通过；`cargo build --release -p aimio --locked --offline`（3m56s）→ `ISCC.exe installer\aimio-md.iss`（4.539s）→ `dist\aimio-md-0.1.0-setup.exe` 8,378,659 B（`target\release\aimio-md.exe` 22,056,960 B，0.1.0 未升）。
  - 删除留档原型：`crates/aimio-app/examples/wysiwyg_lab/`（`main.rs` 1640 + `layout.rs` 466 行）与 `examples/motion_lab.rs`（567 行）；全仓无引用，历史可由 git 取回。
  - 依赖收紧：`crates/aimio-app/Cargo.toml` 删 `cpui-icons`（源码零引用）、`icu_segmenter`、`unicode-segmentation`（仅原型用；workspace 声明仍供 `aimio-markdown`）；根 `Cargo.toml` 同步删 `cpui-icons` 声明；`Cargo.lock` 更新；无新增依赖。
  - `workspace/path_norm.rs` 整文件下沉 `aimio-workspace::path`：新增 `path_starts_with`/`relative_under`/`workspace_root_for_normalized`（复用 `aimio_translate::normalized_path_text`，不做 IO）；app 重导出保留原签名，调用点零改动；归一化测试随迁。
  - `preview/diagram_theme.rs` 整文件删除（`DocumentColors.diagram`/`diagram_colors`、`CalloutTone`/`callout_tone` 及相关测试一并删除）；`preview/mod.rs` 同步。
  - `ui/motion/mod.rs` 收口：`panel` 与 `fold` 合并为 `fold`；删 `glide`/`snap_glide`（唯一调用点直调 `ui.spring`/`ui.snap_spring`）；`scroll_jump`/`scroll_follow` 合并为 `scroll(ui,key,follow)`；删恒等映射 `quick_seconds`/`panel_seconds` 与对应测试。同步 `docs/design/ui/motion-standards.md`、`docs/architecture/03-motion-library.md`、`tests/q201_guard.rs`。
  - `aimio-workspace/src/path.rs`：`normalize_config_paths` 三段同构循环抽私有 `dedupe_paths<T: Clone>` helper。
  - `ui/menu_system_controls.rs`：`OpenMenu` 三处 14 字段字面量抽私有 `opened` helper；`ui/anchor_overlay.rs`：枚举 derive `Hash` 直接作 key，删 `motion_key`；`richtext/state.rs`/`richtext/mod.rs`：删只写不读的 `style_key`；`aimio-config`：删 `ConfigV1.version`、`LegacyConfig.version` 及默认值初始化（迁移按 JSON `value.get("version")` 分派不变）；`settings/nav.rs`：循环直接 `section.label()`；`aimio-workspace/src/quick_open.rs`：改 `std::iter::once(...).collect()` 去 `single_range_in_vec_init` allow；`richtext/links.rs` 两处命中包围盒循环改迭代器归约。
  - 未做：编号 12 `crates/aimio-translate/src/projection.rs` 的 `project_translation`(7 参)/`project_blocks`(8 参) 参数收 struct（Nice/可选，签名牵连 app/translate 调用与测试，留待单独 Q）。
  - 自验：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test --workspace --locked --offline` 107 targets 1254 passed / 0 failed / 1 ignored（`target\test-out.txt`）；`check-size` 通过（2 项既有提醒：briefs 82>30、tmp 289>20）；`check-secrets` 通过（378 文件）。实测代码 diff（不含文档）：41 个文件 +227 / -3226 行，-3 直接依赖。报告：[37-ponytail-audit-2026-12-27.md](docs/design/research/37-ponytail-audit-2026-12-27.md)；roadmap §1.1/§4 同步。
- **Q-204-K 组件阶梯逐项评估与原生控件无障碍名称收口（2026-12-27 实现完成、已验收）**：
  - 验收与安装版：2026-12-27 所有者全部验收通过（Q-204-F~K）；安装版重建 `dist\aimio-md-0.1.0-setup.exe` 8,384,366 B（`target\release\aimio-md.exe` 22,066,688 B，0.1.0 未升）。
  - 评估结论（方案 §2）：G-02 焦点环原生经 theme 达标（新增原生开关像素断言）；G-03 行布局设置页统一 `setting_row` 达标；G-04 按钮原生经 theme 达标、弹层页脚 ghost 取消 + primary 保存、不新建包装入口；G-06 补齐空文本原生开关/下拉的 `aria_label` + 语句级守卫；分段/tab 官方自带滑条不重复接；SideSheet 无使用场景不建统一组件（保留 §5 规格）。
  - `settings/mod.rs`：语言 select 与 hide-sidebar/reduce-motion/scroll-sync/status-bar 四个开关加 `aria_label`。`settings/settings_editor_models.rs`：模型开关加 `aria_label(name.clone())`。`settings/settings_provider.rs`：供应商开关加 `aria_label(title.clone())`。`settings/settings_proxy.rs`：代理开关加 `aria_label(t!("settings-proxy-enabled"))`。`settings/settings_translation.rs`：翻译模型 select 加 `aria_label(label)`、disable-reasoning 开关加 `aria_label(t!("settings-disable-reasoning"))`。`settings/nav.rs`：拆出 `nav_column`（`mod.rs` 加标签后 605 行超过 600 硬上限，拆出后 518 行，行为不变）。
  - 测试：`tests/structure_guard.rs` 新增 `settings_native_controls_have_accessible_names`（16 passed）；`tests/input_focus_style.rs` 新增 `native_switch_keyboard_focus_uses_blue_hairline`（5 passed）。
  - 自验：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；全量测试 107 targets 1256 passed / 0 failed / 1 ignored（`tmp\q204k-test4.log`；期间三次并行偶发失败各不同、单跑通过，见 roadmap §3.1 测试债务）；check-size（2 项既有提醒：briefs 82>30、tmp 277+>20）、check-secrets（377 文件）通过。方案：[phase-24-q204-component-ladder.md](docs/design/plans/phase-24-q204-component-ladder.md)；组件标准 §5/§9/§10、roadmap §1/§3.1/§4 同步。
- **Q-204-J 侧栏文件树选中高亮平滑游走（2026-12-27 实现完成、已验收）**：
  - `workspace/sidebar/paint.rs`：新增 `RowSelection { top, height }`；`render_row(..., selection: Option<RowSelection>)` 只画与 `[0, row_h]` 相交的选中段（文字之前、行容器裁剪内、`pointer_events_none`），整块落在本行内才带 `radius_sm` 圆角，跨行段直角；悬停底色只在 `hovered && !row.selected` 时画；`selection.is_none() && row.selected` 的分组头（主页/资料库）即时画选中底色。
  - `workspace/sidebar/tree.rs`：新增 `ROW_HEIGHTS_KEY = "sidebar-row-heights"`（`ui.local_mut`），按上一帧实际行高求内容坐标前缀和；选中索引只取 `RowKind::Workspace` / `RowKind::Entry` 且 `paint_row(...).selected` 的行；`top = motion::glide(ui, "sidebar-selected-block", prefix[index] + 1.)`、块高 `(heights[index] - 2.).max(0.)`；每行传 `RowSelection { top: block_top - prefix[index], height }`；本帧不可见行高重置为 `row_height` 并写回。
  - `workspace/sidebar/reveal_tests.rs`：新增 `sidebar_tree_selection_highlight_glides_between_rows`（`Setup::new().motion(true)`）：60ms 中间帧旧行底部仍有高亮段、新行底部未到，`settle` 后旧行清空、新行落位。
  - 自验：`--lib sidebar` 29 passed；`--test sidebar_standard` 3 passed；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；全量测试 107 targets 1254 passed / 0 failed / 1 ignored（`tmp\q204j-test.log`）；fmt、check-size（2 项既有提醒：briefs 82>30、tmp 274>20）、check-secrets（376 文件）通过。方案：[phase-24-q204-glide-sidebar-row.md](docs/design/plans/phase-24-q204-glide-sidebar-row.md)；动效标准 §3/§6、roadmap §1/§3.1/§4 同步。
- **Q-204-I 编辑器光标平滑游走（2026-12-27 实现完成、已验收）**：
  - `ui/motion/mod.rs`：新增 `glide_tracks_the_target_and_snaps_without_motion` 单测（`Setup::motion(true)` 首帧/中间帧/settle 与默认 motion 0 直达）。
  - `richtext/overlay.rs` / `richtext/mod.rs`：`caret_rect` 公开为 `caret_anchor`；`paint_caret` 用即时 `anchor` 给 `p.ime_caret`、用平滑 `shown` 画光标竖条；画布声明前按 `app.rich_editor.focused` 走 `motion::glide(ui, "richtext-caret-x"/"richtext-caret-y", …)` 或 `snap_glide`。
  - `editor/view/paint.rs` / `editor/view/mod.rs`：抽出 `width_with`/`caret_target` 供测量与平滑共用；`paint_editor`/`paint_caret` 增平滑坐标参数（preedit 非空时光标即时落 `cx + w`）；源码编辑器画布前用 `ui.font_system().measure` 同口径测量后走 `motion::glide(ui, "source-caret-x"/"source-caret-y", …)` / `snap_glide`。
  - `app.rs` / `app_init.rs`：新增 `editor_was_focused`，每帧开头记录上一帧源码编辑器聚焦态再清零 `source_editor.focused`（绘制期该字段恒 false，平滑分支不可达）。
  - `tests/source_editor.rs`：新增 `caret_column`/`visible_caret_x` 与 `source_caret_glides_between_columns_and_snaps_without_motion`（像素采样：16ms 步进出现中间列、最终到行末；`reduce_motion` 即时落位）。
  - 自验：`--lib ui::motion` 11 passed、`--test source_editor` 11 passed、`--lib editor::` 20 passed、`--lib richtext::` 80 passed；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；全量测试 107 targets 1253 passed / 0 failed / 1 ignored；fmt、check-size、check-secrets 通过（375 文件）。方案：[phase-24-q204-glide-editor-caret.md](docs/design/plans/phase-24-q204-glide-editor-caret.md)；动效标准 §3/§6、roadmap §1/§3.1/§4 同步。
- **Q-204-H 高亮游走接入（2026-12-27 实现完成、已验收）**：
  - `ui/components.rs`：`nav_row` 增加 `shared: bool`，行内自绘高亮拆出为父列共享块；行内只留未选中悬停底色 `nav_fill(0.5)`。
  - `settings/mod.rs`：设置页左导航在 8 行之前画单一共享高亮块，`y = motion::glide(ui, "settings-nav-highlight", selected_index * theme.row_height + 1.0)`，`h = row_height - 2`、`w = available_width`、圆角 `radius_sm`、底色 `nav_fill(1.0)`；`back_entry` 与 `sidebar/mod.rs:258` 调用传 `shared=false`。
  - `shell/quick_open.rs`：弹层选中行底色改为共享块 `y = motion::glide(ui, "quick-open-highlight", header_h + selected * RESULT_ROW_HEIGHT + 1.0)`，`left 6`、`w = available_width - 12`、`h = RESULT_ROW_HEIGHT - 2`、圆角 `theme.radius_sm`、底色 `row_fills(&theme).1`；无结果态 `snap_glide(ui, "quick-open-highlight", 0.0)`；`paint_hit_row` 只对 `hovered && !selected` 画悬停底色。
  - 新增 `sidebar_standard::settings_nav_highlight_glides_between_rows`：`Setup::motion(true)` 下 60ms 中间帧旧行仍有块、新行尚无块，900ms 后块落到新行、旧行清空；`sidebar_standard` 3 passed、`phase17_home_quick_open` 11 passed、`--lib settings` 23 passed、`structure_guard` 15 passed。
  - 官方分段/tab 自带滑条不重复接入；方案：[phase-24-q204-glide-navigation-rows.md](docs/design/plans/phase-24-q204-glide-navigation-rows.md)；动效标准 §3/§6、roadmap §1/§3.1/§4 同步。
- **Q-204-G 高亮游走接入（2026-12-27 实现完成、已验收）**：
  - `ui/motion/mod.rs`：`glide` 去掉 `dead_code` 允许；新增 `snap_glide(ui, key, value)`（落位并清速度）。
  - `richtext/popup_list.rs`：选中行背景从逐行自绘改为单一共享高亮块，纵向位置由 `motion::glide(ui, "selected-block", (selected-start)*ROW_H)` 求；无选中/越界 `snap_glide(0.0)` 不画；`paint_row` 仅保留非选中行悬停底色。
  - `ui/menu_row.rs`：行画布不再自绘高亮背景（`lit` 仅决定图标颜色）。
  - `ui/menu_panel.rs` / `ui/menu_system.rs` / `ui/menu_system_controls.rs`：菜单行高亮改为面板内单一共享块，按活动行（悬停优先、次键盘焦点）局部 y 走 `motion::glide`；`OpenMenu` 新增 `lit_y`/`sub_lit_y` 跨帧保存，主菜单键 `(key,0)`、子菜单 `(key,index+1)`；刚打开以第一行为目标并 `snap_glide` 落位。
  - 自验：`cargo check -p aimio-app --all-targets` 通过；fmt/clippy（`-p aimio-app --all-targets -D warnings`）通过；`--lib ui::menu_system` 7 passed、`--lib richtext::tests::m1c` 4 passed。
  - 方案：[phase-24-q204-glide-highlight.md](docs/design/plans/phase-24-q204-glide-highlight.md)；动效标准 §3/§6、roadmap §1/§3.1 同步。
- **Q-204-F 列表时间列截断全文 + 自绘控件 aria 标签守卫（2026-12-27 实现完成、已验收）**：
  - 宫格列表整行唯一响应 `ui.tooltip(&hit, …)` 按指针所在列切换：时间列（修改/创建/访问，窄窗仅存在的列）悬停显示该列完整时间，标题列、`⋯` 列与空隙仍为行名；与显示共用 `time_label`，不新增响应、不拆覆盖层。
  - 守卫：`tests/structure_guard.rs::focusable_controls_have_aria_labels` 扫描 `src/**/*.rs`（跳过测试文件与注释行），含 `.focusable()` 的语句必须同句含 `.aria_label(`；三处跨语句绑定白名单（`ui/buttons.rs`、`richtext/selection_toolbar.rs`、`ui/menu_row.rs`）带原因。盘点 26 处 `.focusable()`，23 处同句已带标签。
  - 文档同步：组件标准 §10、方案 `docs/design/plans/phase-24-q204-aria-time-tooltips.md`、roadmap §1/§3.1/§4。
  - 自验：`gallery::list_tests` 9 通过（新增 `hovering_a_time_column_picks_that_columns_full_time`）；结构守卫 15 通过；全量门禁全绿（`fmt` / `clippy` 0 警告 / `test` 107 targets 1250 通过 0 失败 1 ignored / `check-size` / `check-secrets` 372 文件；方案 §6）。
- **Q-204-D 截断文本完整信息通道（2026-12-27 所有者实机验收通过；安装版未重建，所有者要求暂不构建，0.1.0 未升）**：
  - 全文 tooltip：15 个文件、33 处 `.truncate()` 文本全部挂上完整文本 tooltip（面包屑、宫格列表文件名、富编辑链接面板 URL、标题栏/侧栏/大纲行文本、自研下拉触发框与选项、设置页各截断行、代理测试结果行等）；既有 `settings_proxy.rs` 结果提示语义保留（先挂全文，`tip` 非空时覆盖）。
  - 交互覆盖层行（侧栏树/资料库、大纲、标题栏路径段、面包屑根名与返回段、宫格列表行、自研下拉触发框与选项）全文 tooltip 挂真实命中响应 `ui.tooltip(&hit/&response, 全文)`，文本只保留 `.truncate()`；首轮给这些文本直接挂 `.tooltip()` 时 cpui 把纯文本登记为装饰抢走按压命中（app lib 7、display_filter 1、gallery_list_view 4、layout 10~11、phase17 1、sidebar_tree 1 失败），修复后目标回归单跑通过。
  - 守卫：`tests/structure_guard.rs::truncated_text_keeps_full_tooltip` 扫描 `src/**/*.rs`（跳过测试文件与注释行），含 `.truncate()` 的语句必须同句含 `.tooltip(`；交互覆盖层 owner 文件在 `OVERLAY_OWNERS` 显式豁免（全文走响应 tooltip）；守卫 14 条通过。
  - 文档同步：`docs/design/ui/component-standards.md` §3/§10、方案 `docs/design/plans/phase-24-q204-truncation-tooltip-guard.md`、roadmap §1/§3.1/§4。
  - 门禁（2026-12-27）：fmt 通过；clippy `--workspace --all-targets -D warnings` 0 警告；`cargo test --workspace --locked --offline --no-fail-fast` 107 targets 首轮 1247 通过 1 失败 1 ignored（唯一失败 `workspace::links::tests::anchor_and_relative_markdown_links_navigate` 单跑 0.03s 通过）；`scripts/check-size` 通过（既有 briefs 82 / tmp 261 提醒）；`scripts/check-secrets` 通过（371 文件）；静帧 `shot` 不适用（仅追加 tooltip 附加层，末帧与改前一致）。

- **Q-204-C 颜色 token 守卫（2026-12-26 所有者实机验收通过；安装版未重建，所有者要求暂不构建，0.1.0 未升）**：
  - 裸色收口：`ui/tokens.rs` 新增 `lightbox_scrim()`（`0x000000` α0.78）与 `lightbox_fg()`（`0xffffff`）；`preview/lightbox.rs` 删本地 `MASK`/`MASK_ALPHA`/`OVERLAY_FG` 与 `scrim()`/`overlay_fg()` 改调 token；`preview/document_theme.rs` 新增 `FIND_HIGHLIGHT_CURRENT`（`0xfab818`）；`editor/find_replace.rs` 删 `HIGHLIGHT_CURRENT`，`editor/view/paint.rs`、`richtext/find.rs`、`richtext/tests_m1a.rs` 改引 `document_theme::FIND_HIGHLIGHT_CURRENT`；色值/alpha/使用点逐字搬移，视觉零变化。
  - 守卫：`tests/structure_guard.rs::ui_colors_come_from_tokens` 扫描 `src/**/*.rs`（跳过 `tests*.rs`/`*_tests.rs` 与注释行），禁止 `Color::hex(`/`Color::rgb(`/`Color::rgba(`；白名单 `ui/tokens.rs`、`ui/provider_logo.rs`、`preview/document_theme.rs`、`preview/diagram_theme.rs`、前缀 `gallery/card/`。
  - 测试：`tests/structure_guard.rs` 13 条通过（含新增守卫）；`--lib lightbox` 4 条、`--lib find` 14 条通过。
  - 自查与门禁：颜色值逐字搬移、末帧与改前一致，`shot` 静帧不适用。`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`cargo test --workspace --locked --offline --no-fail-fast` 首轮全量并行 5 条 layout 失败（full_width / editor_context_menu / outline_panel / outline_trigger / gallery_hover，与 Q-204-B 同类偶发），单跑 `-p aimio-app --test layout` 55 通过；合计 **1247 通过 0 失败 1 ignored**（107 targets）；`scripts/check-size` 通过（既有 briefs/tmp 2 项提醒）；`scripts/check-secrets` 通过（370 文件）。
  - 文档：方案 [phase-24-q204-color-token-guard.md](docs/design/plans/phase-24-q204-color-token-guard.md)、组件标准 §6/§10、动效标准 §3/§6 过期项、roadmap、本文件、CONTEXT 同步。
- **Q-204-B 动效出口收口（2026-12-26 所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - `ui/motion/mod.rs` 新增 `SCROLL_FOLLOW_SECONDS`（0.20s）、`scroll_jump`（0.32s）、`scroll_follow`（0.20s）、`snap`（0 时长对齐进度），共用 easeOutCubic 贝塞尔 `(1/3, 1, 2/3, 1)`；`theme.motion == 0` 由 cpui `animate_with` 置 0 秒直达终态。
  - 三处白名单手写迁入出口：`workspace/outline.rs` 删本地 `FOLLOW_SECONDS` / `follow_motion` 改 `motion::scroll_follow` / `motion::snap`；`workspace/reading_base/shell.rs` 删本地 `jump_motion` 改 `motion::scroll_jump` / `motion::snap`；`workspace/sidebar/tree.rs` 删本地 `fold_motion` 与 `ui.theme().motion` 读取改 `motion::fold`；`workspace/scroll_motion.rs` 删无调用方的 `JUMP_DURATION`。
  - 守卫：`tests/structure_guard.rs::manual_motion_timings_are_forbidden` 白名单收紧为 `["ui/motion/mod.rs"]`（出口自身）；任何页面 / 业务模块再手写 `Motion::new` / `animate_with` 即失败。
  - 测试：`ui/motion/mod.rs::tests::scroll_presets_use_the_shared_tiers_and_snap_restarts_from_zero`（有动效：follow 240ms 到 1、jump 240ms 中间值、360ms 到 1；reduce：同帧 1；`snap` 重置起点）；`duration_tiers` 增 `SCROLL_FOLLOW_SECONDS == 0.20`；`tests/structure_guard.rs` 12 条通过；`layout::long_outline_follows_the_active_item_smoothly`、`diagrams_images::outline_jump_aligns_sequence_heading_and_keeps_diagram_visible`、`--lib sidebar` 29 条通过。
  - 自查与门禁：动效为动态行为、末帧与改前一致，`shot` 静帧不适用；以 Harness 虚拟时间进度断言验证。`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`cargo test --workspace --locked --offline --no-fail-fast` 完整复跑 **1246 通过 0 失败 1 ignored**（107 targets；首轮全量并行 6 条失败，单跑与复跑通过，记入 roadmap §3.1 测试债务）；`scripts/check-size` 通过（仅既有 briefs/tmp 2 项提醒）；`scripts/check-secrets` 通过（369 文件）。
  - 文档：方案 [phase-24-q204-motion-outlet.md](docs/design/plans/phase-24-q204-motion-outlet.md)、动效标准、组件标准 §10、架构 02/03、`crates/aimio-app/AGENTS.md`、roadmap、本文件、CONTEXT 同步。
  - 验收与安装版：所有者 2026-12-26 实机验收通过；`cargo build --release -p aimio --locked --offline`（4m07s）→ `ISCC.exe installer\aimio-md.iss`（5.656s）→ `dist\aimio-md-0.1.0-setup.exe` **8,360,736 B**（2026-12-26 23:46:17，版本 0.1.0 未升）；`target\release\aimio-md.exe` 21,972,480 B。
- **Q-204-A 面板进出动效统一（2026-12-26 所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - 进度：菜单面板（下拉 / 右键 / 二级子菜单）、弹层列表（选区工具栏转换下拉、斜杠菜单）、选区工具栏本体与自绘模态（图片灯箱）接 `motion::panel` 进入/退出进度；`opacity = progress` + `motion::slot(progress, 4.0)`（菜单与弹层向下 4px、子菜单向右 4px）；时长沿用 `panel_seconds`（`theme.motion × 5/3`，默认约 0.2s），`reduce_motion`（`theme.motion == 0`）直达终态；灯箱 `scrim()` 随进度淡入，其余透明遮罩保持透明只接点击。
  - 关闭先播后清：`OpenMenu` 增 `closing`/`entered`（`is_open` 立即为 false；`close_menu` 标 `closing` 并先还焦点，`render_open` 进度归零才清 `open`）；淡出中面板只绘制不接输入（行 hover/点击/键盘/子菜单切换禁用），上下文清除（切页 / 目标消失）仍即时；选区工具栏 `ToolbarState` 存 `BarSnapshot`（工具栏本体淡出时按钮不 `focusable`、不绑键、无 hover/tooltip、不接输入）与 `popup_list::Snapshot`（转换下拉），斜杠菜单 `RichEditorState` 存 `popup_list::Snapshot` 供关闭重绘；灯箱 `Lightbox` 增 `closing`，`is_open` 立即 false，进度归零才清 `open`。
  - 进场预热：cpui `animate_with` 首次见键即落 target，故菜单首帧先以 0 喂键（`entered` 标记）再向 1 推进；未展开子菜单与关闭态的灯箱 / 工具栏下拉 / 斜杠弹层每帧以 0 预热键。
  - 守体积拆分：菜单开合状态控制移至 `ui/menu_system_controls.rs`（`#[path]` 子模块），`menu_system.rs` 622 → 546 行。
  - 测试：`ui/menu_system_tests.rs` 增 2 条（`menu_enter_and_exit_use_panel_motion_and_ignore_input_while_fading`、`menu_close_is_immediate_when_motion_is_disabled`）；`ui/motion/mod.rs` 增 `panel_progress_animates_and_is_immediate_without_motion`；`richtext/tests_m1c.rs` 增 `selection_toolbar_enter_and_exit_use_panel_motion`（`richtext/tests.rs` 增 `open_document_with` 支持开动效的 Harness）；相关回归 `menu_` 14 / `slash` 3 / `lightbox` 4 / `toolbar` 3 通过。
  - 自查与门禁：动效为动态行为、末帧与改前一致，`shot` 静帧不适用；以 Harness 虚拟时间进度断言验证。`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`cargo test --workspace --locked --offline --no-fail-fast` **1245 通过 0 失败 1 ignored**（107 targets）；`scripts/check-size` 通过（仅既有 briefs/tmp 2 项提醒）；`scripts/check-secrets` 通过（368 文件）。所有者 2026-12-26 实机验收通过；`cargo build --release -p aimio --locked --offline`（3m51s）→ `ISCC.exe installer\aimio-md.iss`（4.625s）→ `dist\aimio-md-0.1.0-setup.exe` **8,364,075 B**（2026-12-26 22:58:18，版本 0.1.0 未升）；`target\release\aimio-md.exe` 21,972,992 B。
  - 文档：方案 [phase-24-q204-panel-motion.md](docs/design/plans/phase-24-q204-panel-motion.md) §7 实现落点、roadmap、本文件、CONTEXT 同步。
- **Q-201-B 查找替换条迁统一锚定浮层（富编辑 + 源码；2026-12-26 所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - 宿主：`ui/anchor_overlay.rs` 新增 `AnchorOverlayKind::Find`（入场动效键 `anchor-overlay-find`）与 `show_top_end(ui, pane, width, progress, children)`（锚点 `Rect::new(pane.x, pane.y, pane.w, 0)` + `Side::Bottom` + `Align::End`，贴编辑区右上角；窄窗上限 `窗宽 - 8`）；Esc 与外点遮罩、回焦协议沿用宿主，原 `show`/`show_aligned` 不动。
  - 富编辑：`richtext/find.rs` 查找条从正文流内挪出，改由 `richtext/mod.rs` 在画布/面板之后调 `render_overlay(app, ui, scroll_rect, find_progress)` 挂 `show_top_end`；不占正文流、不改块顶与滚动；收起查询行与展开替换行同排、右缘钉住；无结果计数走共享外壳（0/0、truncated）；Esc/外点/关闭按钮统一 `close_and_refocus` 关闭回焦；查找跳转滚动只动正文，浮层位置不变。
  - 源码页：`editor/find_replace.rs` + `editor/view/mod.rs` 同一 `render_find_bar` 内容装进 `show_top_end`（pane = `editor_response.rect()`）；`close_source_find` 三路统一关状态并置 `source_editor.refocus`，回焦帧恢复源码视口偏移（`refocus_scroll`，不把滚到中段的内容拉回文首）；与富编辑共用 460/800 两档宽（`find_bar_width`，固定宽 + 计数预留槽；`ponytail:` 注记：窄窗会被夹到窗宽 - 8）。
  - 测试：新增 `richtext/tests_q201_find.rs` 3 条（富编辑浮层贴右上且跳转/正文滚动时位置不变；展开替换同排并右缘钉住 + 无结果计数 0；源码打开/关闭不改滚动、Esc 真实回焦 `Role::MultilineTextInput` 且不拉回文首、外点只关不改正文）；`m1a` 查找替换用例补外点关闭语义；`tests/source_editor.rs` 替换全部后补 Esc 关浮层再回焦（窄编辑区浮层覆盖原点击点）。
  - 文档：方案 [Q-201](docs/design/plans/q-201-unified-overlay-host.md) 补 §9 实现落点与验收；roadmap 移入已完成表并从 backlog 移除、`component-standards` / `editing-flow-checklist` 标 Q-201-B 已验收（2026-12-26）。
  - 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`cargo test --workspace --locked --offline --no-fail-fast` 完整复跑 **1241 通过 0 失败 1 ignored**（首轮全量 CLI 过滤输出仅剩 `error: 1 target failed`、失败目标名被截断，重跑完整日志 0 失败）；`scripts/check-size`（仅既有 briefs/tmp 提醒）与 `scripts/check-secrets` 通过。
  - 验收与安装版：所有者 2026-12-26 实机验收通过；`cargo build --release -p aimio --locked`（4m48s）→ `ISCC.exe installer\aimio-md.iss`（4.67s）→ `dist\aimio-md-0.1.0-setup.exe` **8,361,535 B**（2026-12-26 21:35:22，版本 0.1.0 未升）。
- **Q-201-A 锚定输入浮层统一宿主 + 链接/Callout/代码语言迁移（2026-12-26 所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - 统一宿主 `ui/anchor_overlay.rs`：`prime` 每帧推进入场进度（`motion::panel`，关闭态也推进；`reduce_motion` 直显）；`show` 用 cpui 官方 `Place::Anchored { side: Bottom, align: Center }`（下方优先、下方不足翻上、窗口 4px 避让）+ 全屏透明 `Place::Fill` 遮罩吃掉外点 + 消费 Esc；`surface`/1px `border`/`radius_lg`/`shadow(16,4)`。业务状态、校验、提交/取消、事务与一步撤销留给各面板。
  - 迁移三条编辑辅助面板：链接编辑为锚定选区/光标的纵向三字段卡片（文字/地址/标题）；Callout 头部类型流式换行 + 标题；代码语言标签 + 输入；页脚 ghost 取消 + primary 应用。删除编辑滚动区前的三次 `render_bar`；新增 `richtext/panels.rs` 统一算锚点并渲染（选区/光标锚点、块顶锚点）。三条面板互斥；面板打开时链接悬停气泡停显（P-069：气泡会压住浮层首行抢走首次点击焦点）。`bar.rs` 只留字段/动作行/块锚点/收尾协议。
  - 测试：`richtext/tests_q201.rs` 4 条（链接面板不位移/不改滚动/外点不穿透不改选区/Esc 回焦；Callout 与语言不位移不改滚动；底部锚点翻上；互斥）；`tests/q201_guard.rs` 2 条（三条面板必须走宿主、`richtext/mod.rs` 不得回潮 `render_bar`、气泡停显门控）。原 `m1b`/`m2b`/`m1c` 面板回归保持通过。
  - 验收中调整（2026-12-26 所有者反馈「提示块直接点击出下拉面板，预设选择就行了」）：Callout 头部由“类型按钮行 + 标题输入 + 应用/取消”改为 **5 项预设下拉**（图标 + 当前勾选，复用 `menu_item_row` 菜单行），点击/键盘选择即应用并保留原标题（一步撤销）；去掉标题输入与“无”项；下拉锚在头部命中区下缘并左对齐（不盖住点击位置，避免静止指针把键盘焦点拉回）；`tests_m2b` 改写覆盖鼠标点选/键盘 ↓+Enter/右键入口/保留原标题/Esc 回焦。
  - 自查与门禁：`shot` 自查 Callout 亮/暗 + 链接/语言亮色样张（`tmp/shots/q201-*.png`）；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast` **1238 通过 0 失败 1 ignored**（全量并行首轮 `layout::translation_refills_translated_text` 5s 文档加载超时一例，单跑 0.26s 通过、整轮复跑通过，记入测试债务）、`scripts/check-size`（既有 briefs/tmp 提醒）、`scripts/check-secrets` 通过。
  - 验收与安装版：所有者 2026-12-26 实机验收通过（Callout 预设下拉反馈已按验收调整）；`cargo build --release -p aimio --locked --offline`（3m41s）→ `ISCC.exe installer\aimio-md.iss`（4.375s）→ `dist\aimio-md-0.1.0-setup.exe` **8,355,585 B**（2026-12-26 20:39:36，版本 0.1.0 未升）。
  - 文档：方案 [Q-201](docs/design/plans/q-201-unified-overlay-host.md) 定稿并补实现落点；roadmap Q-201-A 已验收入已完成表 / Q-201-B 下一轮首项；`component-standards` §5/§9/§10、`motion-standards`、`editing-flow-checklist`（C02/D03 验收、F03 部分留 Q-201-B 等）、调研 34 补充 Q-201-A 现状；新增 P-069；CONTEXT 同步。
- **Phase-23 页面边界与预览唯一基准（2026-12-26；单一活文档 / 预览基准 / 编辑·译文·分栏只叠层；所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - 基座：`BlockCacheKey` 纳入 `BlockId`（重复 `</div>`/并排重复块不再复用错误 id）；空段落/空 HTML/尾随空白/折行在预览与编辑同几何；估算缓存按内容共享但占位保持块身份；`Definition` 源码框统一为基座块（预览与编辑同显，不再隐藏导致块表/高度分叉，旧「定义保持隐藏」行为明确改变）。
  - 单一活文档：预览/编辑共用 `RichEditor.doc` 与 `App.base_reading.cache`；首屏前缀仅升级整篇一次，编辑/锁回/后台派生解析不再重导入、克隆替换或改块 id；锁回阅读沿用视口锚点并保留内存编辑结果，磁盘仍只由保存写回。
  - 统一视口：新增 `DocViewport` 作为预览/编辑/译文唯一滚动状态（偏移+锚点），删除 `preview_scroll*`/`translation_scroll`/编辑 `scroll_to`/`view_offset`/双份锚点与像素回退；切换页面/译文/回焦只沿锚点换算。
  - 译文结构保持：译文改为原 `RichDoc` 的节点文本替换投影（保留块/子块/HTML 分组/对齐/表格行列/列表引用结构与全部 `BlockId`，仅文本与折行高度变）；新增 `document::import_inline`/`import_table_cells`；删除 `render_blocks*`、译文行 Markdown 重拼与逐行重解析；对照模式在同一块内附译文/未译链接；流式译文只更新投影文本。
  - 分栏锚点同步：左右按源码字节位置↔块锚点映射双向同步（替代百分比进度），从预览/编辑/源码切入分栏保持当前位置。
  - 守卫与回归：新增 `aimio-markdown/tests/preview_edit_geometry.rs`（含 Definition）、`aimio-translate/src/projection.rs` 单测、app 预览=编辑几何/单一活文档锁回/译文投影结构/分栏同步/Phase-23 结构守卫；roadmap、设计稿 00/方案、ADR-0023、CHANGELOG、CONTEXT 同步。
  - 门禁与验收：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast` **1228 通过 0 失败 1 ignored**、`scripts/check-size`（仅既有 briefs/tmp 提醒）、`scripts/check-secrets` 通过；所有者 2026-12-26 实机验收通过；安装版重建：`cargo build --release -p aimio --locked`（3m52s）→ `ISCC.exe installer\aimio-md.iss`（4.44s）→ `dist\aimio-md-0.1.0-setup.exe` **8,342,286 B**（2026-12-26 14:58:14，0.1.0 未升）。
- **Q-217 修复审计 36 全部发现（2026-12-26；按所有者指示修复 [调研 36](docs/design/research/36-ponytail-audit-2026-12-26.md) 6 条 Must + 14 条 Should + 全部 Nice 项；所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - Must：① `source_scan` UTF-8 字节切片 panic（`raw[i..i+4]` 在 `<` 后接中文/emoji 时越字符边界）改字节域比较，补 `"x < 中"`/`"<😀"` 排版回归；② 多窗口会话统一由根 `App` 唯一注册表管理（`DocWindowQueue` 共享队列全局递增 id、子会话请求上送根 `drain`、分派命中直接走内部渲染入口 `ui_inner`，不再重入 trait `ui`），修复子窗口再 Ctrl+点击串会话/关错会话丢未保存；③ `forget_dir_cache_under` 同步清 `sidebar_loaded`/`expanded`，删目录后同名重建不再假空；④ HTML 表格实体光标映射：`SourcePiece`/`Span` 新增 `raw_len`（展示长度≠raw 长度）贯通 `consecutive_pos`/`span_end`/`base_offset_for_model`/`model_forward`/`model_backward`，渲染态不再产生实体内部光标，`&amp;`/`&nbsp;`/`&#38;` 后左移/输入/退格不写坏 raw；⑤ 导出覆盖原文保护改组件比较+`normalized_path_text`+`canonicalize` 兜底（`../`、大小写别名无法绕过 `is_source_target`/`export_is_expected`）；⑥ 本地文件链接收紧：仅允许文档目录内（canonicalize 前缀校验，挡 `..`/百分号/UNC/绝对路径逃逸）且安全扩展名白名单（pdf/图片/文本等），可执行/脚本/快捷方式一律拒绝。
  - Should：⑦ HTML 标签扫描器复用语义层忽略规则（跳过注释、`script/style/template/noscript/head/title`、`<caption>`、嵌套表），图片/链接序号与语义层一致；⑧ 路径归一统一：`normalized_path_text` 统一分隔符/去尾分隔符/折叠 `./..`/Windows 大小写折叠，`strip_path_prefix`/`same_path`/`workspace_root_for` 全部改调（新增 app `path_norm` 用于工作区/侧栏/宫格/当前文档匹配），同一文档不同写法译文缓存不再分叉；⑨ `move_block_to` 删除重复校验/克隆/remove-insert，原位放回返回空 patches 且不改选区；⑩ 宽表横滚同步平移 `MediaSlot` 与滚动区内块级 chrome（图片悬停/按钮/焦点环不再错位）；⑪ 表格单元格多图允许换行且列宽下限按多图合计（第二张图不再压进邻列）；⑫ 空渲染 HTML 块（注释/空 div/纯 script）编辑态生成占位块并提供源码按钮/悬停/展开源码；⑬ `source_scan` 跳过 HTML 注释/行内公式且未闭合 `![` 改为一次括号索引线性扫描；⑭ 收起只读源码卡不再强制移出光标（仅可编辑卡收起才离开媒体块）；⑮ 新建文档子窗口在 `open_document` 前注入 `ui.waker()`，慢盘/大文件不再停在骨架；⑯ 离开编辑页清 `remote_watch`、`RemoteImages` 帧末收割全部就绪解码并释放未观察一帧的任务名额（不再长期占满 8 个 inflight）；⑰ 解锁编辑要求 `Document::Loaded`，读失败文档不再自动进入空编辑会话；⑱ SSE `total_read` 只在 `consume` 实际消费字节处累加（不再重复计缓冲导致大响应误报超 16MB）；⑲ `gallery::same_path` 的 canonicalize 兜底不再把两个不存在的路径判等，`same_spelling` 补 UNC 还原；⑳ 宫格点击已打开文档的早退分支清 `suppress_sidebar_sync`。
  - Nice：移除链接浮层后休眠的核心链接写回 API/枚举/分支（`image_link.rs`/`image_link_runs.rs`/`html_text_link.rs` 等约 1.2k 行、`MediaLinkEdit`/`ImageLinkEdit`/`LinkEditTarget`/`Item::Link.edit`/i18n `richtext-media-link-edit`）与死菜单「编辑图片…」及 `richtext-image-edit` 键；`button_rects` 窄徽标不向左/上溢出；源码卡静态排版/高亮缓存（`SourceCardCache`）与窗口路径交互态变化只重排受影响块（动画不再整窗重建骨架）；`debug_log` 门控关闭不再打开日志文件；启动 `normalize_and_save` 同步运行时工作区列表；`pending_anchor` 在 `switch_to`/`clear_document` 清理；`DirNode` 增 `dir_mtime_nanos` 保留纳秒精度（旧节点重读一次）且 `read_dir` 失败不再持久化有效空节点；慢盘超时后宫格/根视图渲染骨架而非空库/空目录提示；目录读盘/文件夹摘要线程异常结束（panic）清在途登记允许重试；新增 `bg_pool` 固定 4 工作线程池（目录读盘与文件夹摘要共用，不再每目录/每文件夹各起一线程）；主窗口关闭后外部打开路由到存活子窗口；删除 HTML raw 内 `<img>` 后清理越界 `source_media`；选中链接文字后可右键移除链接；子窗口转场位图层按会话取 `paint_plans`。
  - 测试 / 门禁：核心新增 `tests/audit36_markdown.rs` 9 条与多组单测；app 新增 `richtext/tests_audit36.rs`、`bg_pool`、`path_norm` 与多组回归；workspace/translate/gallery 补别名路径、白名单、SSE、`same_path`、节点 mtime/失败读等测试；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast` **1222 通过 0 失败 1 ignored**、`scripts/check-size` 通过（仅既有 briefs/tmp 提醒）、`scripts/check-secrets` 通过。
  - 已知边界：`source_insert` 实体内部防御仅在布局映射层保证（渲染态不产生实体内部光标，源码框仍按字符边界逐字节编辑）；本地文件链接对文档目录外/非白名单扩展名一律忽略（原“打开文档外 PDF”行为已按安全口径收紧）；共享池 worker 被挂起的 SMB `read_dir` 长时间阻塞时其余读盘任务排队等待 OS 返回；极窄媒体槽按钮组不左溢但固定 24px 按钮物理上可能超右缘。
  - 验收与安装版：所有者 2026-12-26 实机验收通过；`cargo build --release -p aimio --locked`（3m45s）→ `ISCC.exe installer\aimio-md.iss`（4.52s）→ `dist\aimio-md-0.1.0-setup.exe` **8,346,089 B**（2026-12-26 08:03:20，版本 0.1.0 未升）。
- **Phase-22 编辑器媒体块交互（2026-12-25~26；所有者确认 D1~D8「先按推荐做出来我看」+ 二轮修订：统一媒体域 / 瞬时悬停 / HTML 图片链接 / 验收反馈修复 + 四轮 ArcMD README 逐块案例 Block 1/2；十二~二十轮已由所有者实机验收通过（2026-12-26，编辑页提升到可用，本轮长工作收口），安装版已重建 `dist\aimio-md-0.1.0-setup.exe` 8,328,582 B（2026-12-26 00:43:50，0.1.0 未升））**：
  - 编辑态默认折叠源码：公式 / Mermaid / 独占图片复用阅读态媒体排版（`source_reveal = 0` 不排源码卡 / spans）；展开时媒体下方排统一源码卡（mono 正文 + 卡头复制→对号 1.5s + 关闭），按 `source_reveal` 进度裁剪高度逐行显现（`motion::fold` 驱动，`reduce_motion` 直切），媒体 rect 不动、下方块自然让位；公式 / 图表失败沿用错误 + 源码回退；图片未就绪同理保留源码卡入口；统一源码卡不再显示 Mermaid 语言 pill。
  - 统一媒体域（二轮）：`typeset::media_card::{register_media, finish_block_chrome}` 为全部媒体登记 `MediaSlot`（`LaidBlock.media`：种类 / rect / chrome_rect / hit_rect / ring_rect / 按钮 / zoomable / source / `MediaLink { pos, index, name, url }`）；覆盖公式、Mermaid、Markdown 独占 / 单图段落 / 徽标行、HTML 块 `<img>` / `<picture>`、行内 `RawHtml` `<a><img>`（run 拆分）、表格单元格图片；`query::media_hover_at` 按槽几何返回 `(BlockId, 槽序号)`（命中顺序 body→buttons→hit_rect）；`scene::emit_media_chrome` 统一发射槽按钮命中 / A11y，app `richtext/overlay.rs::paint_media_chrome` 统一绘制焦点环与按钮，编辑页与阅读页在图片之后声明画布（chrome 位于图片之上）。
  - 悬停瞬态化 + 零重排（二轮）：`UiState` 顶层新增 `media_hover` / `media_action_hover` / `block_hover` / `block_hover_action`，`BlockUiState` / `BlockCacheKey` 移除 `hovered` / `hover_action`；代码卡 / 表格 / 源码卡胶囊改由 `LaidBlock.chrome`（静态 `BlockChrome`）经 `scene/build_chrome.rs::emit_block_chrome` 按瞬态显隐 / 换色，媒体悬停不再重排（`cache.last_misses == 0` 回归；整窗缓存命中同步回填统计 `record_window_hit`）；主画布 `.track_pointer()` 保证每帧收到 CursorMoved；修复预览代码块 / 表格悬停复制钮既有卡顿（同一数据流问题）。
  - 焦点环 / 按钮 / 滚动（二轮验收反馈）：焦点环改 1px 像素对齐发丝线（`StrokeStyle::new(1.0)`，坐标取整 + 0.5），公式 / 图表环横向取内容列全宽，图片环围绕 `chrome_rect` 外扩 8z；`media_card::button_rects` 放不下时水平 / 垂直居中（避免小图 / 邻图重叠）；移除按下时抢焦 `ui.focus(canvas)` 与 `toggle_source` 的 `follow`，仅动作激活且未打开面板时回焦，点击源码 / 放大不再跳回文首；`open_media_zoom(app, scene, block, media_index)` 按槽 rect 找资产（递归 `Clip` / `ImageLightbox`），滚轮缩放保持页面滚动位置（`scrolled_media_zoom_keeps_scroll`）。
  - 源码编辑闭环：`aimio-editor::source_box` 与 `query::caret` 支持 `BlockKind::Image` 源码可编辑；↑/↓ 进入折叠媒体块自动展开并落光标源码起点（`move_vertical` 不跳过折叠媒体），Esc / 关闭 / `MediaSourceToggle` 收起并移出光标，点击展开落首行；切文档 / 退出编辑恢复默认折叠；点击媒体本体不打开 viewer。
  - 放大查看：`preview::lightbox` 扩为图片 / 图表共用 viewer（`ViewerContent::Image | Diagram`，`paint_vector_asset` 支持 scale 重绘）；`MediaZoom` 按槽资产打开既有图片 lightbox 或图表矢量 viewer；未加载 / 失败占位槽 `zoomable=false` 不出放大钮。
  - 链接图片 / 徽标（Markdown + 二轮扩展 HTML）：核心 `document/image_link_{context,set,remove}_at(doc, pos, index)`（旧无 index 委托 0；名称→alt、地址→外层 `marks.link`、保留 title、引用式转内联、一步撤销；只改目标图片槽）；新增 `document/image_link_html.rs`（原始标签扫描 `<a>`/`<img>`、href/alt 写回转义与本地实体解码、包裹 / 去外层 `<a>`、`skip_tables` 排除表格图片）与 `image_link_runs.rs`（行内 `RawHtml` run 级锚点配对）；`html_bridge` 将块级图片序号写入 `LayoutBlock.object_anchor`；`HitPayload::ImageLinkEdit { pos, index, name, url }` 携带槽序号；仅 `http(s)://` 链接出现 `Link` 钮（相对链接不出现）；`richtext/media_link.rs` 锚定「编辑链接」浮层（标题 + 链接名称 + 链接地址 `TextField`，地址默认聚焦，右对齐 打开链接（安全协议白名单）/ 移除链接 / 应用链接；移除链接按钮改为与打开链接同底色，不再 ghost；外点 / Esc 取消回焦，校验错误保留面板）。
  - i18n：`zh-CN` / `en-US` `editor.ftl` 与 `Strings::text` 新增媒体源码 / 放大 / 链接面板文案 key；`scene` 新增 `ActionKind::{MediaSourceToggle, MediaSourceClose, MediaSourceCopy, MediaZoom, MediaLinkEdit}`、`IconName::{AngleBrackets, Expand, Close, Link}`，`aimio-cli` 命中类型补充 `image_link_edit`。
  - 三轮验收修复（2026-12-25）：① 取消点击图片 / 引用图的顶部裸态编辑条（移除 `ImageEdit` 状态 / 渲染 / 触发与互斥引用；`inline_edit::open_at` 仅对行内公式弹锚定浮层，图片点击走落光标或对象命中；`structure_guard` 反向锁定，图片编辑表单仍随 Q-178 另开版）；② 源码卡删除卡头上端 `code_header_divider` 发丝分隔线，卡顶 = 媒体视觉框底 + 8px（新增 `MediaSlot.content_bottom`：公式 / 图表为媒体绘制框底、图片为图片本体底；编辑态独占图片不排 alt 题注、阅读态保留；块高取 `max(media_h, card_y + visible_h)`）；③ 源码框点击激活编辑时边框改 1px `ui_accent` 发丝焦点环（`BlockUiState.source_active` 由 app 按「编辑页聚焦且光标在源码块」置位，失焦 / 外部点击恢复 `code_border`）；④ 三轮曾临时锁定 HTML 图片 / 徽标 / 行内图 / 表格编辑态无 source 槽 / 源码钮 / 源码卡（仅公式 / Mermaid / Markdown 独占图片可展开源码）；四轮按 ArcMD README 逐块案例改写 HTML 块级 raw 与 HTML 独占图 `<img>` 标签源码规则（见下条）。
  - 三轮测试（四轮已按新规则改写）：核心 `phase22_media_blocks.rs::source_card_is_8px_below_media_without_divider_and_uses_accent_when_active`、`phase22_source_card.rs::image_source_card_is_8px_below_image_without_caption_and_accents_when_active`、`phase22_html_media.rs::html_image_blocks_expose_folded_sources_and_tables_stay_media_only`；app `inline_image_click_no_longer_opens_bare_edit_bar`、`markdown_tables_stay_media_only_without_source_card`、`image_block_source_card_is_editable`（蓝环开关断言）。
  - **四轮（2026-12-25，ArcMD README 逐块案例 Block 1/2；待所有者实机验收）**：按 `ArcMD参考\README.md` 从第一块起逐块实现。① Block 1（HTML 图片块 `<p align="center"><img ... width="400"></p>`）：编辑态默认渲染图片（无源码卡）；块行悬停（图片外）右侧出 `MediaSourceToggle` 纯图标 `BlockChrome`（`visible=false`，payload 空），点击在内容下方 8px 展开完整 raw 只读源码卡；图片悬停按钮组「放大→源码」，点击展开解析后的 `<img ...>` 标签源码（去外层 `<p>`，只读），块级 raw ↔ 图片 `<img>` 可互相切换、同目标再点收起。② Block 2（HTML 属性文本块 `<p align="center"><strong>…</strong></p>`）：默认渲染居中粗体文本；块行右侧源码钮展开完整 raw 可编辑源码卡（映射 HtmlBlock raw 模型，点击编辑写回/一步撤销，Esc 收起移出到下一块）；点击渲染文本不自动展开、不落光标（删除 app `html_head_at`）；所有源码卡默认折叠；HTML 块不进入键盘自动展开。③ 核心：`LayoutBlock.image_tag` + `document::html_image_tag(raw, ordinal)`（与语义图序同口径 `skip_tables`）；`layout_html_group` 删除编辑态整块源码框替换、写 `BuiltBlock.block_source` → `LaidBlock.block_source`；`BlockUiState.source_media: Option<u32>`（None=块级/唯一媒体槽，Some(i)=媒体槽 i；进缓存键）+ `source_open_block`/`source_open_media`；`finish_block_chrome` 块级右钮与块级卡 + 媒体卡按目标互斥；`query::interactive_kind` 纳入 `BlockKind::HtmlBlock`；`query::media_hover_at` 第 3 步改 `ring_rect`（不再被源码卡 bounding box 吞掉块行悬停）；app `RichEditorState.source_media`（收起保留到动画结束）、`toggle_source(app, block, target)`、`source_card_editable`、`media_reveals` 纳入 HtmlBlock；`emit_media_chrome` / `emit_block_chrome` / `paint_media_chrome` 按目标判定 open 图标与 open/close 标签；`MediaSourceToggle` 媒体按钮 payload 改槽序号字符串。④ 核心测试：新增 `tests/phase22_html_source.rs` 3 条（ArcMD Block 1 折叠/按钮几何/命中目标/块级 raw 卡 8px/`<img>` 标签卡/图标与 a11y 切换、loaded 图按钮顺序 zoom→source；Block 2 渲染/点击不落光标/可编辑 raw 卡/Consecutive 映射）；旧 `m2_containers` / `m4_edit_display` / `phase22_html_media` 按新行为更新。app 测试：新增 `richtext/tests_phase22_html.rs` 3 条（Block 1 行悬停整体流程与切回收起、悬停零重排；Block 2 默认渲染/点渲染不展开/按钮展开可编辑写回/撤销/Esc；GFM 表无源码），更新 `tests_m2b` / `tests_m3` HTML 段（先展开再点源码卡编辑），删除旧“HTML 图无源码”测试。⑤ 文档：Phase-22 设计稿（500 行内）§1/§3~§6/§7/§9/§10、方案 §10、editing-flow-checklist D08/D09/D14、roadmap、CONTEXT 同步。门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast`（**1150 通过 0 失败 1 ignored**）、`scripts/check-size`（仅既有 briefs/tmp 提醒）、`scripts/check-secrets` 通过；安装版未重建。
  - **六轮（2026-12-25，所有者反馈：不要全局锁只读、悬停媒体胶囊不透明底色；待所有者复验）**：① 取消编辑页源码只读锁定——全部 HTML 块级 raw（含含图 / `<table>` 表格块，如 Kestray 表格 HTML）与 HTML 独占图 `<img>` 标签源码都可编辑：`aimio-editor::source_context` / `query::caret::{editable_pos, block_is_editable_area}` 放行 `HtmlBlock`，`layout_html_group` 块级 `editable=true`；`document::html_image_tag_at(raw, ordinal)` 返回标签文本 + raw 起始偏移 → `LayoutBlock.image_tag_offset` → `LayoutImageRow` 源码槽 `MediaSlot.source_offset` → `inline_flat::synthetic_text_at(source, base_offset)` 把 `<img>` 标签卡的光标/编辑映射回整块 raw 的标签范围；`toggle_source` 把光标落到目标源码起点（`<img>` 标签卡 = `source_offset`），`RichEditorState.source_card_editable` 全类型返回可编辑（仅作登记判定）；② 渲染外观（所见即所得预览）不可落光标——编辑态 `layout_html_group` 把渲染外观 spans 模型置 `Synthetic`，`LaidLine.source_card` 标记源码卡 raw 行（`code.rs`/`layout.rs` 构造 false、`media_card` 合并源码卡行置 true），`query::caret::hit_editable_pos` 对 `HtmlBlock` 仅接受源码卡行（折叠/展开点击渲染文本、HTML 表格预览、图片均不落光标、不改 raw）；③ 媒体悬停胶囊不透明底色——app `overlay::paint_media_chrome` 媒体按钮底色从半透明 `code_pill_fill/hover` 改为不透明 `code_fill` / `code_border_hover`；`media_card::push_block_source_chrome` 的 `fill`/`hover_fill` 同步不透明，修复徽标 / 图片上透底导致图标几乎看不清；④ 测试：核心新增 `phase22_html_source::html_table_with_images_keeps_preview_non_editable_and_source_card_editable`（含图表格渲染预览不落光标 + raw 卡可编辑）、`phase22_media_blocks::media_hover_button_tokens_are_opaque`（亮暗不透明 token），更新 `m2_containers`（含图 HTML 展开可编辑 + 渲染预览不可落光标）、`m4_edit_display`（跨含图 HTML 块选区可编辑）、`phase22_html_source` / `phase22_html_media`（块级 raw 与 `<img>` 标签源码可编辑、标签偏移映射、不透明按钮 fill）；app 新增 `tests_phase22_html_edit.rs::html_table_with_images_expands_editable_raw_and_writes_back`（所有者 Kestray 表格 HTML 块级 raw 点击编辑写回 + 撤销），`html_image_block_sources_are_editable_including_img_tag` 替换旧只读测试（Block 1 块级 raw 与 `<img>` 标签卡键入写回 + 撤销，验证映射不破坏外层 `<p>`），更新 `tests_phase22_html` Block 1 展开可编辑断言；⑤ 文档：设计稿（保持 500 行）§1/§3/§4/§5/§6/§7/§9/§10、方案 §12、editing-flow-checklist D06/D07/D08/D09/D14、roadmap、CONTEXT 同步；门禁全绿（fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast` **1158 通过 0 失败 1 ignored** / `scripts/check-size` / `scripts/check-secrets` 通过）、安装版未重建。**复验补充（2026-12-25）**：ArcMD README 实测第 2 块原文是 Markdown `**Arc 风格的本地 Markdown 编辑器 — 纯 Go 原生构建，无 Electron / WebView。**`（双栏源码第 5 行），并非 HTML `<p align="center"><strong>…</strong></p>`；渲染不改写原文，该块仍是 Markdown 段落（保存写回仍为 `**…**`）；右侧居中来自同文件第 1 行 `<div align="center">` 的既有 HTML 对齐继承（`semantic/html/align.rs::track_align`，跨顶块状态栈至 `</div>`，与 GitHub README 语义一致），不是本轮或渲染把 Markdown 改写成 HTML。HTML 属性文本块支持仍保留兼容；核心新增 `html_text_block_smart_markup_never_turns_rendered_appearance_into_markdown_stars` 锁定 Smart 标记下 HTML 块渲染外观不出现 `**` 星号。
  - **七轮（2026-12-25，所有者反馈：ArcMD README 第 3 块文字链接点击弹浮层 + 徽标链接有的识别不出；全局带链接文字/图片/徽标统一标准；待所有者复验）**：① **统一链接浮层**——`HitPayload::Link { edit: Option<LinkEditTarget> }`（`LinkEditTarget::{Text(DocPos), InlineHtml(DocPos), HtmlText { block, ordinal }}`）与 `HitPayload::ImageLinkOpen { pos, index, name, url }`；编辑页主画布 `richtext/hits.rs::{hit_link_target, link_cursor, handle_link_click}` 消费：点击 Markdown/GFM 文本链接、行内 RawHtml `<a href>` 文本链接、HtmlBlock raw 文本链接（含 `<table>` 单元格文字链接）与图片/徽标本体都弹同一 `media_link` 「编辑链接」浮层（名称/地址 + 打开/移除/应用；本地相对路径/锚点与网络链接一视同仁，本地相对「打开链接」走 `handle_link_click(LinkClick::Link)`，网络走安全协议白名单 `open_in_browser`）；胶囊 Link 钮与图片本体结果一致，块级/放大/源码 `Action` 钮优先；点击由主画布消费，右键菜单与文本选区不再被遮挡；`Ctrl+K` 顶部条保留且链接浮层打开时可用。② **徽标链接识别修复**——`media_card::network_url` → `linked_url`（本地相对/绝对与网络非空 `LinkTarget::Url` 全部识别，不再只认 `http(s)://`）；混合段落/表格 Markdown 徽标把 `FlatInline.link` 补回 `ImageNode.link`；HTML 表格内图片统一进整块 raw 全图序（`html_bridge` 给 `LayoutCell.image_ordinals` 分配 `<img>` 序号；`image_link_html::images/info/edit/image_tag_at` 不再跳过表格图；`image_link_context_at/set_image_link_at/remove_image_link_at` 支持表格徽标），`layout_table` 传锚点后表格徽标也出 `MediaLink`、`ImageLinkOpen` 与 `ImageLinkEdit`。③ **HTML 文本链接核心事务**——`document::html_text_link_context/set_html_text_link/remove_html_text_link`（HtmlBlock raw 中按出现顺序定位第 N 个带 href 的 `<a>`，ordinal 含空文本 `<a>` 占位；改写名称/href 或移除外层 `<a>` 保留文字与邻居）；`document::inline_html_link_context/set_inline_html_link/remove_inline_html_link`（行内 `RawHtml` `<a href>` 包裹 Markdown 文本：`image_link_runs` 按 run 配对开/闭标签，改写 href、单纯文本 run 名称写回、移除标签保留文本；HTML 实体解码/转义沿用既有工具）；`RichEditor::set/remove_*` 一步撤销；布局侧 `Span.link_anchor` + `Span.inline_html_link`（`InlineNode::Link.anchor/raw_html` 经 `inline_flat` 展平传入），`inline_query` 生成文本链接编辑目标时取 UTF-8 字符边界内偏移；`LayoutBlock::to_semantic` 剥离布局元字段保持语义归一。④ 测试：核心新增 `tests/phase22_links.rs` 6 条（第 3 块 4 链接编辑目标与本地/网络写回、本地/网络/Markdown/表格徽标识别与写回移除、混合段落本地徽标、`<sub>` 行内 HTML 文本链接写回/移除、表格正文链接 ordinal 含空文本 `<a>`、场景命中与 Smart 标记）；app 新增 `richtext/tests_phase22_links.rs` 4 条（第 3 块点击本地/网络链接弹同一浮层并改写/移除、徽标与表格链接点击写回、`<sub>` 行内 HTML 链接改名/移除、普通文本点击仍落光标）；`phase22_html_media` 本地徽标链接断言更新、`structure_guard` 随 `hits.rs` 拆分更新；⑤ 文档：设计稿（保持 500 行）§1/§3/§7/§9/§10、方案 §13、editing-flow-checklist、roadmap、CONTEXT 同步；门禁全绿（fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast` **1168 通过 0 失败 1 ignored** / `scripts/check-size` / `scripts/check-secrets` 通过）、安装版未重建。已知边界：行内 RawHtml 链接名称改写仅支持单纯文本 run（嵌套格式时仅可改 href）；HTML 表格图 / 行内徽标仍无媒体源码卡；HTML 渲染外观仍不可落光标编辑；远程图未加载占位槽可点弹链接浮层但无放大钮；脚注/翻译等系统链接 `edit=None` 点击保持原行为。**复验通过（2026-12-25）**：所有者实机验收通过，后续 Block 4+ 下次继续；安装版重建：`cargo build --release -p aimio --locked`（4m05s）→ `ISCC.exe installer\aimio-md.iss`（4.28s）→ `dist\aimio-md-0.1.0-setup.exe` **8,348,399 B**（2026-12-25 19:18:15，0.1.0 未升）。
  - **八轮（2026-12-25，所有者反馈：预览页第 15 行徽标下方有 "Listed on Awesome MyGo" 文字，编辑页下没有了，「编辑页又自造基座了吗」；待所有者复验）**：① **根因**——三轮为让源码卡紧贴图片本体 8px，在编辑态独占图片路径 `layout_image_editing` 把 `layout_image_block` 的 `show_caption` 传 `false`（阅读态仍 `true`），于是 `[![Listed on Awesome MyGo](https://awesomemygo.dev/badge.svg)](https://awesomemygo.dev/apps/arcmd)` 这类独占链接包图徽标的 alt 题注只在预览页显示、编辑页消失，两态排版不一致。② **修复**——`typeset/source_box.rs::layout_image_editing` 改传 `show_caption = true`，编辑态独占图片（含链接包图徽标 / HTML 独占图块）与阅读态同排 alt 题注（不再自造缺题注的编辑排版）；媒体槽 / 焦点环仍围绕图片本体，题注计入块内容高，源码卡沿用五轮统一卡位公式位于块内容（含题注）下 8px（`height + 8z * progress`）。③ **测试**——`m4_edit_display::image_stays_preview_and_html_frontmatter_sources_in_editing` 改为断言编辑态保留 `Alt text` 题注且块高与阅读一致；`phase22_source_card::image_source_card_is_8px_below_image_without_caption_and_accents_when_active` 更名 `image_source_card_sits_8px_below_caption_and_accents_when_active` 并断言源码卡距块内容（含题注）8px 且题注位于图片与源码卡之间；新增 `phase22_source_card::linked_badge_caption_shows_in_editing_like_reading` 锁定链接包图徽标编辑态与阅读态同排 "Listed on Awesome MyGo" 题注、块高一致且媒体槽仍带链接。④ **文档**——设计稿 §1/§4/§9/§10、方案 §14、editing-flow-checklist D09、roadmap、CONTEXT 同步；门禁全绿（fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast` **1169 通过 0 失败 1 ignored** / `scripts/check-size` / `scripts/check-secrets` 通过）、安装版未重建（待所有者复验后再重建）。
  - **九轮（2026-12-25，所有者反馈：编辑页为焦点环整体下移而预览页没动，切换不在同一高度；无 align 文档徽标被统一居中（`gpui-kit\README.md`）；要求记坑；待所有者复验）**：① **两页同坐标（P-062）**——删除五轮为焦点环加的编辑态顶留 `media_card::top_inset`（`LayoutCache::layout` 的 `running_y` 两态都从 0 起），编辑与阅读共用 `tops`/`total_height`；焦点环负 y 上溢实际落在两页共用的 `page.top = 48px` 内，且 cpui 画布不裁剪自身矩形（P-015），无需下移排版。② **图片 / 徽标默认对齐跟随文档（P-063）**——`layout_flow.rs` 段落图片流 `flow_align`、`layout_html_group` 连续 HTML 图片组、`layout.rs` / `source_box.rs` 独占 `ImageBlock` 共五处 `unwrap_or(Align::Center)` 改为 `block.align.unwrap_or(env.align)`（段落图片流直接用已算出的 `align`）；`layout_image_block` 的 alt 题注对齐跟随 `align`（不再硬编码居中）；无 align 文档（gpui-kit README）徽标 / 图片左对齐，显式 `<div align="center">` / `<p align="center">` / `<center>` 继承仍居中且闭合不泄漏。③ **测试**——新增 `tests/phase22_align.rs` 3 条（无 align 文档段落徽标/独占徽标/HTML 徽标行左对齐；`<div align=center>` 居中；`<p align=center>` 居中且不泄漏到后续 Markdown）；`m3_image_pipeline::paragraph_mixed_images_share_single_wrapping_flow` 段落图片流断言改左对齐；`phase22_source_card::editing_top_inset_keeps_first_image_focus_ring_unclipped` 更名 `editing_and_reading_share_same_top_without_ring_inset`（两态 `tops[0]=0`、`total_height` 相等、`ring_rect.y<0`）；④ **统一基座边界守卫**——所有者质询「编辑页是不是私自打补丁」后复查：八轮（`layout_image_editing` 传 `show_caption=false`）与九轮（编辑态 `top_inset`）两处确实是编辑页专用分支覆盖了阅读态；其余 `editing` 分支只加编辑命中/模型映射（callout 标题、代码语言胶囊 Action、空段/空单元格零宽锚点、表格/行内 `keep_trailing`、Smart 标记开关默认关）或走同一阅读媒体函数（公式/Mermaid/图片折叠态、HTML 渲染外观）。新增 `tests/phase22_align.rs::editing_and_reading_share_block_heights_for_baseline_blocks`：对覆盖段落/标题/列表/引用/代码/GFM 表格（含空行）/HTML 块/公式/Mermaid/HTML 图/独占图/链接包图徽标/callout/任务/脚注定义的文档，逐块断言编辑态与阅读态 `height`、`top`、`total_height` 一致（两态不插入任何编辑补丁）。⑤ **记坑**——新增 `.agents/pitfalls/P-062-editing-reading-must-share-layout-coordinates.md`（含该守卫测试）、`P-063-default-alignment-follows-document-not-hardcoded-center.md`；⑥ **文档**——设计稿 §1/§4/§9/§10、方案 §15、editing-flow-checklist D06/D07/D09、roadmap、CONTEXT 同步；门禁全绿（fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast` **1173 通过 0 失败 1 ignored** / `scripts/check-size` / `scripts/check-secrets` 通过）、安装版未重建（八轮 + 九轮待所有者复验后一并重建）。
  - **十轮（2026-12-25，所有者反馈：链接浮层在文字/徽标/图片间冲突（光标滞留旧链接、乱跳/不显示），要求去掉浮层改 Ctrl+点击，并让所有徽标/图片带源码按钮与可展开源码框、一行多徽标源码框位置不变内容随徽标切换；待所有者复验）**：① **移除链接点击浮层（P-064）**——删除 `richtext/media_link.rs`、`RichEditorState.image_link_edit`、胶囊 `Link` 按钮（`media_card` 不再 push `MediaLinkEdit`）、`hits::render_hits` 的 `ImageLinkEdit` 渲染与 `pending_link`；`blocks::point_on_action` 只保留 `Action`（链接文字/图片普通点击照常落光标、拖选、双击选词）；根因是多目标浮层全窗遮罩只认胶囊 + 主画布 `handle_input` early-return + 外点 `refocus` 旧光标 + `handle_link_click` 主动 `select_caret` 同帧竞争；文字链接编辑保留 Ctrl+K / 右键顶部条。② **Ctrl+点击 + 悬停气泡**——`hits::{hit_link_target, link_cursor, open_link_at, render_link_hint}`：悬停文字链接或带链接图片/徽标显示气泡（链接地址 13px 单行截断 + 小字 `richtext-link-ctrl-hint`「按住 Ctrl 键可点击进入链接的地址」，锚定链接下方 8px、放不下翻上、clamp 窗口、无响应不挡点击）；`ui.input().command` 按住时悬停变 `Pointer`，按下不落光标（`ctrl_on_link`），Ctrl+点击打开（`http(s)/mailto` 走 `open_in_browser` 白名单，本地相对/`#anchor` 走 `handle_link_click(LinkClick::Link)`）；`input.rs` `opened_link` 跳过普通点击处理；i18n 中英新增 `richtext-link-ctrl-hint`。③ **所有行内徽标/图片只读源码卡**——新增 `typeset/source_scan.rs::markdown_image_sources`（扫描段落原文的 Markdown 图片、链接包图 `[![alt](src)](url)`、引用式与行内 HTML `<a><img></a>`/`<img>` 片段，跳过 code span）；`images::RowSource { text, offset, editable }`；`layout_paragraph` 用 `LayoutBlock.source` 原文给每图只读源码（`editable=false`，不进源码框 spans、不可落光标）；`layout_html_group` 的 HTML `<img>` 标签源保持 `editable=true`（映射整块 raw 可编辑）；`blocks::{is_source_fold_block, media_reveals}` 放行 `Paragraph`/`Table`；`toggle_source` 对只读槽不 `select_caret`；同段多徽标共用块下卡位（`height + 8z * progress`）与 `source_media = Some(index)`，点不同徽标源码按钮卡位与块高不变、内容切换，同目标再点收起。④ **测试**——核心新增 `tests/phase22_badge_sources.rs` 2 条 + `source_scan` 单测 1 条；`phase22_media_blocks` 徽标测试改为无胶囊按钮 + 整块 `ImageLinkOpen`；app `tests_phase22_links.rs` 重写 3 条（悬停文字/徽标/HTML 图片气泡、普通点击文字落光标 + `Ctrl+K` 顶部条、普通点击徽标不跳转、Ctrl+点击本地徽标打开目标文档；徽标源码按钮/共用卡位/按槽切换/再点收起；普通文本点击落光标），删除 `tests_phase22.rs` 两条旧浮层胶囊测试；⑤ **记坑**——新增 `.agents/pitfalls/P-064-multi-target-link-popover-conflicts-removed.md`；⑥ **文档**——设计稿 §1/§3/§7/§9/§10、方案 §16、editing-flow-checklist C02/C04/D06/D07/D08/D09/D14/F05、roadmap、CONTEXT 同步；门禁全绿（fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast` **1173 通过 0 失败 1 ignored** / `scripts/check-size` / `scripts/check-secrets` 通过）、安装版未重建（八~十轮待所有者复验后一并重建）。已知边界：行内徽标/图片源码卡只读展示/复制（源码框内编辑留后续）；GFM/HTML 表格内图片暂无源码卡；行内 RawHtml 链接名称改写仅支持单纯文本 run；脚注/系统链接也可气泡/Ctrl 打开。
  - **十一轮（2026-12-25，所有者反馈：编辑页 Ctrl 打开本地链接是 md 文档的，弹出新窗口打开、不影响当前编辑状态；其它格式本地文件（如 PDF）调本机默认关联软件打开，网址用本地浏览器（本机默认浏览器）；待所有者复验）**：① **链接打开分类（后端纯逻辑）**——`aimio-workspace::links::{OpenTarget, open_target(raw, current_document: Option<&Path>)}`：`Url`（`http(s)/mailto` 白名单）/ `Anchor`（同文档 `#slug`）/ `Document { path, anchor }`（存在的相对 Markdown）/ `LocalFile(path)`（存在的其它本地文件，支持 `#fragment` 与百分号解码）/ `Ignored`（空、其它协议 `javascript:`/`file:`、盘符绝对路径、不存在、无当前文档路径时的本地链接）；`resolve_link` 行为与原有测试不变。② **系统默认关联程序**——`workspace/reading_base/action.rs::open_in_default_app(path)`：Windows 直接 FFI `ShellExecuteW(null, "open", path, …)`（shell32，无 shell 拼接，不新增依赖）；macOS `open`；Linux `xdg-open`；`reading_base` 重导出。③ **多窗口独立会话**——新增 `crates/aimio-app/src/doc_windows.rs`：`DocWindows { next_id, pending, sessions: HashMap<Window, Box<App>> }`，编辑页 Ctrl+点击本地 md 只 `queue(path, anchor)`（不改当前窗口文档/光标）；主窗口帧末 `drain` 用 `ui.open_window(Window::named(("doc", id)), Options::new(标题).size/min_size（复用 boot 常量）.centered().decorations(false).app_id("Aimio-MD").icon(...))` 开独立新窗，并挂子会话 `App::new(None, mock, config.clone(), None, None, provider.clone())`（`config_file=None` 不写配置、「最近打开」不落盘，避免与主窗口并发覆盖；`startup_done=true` 跳过启动维护与 IPC）、`open_document(path)` 后 `layout=Preview`、`pending_anchor=anchor`、`offscreen_unlock=true`（解析就绪后 `poll_offscreen_unlock` → `toggle_lock()` 自动进入所见即所得编辑页）；`App::ui` 入口按 `ui.window()` 分派 `cpui::App::ui(child, ui)`；`App::update` 加 `doc_windows.retain(app.windows())` 回收已关闭窗口会话（保留最后窗口关闭即退出）；`close_requested(window)` 按窗口分派 `handle_close_request`（子窗口有未保存改动复用 `unsaved_dialog` 并 `ui.request_close()` 只关当前窗口）；`hits::open_link_at` 改按 `open_target` 分派：`Url` → `open_in_browser`、`Anchor` → 当前窗口跳锚点、`Document` → 新窗口队列、`LocalFile` → `open_in_default_app`、`Ignored` 静默消费；`boot` 窗口尺寸常量改 `pub(crate)` 复用。④ **测试**——`aimio-workspace::links` 新增 `open_target_classifies_urls_markdown_and_local_files`；app `tests_phase22_links.rs` 新增 `ctrl_click_local_markdown_opens_new_window_editing_without_touching_current_editor`（Ctrl+点击 `target.md#intro` → 主窗口文档/内容/编辑态不变，`doc_windows.sessions` 产生独立会话并带 `Preview`/`offscreen_unlock`/`pending_anchor`，独立 `Harness::with` 驱动子会话直到读盘解析落地并自动进入编辑页、显示 `Target doc`，主窗口仍原文档）、更新原本地徽标 Ctrl+点击用例为「新窗口 + 主窗口不变」。⑤ **文档**——设计稿 §1/§7/§9/§10、方案 §17、editing-flow-checklist C02、roadmap、CONTEXT 同步；门禁全绿（fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast` **1175 通过 0 失败 1 ignored** / `scripts/check-size` / `scripts/check-secrets` 通过）、安装版未重建（八~十一轮待所有者复验后一并重建）。已知边界：编辑页本地 md 每次 Ctrl+点击新开窗口（无按路径去重）；子会话不写配置/最近打开、不同步主窗口后续设置变更；主窗口关闭后若仍有子窗口，单实例 IPC 转交仍落主 App（不重开主窗口）；阅读页普通点击本地 md 仍同窗口导航；子窗口转场快照 `App::paint` 仍取主 App 状态；本地路径仅支持相对路径（盘符绝对路径与 `file:` 忽略）；PDF 等外部程序实机打开未由自动化测试验证（避免测试真实弹窗）。**复验通过（2026-12-25）**：八~十一轮所有者实机验收通过（含编辑页 Ctrl 点击本地 md 新窗口、PDF 等默认关联程序打开、URL 默认浏览器、链接普通点击编辑/悬停气泡/行内徽标只读源码卡、题注与对齐），后续 Block 4+ 下次继续；安装版重建：`cargo build --release -p aimio --locked`（3m42s）→ `ISCC.exe installer\aimio-md.iss`（4.19s）→ `dist\aimio-md-0.1.0-setup.exe` **8,321,305 B**（2026-12-25 21:12:17，0.1.0 未升）。
  - **十二轮（2026-12-25，所有者反馈：图片的蓝色焦点环比图片大出一圈，要求跟着图片大小；待所有者复验）**：① **根因**——`typeset/media_card.rs::register_media` 对非公式/图表媒体 `ring_rect = chrome_rect` 四边外扩 `RING_PAD * z`（8z）且 `ring_radius = max(spec.radius, 8z)`；图片槽 `chrome_rect == rect`（图片本体），本可直接贴合。② **修复**——图片 / 徽标 / 表格图 `ring_rect` 改为 `spec.chrome_rect`（不外扩）；`ring_radius` 改为 `spec.radius`（图片/徽标 = 图片自身圆角 `image_corner_radius`，小徽标圆角随短边缩小；公式 / 图表 `spec.radius = 8z` 与原一致）；删除不再使用的 `RING_RADIUS`；公式 / 图表环（横向内容列全宽 + 上下外扩 8z）与按钮组位置均不变；`hit_rect` 收紧为媒体本体 ∪ 按钮，`media_hover_at` 第 3 步对图片不再有外扩容差（不会因图片外 8px 空白出环）；源码卡展开态环仍贴合图片本体。③ **测试**——`phase22_source_card::editing_and_reading_share_same_top_without_ring_inset` 改断言独占图片 `ring_rect == rect`（x/y/宽/高）、`ring_rect.y >= 0`、`ring_radius == Item::Image.radius`；`phase22_badge_sources::paragraph_badges_have_read_only_sources_and_shared_switchable_card` 加行内徽标槽 `ring_rect == rect` 且圆角跟随徽标圆角；`phase22_media_blocks` 公式槽断言不变并通过；全量 **1175 通过 0 失败 1 ignored**。④ **文档**——设计稿 §1/§4/§9/§10、方案 §18、editing-flow-checklist D09、roadmap、CONTEXT 同步；门禁 fmt / clippy `-D warnings` / `check-size` / `check-secrets` 通过；待所有者复验，验收后再重建安装版（当前 `dist\aimio-md-0.1.0-setup.exe` 仍为 8,321,305 B 的十一轮验收包）。
  - **十三轮（2026-12-25，所有者反馈：公式 / 图表类焦点环上下外扩 4 就够了，正好与源码框间距 4，原本两个边重叠导致视觉边很粗；待所有者复验）**：① **改动**——`typeset/media_card.rs` 新增 `FORMULA_RING_PAD = 4.0`（z 尺度）；`register_media` 对 `MediaKind::Math | MediaKind::Mermaid` 的 `ring_rect` 上下 pad 由 `RING_PAD * z`（8z）改 `FORMULA_RING_PAD * z`（4z）：横向仍内容列全宽，环顶 = 内容顶 - 4z、环底 = 内容底 + 4z，圆角仍 `spec.radius`（8z）；`RING_PAD = 8.0` 仍用于按钮组内缩与源码卡最小高（不动）；源码卡间距 `CARD_GAP * z`（8z）不变 → 环底与卡顶留 4z 缝不叠边；`media_hover_at` 第 3 步对公式 / 图表上下容差随之 4z。② **测试**——`phase22_media_blocks` 公式槽断言加 `ring_rect.y = chrome_rect.y - 4` / `ring_rect.height = chrome_rect.height + 8`；`source_card_is_8px_below_media_without_divider_and_uses_accent_when_active` 断言 `ring_bottom = math_bottom + 4` 且 `border.y - ring_bottom = 4`（不重叠）；全量 **1175 通过 0 失败 1 ignored**。③ **文档**——设计稿 §1/§3/§9/§10、方案 §19、checklist D06/D07、roadmap、CONTEXT 同步；门禁 fmt / clippy `-D warnings` / `check-size` / `check-secrets` 通过；未重建安装版（十二~十三轮待复验，验收后再重建）。
  - **十四轮（2026-12-25，所有者反馈：展开的源码框里的源码要加上源码语法高亮；待所有者复验）**：① **语言表补齐**——`render/highlight/lang` 新增 `MERMAID`（graph/flowchart/sequenceDiagram/classDiagram/subgraph/end/participant/note/loop/alt/classDef/style/click/direction… 关键字、方向 builtin TB/TD/BT/RL/LR、`%%` 行注释）与 `LATEX`（`%` 行注释、`\cmd` 命令）；`Language` 新增 `backslash_commands`（`lexer/more1.rs::token` 遇 `\` 扫字母命令推 `Keyword`，`\%`/`\\`/`\,` 等转义成对跳过防 `\%` 误判注释）；`ALL` 末尾追加两者（既有 `fence_language` u8 索引不变）、`FENCE_ALIASES` 加 `mmd → mermaid`（`tex`/`ltx` 经 extensions 命中）；未知语言回退纯文本。② **带色合成原子**——`typeset/inline_flat.rs::FlatInline` 新增 `color: Option<Color>`；新增 `synthetic_highlighted_at(text, offset, language, syntax, base)`：`highlight_source` 按行 token 切片段（`TokenKind::Text` 与间隙 = `colors.code_text`，其余 `SyntaxColors::of(kind)`），每片段 `SourcePiece { len, offset: Some(offset + 字节位置) }` 保持模型偏移连续，行末含换行/空行保留换行；`inline_spans.rs::text_atom_style` 在 kbd > link > code 之后、base_color 之前用 `atom.color` 覆盖颜色。③ **源码卡接入**——`media_card.rs::layout_source_card` 新增 `language: Option<&'static Language>` 参数并用 `synthetic_highlighted_at(..., &colors.syntax, colors.code_text)`；`source_language(kind, source)`：公式 → `latex`、Mermaid → `mermaid`、HTML 块级 raw 固定 `html`、图片槽源码按 trim 开头 `<` 判 `html`（`<img>` / 行内 `<a><img>`）否则 `markdown`（`![alt](url)` / 徽标源码）；高亮只改 `Item::Text` 颜色，文本 / 模型偏移 / spans / leaves / 源码编辑选区撤销写回全部不变；颜色随 `DocumentColors.syntax` 亮暗主题。④ **测试**——新增 `phase22_media_blocks::source_cards_highlight_syntax_with_theme_colors`（公式 `\frac` keyword 色 / `% note` comment 色、Mermaid `graph` keyword 色 / `%% note` comment 色、HTML 块 raw `<div` 原文完整且出现非 `code_text` 语法色）；`phase22_source_card` 展开态断言 Markdown 图片源码卡存在非 `code_text` 语法色；`render::highlight::common_languages_produce_tokens` 更新 Mermaid/LaTeX 词法、`\%` 非注释、未知语言仍 `None`；全量 **1176 通过 0 失败 1 ignored**。⑤ **文档**——设计稿 §1/§2/§6.3/§9/§10、方案 §20、checklist D06/D07/D08/D09/D14、roadmap、CONTEXT、`crates/aimio-markdown/README.md` 同步；门禁 fmt / clippy `-D warnings` / `check-size` / `check-secrets` 通过；未重建安装版（十二~十四轮待复验，验收后再重建）。
  - **十五轮（2026-12-25，所有者反馈：公式/图表还要改小，改成 2；待所有者复验）**：`typeset/media_card.rs` 的 `FORMULA_RING_PAD` 由 `4.0` 改为 `2.0`（z 尺度）；公式 / 图表 `ring_rect` 上下各外扩 2z（环顶 = 内容顶 - 2z、环底 = 内容底 + 2z），横向仍内容列全宽、圆角仍 8z；源码卡顶仍内容底 + 8z → 环底与卡顶留 6z 缝不叠边；图片 / 徽标环（十二轮）仍贴合本体；`RING_PAD = 8.0` 仍用于按钮组内缩与源码卡最小高；`media_hover_at` 第 3 步对公式 / 图表上下容差随之 2z。测试：`phase22_media_blocks` 公式槽断言改 `ring_rect.y = chrome_rect.y - 2`、`ring_rect.height = chrome_rect.height + 4`；源码卡测试改 `ring_bottom = math_bottom + 2`、`border.y - ring_bottom = 6`；全量 **1176 通过 0 失败 1 ignored**；文档设计稿 §1/§3/§9/§10、方案 §21、roadmap、checklist D06/D07、CHANGELOG、CONTEXT 同步；门禁 fmt / clippy / check-size / check-secrets 通过；未重建安装版（十二~十五轮待复验）。
  - **十六轮（2026-12-25，所有者反馈：表格右上角复制/源码按钮移到表右边以外、复制去文字、图标与源码上下排列；表格内徽标/小头像加源码按钮、表格内文字可编辑；表外复制适用所有表格含阅读页；待所有者复验）**：① **复制图标外移**——`typeset/blocks_table.rs` 的 `TableCopy` 改为 24×24 纯图标 `BlockChrome`（`text` 空、`code_fill` / 悬停 `code_border_hover` / `code_header_ink`，`copied` 期 `Check` + `code_copied_fill/ink`），位置 `x = origin_x + min(total, width) + 4z`、`y = origin_y`（GFM / HTML、编辑 / 阅读统一表右上边外）；`media_card.rs::push_block_source_chrome` 发现本块 `TableCopy` 时把 HTML 表块级源码钮放其正下方同列（`y = copy.y + 24 + 4z`）；`table_tsv` 迁 `typeset/table.rs::tsv`（blocks_table 守住 600 行）。② **悬停/命中**——`query::interactive_block_at_inner` 放宽到 `width.max(chrome 最右缘)` 并识别 chrome 命中（含低于短块高度的堆叠源码钮），阅读态 `interactive_block_at` 对带 chrome 的 HTML 表格也返回块（表外复制图标可悬停显示与点击）。③ **HTML 表格图片源码**——`semantic::source::LayoutCell` 新增 `image_tags: Vec<Option<(String, usize)>>`，`html_bridge::html_table_to_layout(raw, ...)` 用 `document::html_image_tag_at(raw, ordinal)` 取 raw `<img>` 标签与起始偏移；`layout_table` 转 `RowSource { editable: true }` 传 `layout_image_row` 并把槽 `source_x/source_width` 设为表 `origin_x/width`（源码卡整表宽落表下）；槽按钮=放大（就绪）/源码，展开卡 HTML 高亮可编辑、光标落 raw 标签偏移。④ **HTML 表格文字原地编辑**——`semantic/html/parse.rs` 的 `Node::Text` 改 `TextNode { text, source }` + `decode_text(raw, base)`（实体独立段记录 raw 偏移）；`tree::Piece.source` 经空白折叠逐字保留偏移（合成空格 None）、`flush_runs` 裁尾同步裁源；`html_bridge::{table_pieces_to_sourced, html_table_to_layout}` 让 HTML 单元格 `path = PlacePath::Text`、链接源 `Children` 保留；`layout_table` 给单元格文本 `LaidLine.html_table = true`（`LaidLine` 新增字段；HTML 空单元格不造锚点行）；`layout_html_group` 编辑态仅把非 `html_table` 行 spans 置 `Synthetic`；`hit_editable_pos` 对 HtmlBlock 接受 `source_card || html_table` 行；点击/键入/删除/撤销经既有 `source_context` + `edit_source_block` 写回整块 raw（嵌套 `<strong>`/`<a>`、实体、空白折叠映射不漂移；非表格 HTML 渲染外观仍不可落光标）。⑤ **测试**——核心新增 `tests/phase22_table_actions.rs` 3 条（HTML 表外复制/源码纯图标堆叠与越列悬停；GFM 表外复制 + 阅读悬停/copied 名；HTML 表格嵌套链接/实体逐字 raw 映射且非表格 HTML 不可落光标）；`phase22_html_source::html_table_text_is_directly_editable_and_block_source_card_stays_editable` 改断言表格渲染文字直接落光标；`phase22_html_media::html_image_blocks_expose_folded_sources_including_table_cell_images` 改断言 HTML 表格图可编辑 `<img>` 标签源码槽/整表宽卡/源码钮；app 新增 `tests_phase22_html_edit::kestray_table_text_edits_in_place_and_images_and_outside_buttons_work`（完整 Kestray 表表外图标悬停点击、表格文字输入写回撤销、头像/徽标源码卡按槽切换并落标签偏移）；`reading_base/tests.rs` 新增 `base_html_table_copy_icon_outside_table_still_copies_in_reading`；全量 **1181 通过 0 失败 1 ignored**。⑥ **文档 / 边界**——设计稿 §1/§2/§4/§5/§6/§7/§9/§10、方案 §22、roadmap、checklist D08/D09/D14、CHANGELOG、CONTEXT 同步；GFM 表格内图片仍无源码卡；表格文字写入走 raw 偏移（映射边界退格/跨单元格删除按源码编辑语义）；极窄全宽窗口下表外按钮可能越过右侧页边距；门禁 fmt / clippy `-D warnings` / `check-size` / `check-secrets` 通过；未重建安装版（十二~十六轮待复验，验收后再重建）。
  - **二十轮（2026-12-25，所有者复验十九轮反馈：忘了图标底色就是 24×24 的；24 + 滚动条极限 12 + 预留保险余量 2 = 38，左右都留 38；之前右边留对了、左边小了；最早 24 是按 18 小图标 4 滚动条的，现在滚动条默认 + 图标加到 24，页边距也要加；待所有者复验）**：**口径**——表外操作图标底色 24×24 贴列右占内侧 24；右侧滚动条 overlay 极限宽 12（条最宽 10 + 距边 2）+ 保险 2 = 14，右侧共 24+14=38；左右对称左侧也 38。**改动**：① `crates/aimio-markdown/src/render/reading.rs` 新增 `pub const SCROLLBAR_OVERLAY: f32 = 14.`（极限 12 + 保险 2）与 `pub const PAGE_MARGIN_X: f32 = 38.`；`geometry()` 取 `let margin = typo.page.margin_x.max(PAGE_MARGIN_X)`（`Typography.page.margin_x` 基础仍 24、缩略图 `scaled` 不动），`available = (pane − margin×2).max(1.)`、`side_space = ((pane − column)/2).max(margin)`（全宽/窄窗左右各 38 对称，不扣滚动槽）；② 不启用 `.scrollbar_gutter()`（滚动条 overlay 不参与列居中）；表外复制/HTML 表源码图标仍贴表右缘（`btn_x = right_edge`，24 宽落右侧 38 内侧 24，外侧 14 留给滚动条 overlay 与保险）；③ 预览/双栏右栏/编辑/翻译四页共用 `geometry` 与滚动壳同步；不动 `Typography::scaled` 与源码编辑器页。**测试**：core `geometry_tests` 更新为 38 口径（标准 1400 side 290 且对称 `2*290+820=1400`、full 1400 列 1324/side 38、窄 600 列 524/side 38、split 700 列 624/side 38、小 pane side 38）；app Kestray 全宽段断言 `PAGE_MARGIN_X == 38`、`col_x == 38`、`2*col_x + col_w == 窗口宽 − 侧栏宽`、复制右缘 ≤ `col_w + 24`；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 断言 `SCROLLBAR_OVERLAY == 14`、复制右缘 ≤ `窗口宽 − 14`（若 margin 回 24 则 copy 右缘 = 窗宽失败）；全量 **1182 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / check-size / check-secrets 通过。**文档 / 边界**：设计稿 §1/§2/§5/§9/§10、方案 §26、roadmap、checklist D08/D14、`layout-standards.md` §3、`visual-baseline.md` 页面框口径、CHANGELOG、CONTEXT、`crates/aimio-markdown/README.md` 同步；源码编辑器页不在四页口径内；未重建安装版（十二~二十轮待复验）。**复验通过（2026-12-26）**：十二~二十轮所有者实机验收通过（编辑页提升到可用，本轮长工作收口），后续 Block 4+ 下次继续；安装版重建：`cargo build --release -p aimio --locked`（3m46s）→ `ISCC.exe installer\aimio-md.iss`（4.22s）→ `dist\aimio-md-0.1.0-setup.exe` **8,328,582 B**（2026-12-26 00:43:50，0.1.0 未升）。
  - **十九轮（2026-12-25，所有者复验十八轮反馈：左右不对称、左小右大，只计算了右边滚动条让位；不用计算滚动条，只给左右数值一样；待所有者复验）**：**根因**——十八轮在文档滚动容器启用 `.scrollbar_gutter()`（右侧固定 14 padding）并让 `geometry()` 先扣 14 再算列宽，列居中于 `pane − 14`：全宽/窄窗列左到 pane 左 24、列右到 pane 右 38（差 14）。**改动（撤回滚动条让位）**：① `crates/aimio-markdown/src/render/reading.rs` 删除 `SCROLLBAR_GUTTER` 常量，`geometry()` 恢复 `available = (pane − margin×2).max(1.)`、`side_space = ((pane − column)/2).max(margin)`（列 + 两侧页边在整块 pane 内对称，全宽/窄窗左右各 24）；② `reading_base/shell.rs::reading_scroll_shell` 与编辑页 `richtext/mod.rs` 的 `ui.scroll()` 移除 `.scrollbar_gutter()`（滚动条 overlay 不参与列居中）；③ 保留十八轮表外复制/HTML 表源码图标贴表右缘（24 宽占满右 24 页边，图标 16 居中自带视觉 4）；④ 预览/双栏右栏/编辑/翻译仍共用 `geometry` 与滚动壳，四页同步；`Typography::scaled` 与源码编辑器页不动。**测试**：core `geometry_tests` 恢复不扣槽期望（标准 1400 side 290、full 1400 col 1352/side 24、窄 600 col 552、split 700 col 652）并增左右对称断言 `2*side_space + column == pane`；app `kestray_table_...` 全宽段增 `2*col_x + col_w == 窗口宽 − 侧栏宽`（带槽时差 14 会失败；已通过）；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 去掉槽左断言、改断言复制图标不越出窗口右缘；全量 **1182 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / check-size / check-secrets 通过。**文档 / 风险**：设计稿 §1/§2/§5/§9/§10、方案 §25、roadmap、checklist D08/D14、`layout-standards.md` §3、CHANGELOG、CONTEXT、markdown README 同步；滚动条 overlay 显示时可能叠到右侧 24 页边（表外图标）——按所有者口径不为滚动条让位；源码编辑器页不在四页口径内；未重建安装版（十二~十九轮待复验）。
  - **十八轮（2026-12-25，所有者复验十七轮通过后反馈：全宽状态左右页边留 24 是为了放图标，现在窗口拉窄、正文压到极限或全宽时图标和滚动条打架、页边距缩少了；页边距要调到 24，预览页/双栏页/编辑页/翻译页都要同步；待所有者复验）**：**根因**——`typography.from_reading` 页面框固定 24 本身正确；文档滚动容器未启用官方滚动槽（cpui `GUTTER = 10 + 2×2 = 14`），竖向滚动条出现时 cpui 给 scroll 内容加 `padding.right = 14`，而 `geometry(pane)` 仍按 `pane − 48` 算列宽并让列在 `pane − 14` 内居中 → 全宽/窄窗实际左右留白只有 `24 − 7 = 17`，且表外复制/源码图标从列右 `+4z` 起占 28px，超出 24 页边并压入滚动槽/滚动条。**改动**：① `crates/aimio-markdown/src/render/reading.rs` 新增 `pub const SCROLLBAR_GUTTER: f32 = 14.`；`geometry()` 先 `usable = (pane − 14).max(1.)` 再 `available = (usable − margin×2).max(1.)` 得列宽，`side_space = ((pane − 14 − column)/2).max(margin)`（全宽/窄窗 = 24；右侧到槽左同为 24）。② `reading_base/shell.rs::reading_scroll_shell` 与编辑页 `richtext/mod.rs` 的 `ui.scroll()` 加 `.scrollbar_gutter()`（始终预留 14 槽，滚动条显隐不跳动）；预览页（单栏阅读）、双栏右栏（`reading(app, ui, false)`）、编辑页、翻译页（`translate_base` 共用 `reading_scroll_shell` + `panes` 传入 `geo`）四页同步；不动 `Typography::scaled`（仅缩略图内部按比例缩放用）与源码编辑器页。③ `typeset/blocks_table.rs` 表复制图标 `btn_x = right_edge`（去 `+4z`）：24×24 按钮正好占满右侧 24 页边（图标 16 居中自带视觉 4 间距），HTML 表源码钮 `x = copy.x` 同列堆叠。**测试**：core `render/reading.rs::geometry_tests` 更新扣槽期望（标准 1400 `side_space = 283`；full 1400 列 `1338` 且 `side_space = 24`；窄 600 列 `538`；split 700 列 `638`；小 pane 仍 24）；`phase22_table_actions.rs` 断言表外复制贴表右缘、右缘 ≤ 列宽 + 24；app `kestray_table_...` 增 `BodyWidth::Full` 后 `col_x == 24` 与复制按钮右缘 ≤ `col_w + 24`；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 增窄窗复制右缘 ≤ `窗口宽 − 14`（反证：临时去掉 `.scrollbar_gutter()` 时 copy 右缘 993 > 986 失败，已恢复）；全量 **1182 通过 0 失败 1 ignored**（gallery 转场快照 flaky 一条重跑通过）；fmt / clippy `-D warnings` / `check-size` / `check-secrets` 通过。**文档 / 边界**：设计稿 §1/§2/§5/§9/§10、方案 §24、roadmap、checklist D08/D14、`docs/design/ui/layout-standards.md` §3、CHANGELOG、CONTEXT、`crates/aimio-markdown/README.md` 同步；源码编辑器页（单栏源码/双栏左栏）不在四页口径内；未重建安装版（十二~十八轮待复验）。
  - **十七轮（2026-12-25，所有者复验反馈：表格内 Kestray 链接之后的文字无法点击进光标；表外复制/源码按钮有气泡、可点击但不显示图标；其余通过；待所有者复验）**：① **链接后文字不可点**——根因：`<br>` 在 `semantic/html/table.rs::cell_pieces` 变成合成空格 Piece（`source` 空），`tree.rs::push_text` 合并同样式 Piece 时未补缺额 `SourcePiece` → `Piece.text.len() != source 总长`，`inline_spans::source_pieces` 把整段退化为 `(len, None)`/`Synthetic`；且 `layout_flow.rs` 编辑态清理对跨行折行 span 要求整段落入单行 `html_table` 行（Kestray `<br>` 后正文跨两行）→ 链接后的正文整段 `Synthetic`（链接前与 `<strong>` 单独成段的文字不受影响）。修复：`table.rs::push_space` 合成空格带 `SourcePiece { len: 1, offset: None }`；`tree.rs::push_text` 合并前补齐 `last.text.len() - covered` 的 `None` 片段保 text/source 等长；`layout_flow.rs` 对 `out.spans` 按 `html_table` 行逐段覆盖判断（跨行 span 不再整段落 `Synthetic`，非表格渲染行仍 `Synthetic`）；Kestray `<br>` 后正文恢复 `Consecutive(raw "按下…")`，点击落光标、键入写回、撤销正常。② **表外图标不显示**——根因：编辑页 `ui.canvas(Sizing::FILL, total_h)` 与阅读页 `CpuiPaint` canvas 宽度均等于内容列宽，cpui 只绘制节点 `clip ∩ rect` 内命令，表外复制/源码图标（列右缘 + 4z 起）整块被裁剪，命中与无障碍 tooltip 仍正常（表现为有气泡可点击但无图标）。修复：`typeset/types.rs::LaidDoc::chrome_overhang(column)` 求块级 chrome 右缘超出列宽最大值；编辑页 `richtext/mod.rs` 与阅读页 `reading_base/mod.rs` 以 `width + overhang.min(side_space)` 作为 `PaintConfig.width` 与 `ui.canvas` 宽度（列容器固定宽、画布左对齐向右延伸进页边留白，限幅不超 pane 不出横向滚动）；`reading_base::render_document` 新增 `side_space: f32` 参数，`panes.rs` 与 `translate_base.rs` 传 `geo.side_space()`。③ **测试**——核心 `phase22_table_actions.rs` 新增 `html_table_br_separated_text_keeps_raw_mapping_across_wrapped_lines`（Kestray `<br>` 后跨行 span 映射 raw、点击命中、`chrome_overhang` 等于表外图标右缘溢出）；app `kestray_table_text_edits_in_place_and_images_and_outside_buttons_work` 增 `<br>` 后正文点击写回撤销 + 悬停复制图标后快照中心 16×16 深色图标像素断言（已反向验证：canvas 不扩宽时 0 像素失败）；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 增同款深色像素断言（反向验证有效）；全量 **1182 通过 0 失败 1 ignored**。④ **文档 / 边界**——设计稿 §1/§2/§4/§5/§6/§7/§9/§10、方案 §23、roadmap、checklist D08/D14、CHANGELOG、CONTEXT、`crates/aimio-markdown/README.md` 同步；极窄全宽窗口（页边留白小于按钮外溢）仍可能裁最右数像素（标准列宽留白内完整）；门禁 fmt / clippy `-D warnings` / `check-size` / `check-secrets` 通过；未重建安装版（十二~十七轮待复验，验收后再重建）。
  - **五轮（2026-12-25，所有者 Block 1/2 实机验收反馈 5 项；待所有者复验）**：① 焦点环上缘不被裁——`LayoutCache::layout` 编辑态文档顶留 `8z`（`media_card::top_inset(editing, style)`，阅读态仍从 0 起），首块媒体焦点环 `ring_rect.y` 落回画布内；② 源码卡自适应布局——删除固定 `28z` 卡头 / 分隔线，卡高 = `pad_y * 2 + content_h`；复制 / 关闭 24×24 按钮移至右上角与首行源码同行（关距右 4、复制间距 4），`inline::layout` / `wrap_styled` 新增仅首行收窄 `first_line_width`（首行正文在复制钮左侧换行、后续行恢复全宽），逐行显现动画同步；③ 全页单源码框——`RichEditorState.source_open: Option<BlockId>` + 新增 `source_fading: Option<BlockId>`，全页单一 `motion::fold(ui, "media-source", is_open)` key；打开新块 / 换目标立即替换旧卡（旧卡当帧收起不共存，`source_media` 只留新块），显式关闭（同目标再点 / 关闭钮 / Esc）保留渐退；`media_reveals` 仅保留当前 / 渐退块目标并写 `BlockUiState`；④ 只读卡禁光标编辑——`aimio-editor::source_context` 对含图 `HtmlBlock` 返回 `None`，app `source_card_editable` 统一判定（`source_active` 仅可编辑目标置位），点击只读块级 / `<img>` 源码卡不落光标、键入不改 raw；⑤ 卡位公式统一——媒体卡与 HTML 块级卡均 `height + 8z * progress`（当前块内容下边向下 8px），删除 `MediaSlot/MediaSpec.content_bottom`；测试：核心新增 `source_card_buttons_share_first_line_and_text_wraps_before_them`（`phase22_media_blocks.rs`）与 `editing_top_inset_keeps_first_image_focus_ring_unclipped`（`phase22_source_card.rs`）；app 新增 `opening_another_block_source_replaces_the_previous_card_only` 与 `image_block_source_cards_are_read_only_and_reject_caret_entry`（`tests_phase22_html.rs`）；`tests_m1c` 首行工具栏断言随编辑态顶留白调整（不遮挡选区）；文档：Phase-22 设计稿（500 行内）§4/§5/§6/§9/§10、方案 §11、editing-flow-checklist D06~D09/D14、roadmap、CONTEXT 同步；门禁全绿（fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast` **1154 通过 0 失败 1 ignored** / `scripts/check-size` / `scripts/check-secrets` 通过）、安装版未重建。
  - 已知边界（十轮更新）：链接浮层已移除（改普通点击编辑 + 悬停气泡 + Ctrl/Command 点击打开）；行内 Markdown/HTML 徽标与图片有只读源码卡（原文片段、同段共用卡位按槽切换；源码框内编辑留后续）；GFM/HTML 表格内图片暂无源码卡；HTML 块级完整 raw 与 HTML 独占图/HTML 徽标 `<img>` 标签源码卡已开且可编辑；编辑态独占图片与阅读态同排 alt 题注（八轮恢复，源码卡在块内容含题注下 8px）；远程 / 本地图片未加载或失败时槽可悬停 + Ctrl+点击/气泡但无放大钮（就绪后出现）；本地相对与网络链接统一为悬停气泡 + Ctrl+点击打开（相对链接按文档链接解析）；ArcMD README Block 3 文字链接 / 徽标已落地，后续 Block 继续。
  - 测试：新增核心 `tests/phase22_media_blocks.rs`（折叠 / 源码卡进度裁剪 / 全宽公式环 / 槽命中）与 `tests/phase22_html_media.rs`（行内拆分 `<a><img>` 编辑与移除、`<picture>` 块保留 source、裸 HTML 块 `<img>` 序号与槽映射）、`document::image_link` 单测（逐徽标 / 逐图写回、引用转内联、校验、HTML 转义往返）；`tests/m2_code_table.rs` 增悬停胶囊场景换色与「胶囊不在 layout items」断言；app `richtext/tests_phase22.rs`（公式悬停开关/复制/Esc、键盘进入自动展开、Mermaid viewer、图片源码编辑、徽标链接面板逐项写回与校验、HTML 行内链接面板编辑/移除、滚动后悬停/点击/放大保持位置、悬停 `last_misses == 0`）；`workspace/reading_base/tests.rs` 阅读页代码 / 表格悬停不重排与悬停色断言；旧公式 / Mermaid 编辑态测试适配默认折叠。三轮新增 core 测试 3 个（`phase22_media_blocks` 源码卡间距/分隔线/蓝环、`phase22_source_card` 图片源码卡、`phase22_html_media` HTML 图/表格无源码）与 app 测试 1 个（`html_images_and_markdown_tables_have_no_source_card_in_editing`），`inline_image_click_no_longer_opens_bare_edit_bar` 替换旧图片面板测试。门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked --no-fail-fast`（**1145 通过 0 失败 1 ignored**）、`scripts/check-size`（仅既有 briefs/tmp 软上限提醒，全部源文件与测试 ≤600 行，设计稿 500 行）、`scripts/check-secrets` 通过。
- **Q-216 宫格文件夹卡「N 项」改为当前层支持格式文件数（2026-12-25；按所有者要求调整；所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - 宫格/资料库根视图文件夹卡的项数只统计**当前文件夹直接一层**的支持格式文件数（不含子目录、不递归更深层）；当前层没有文件时即使子目录里有文件也显示 `0 项`。打开到哪一层就统计该层。
  - `aimio-gallery`：`entries_from_listing` 用文件夹摘要的 `file_count`、`GalleryEntry::base`/`workspace_entries` 只计直接 `Kind::File` 子项、`workspace_entry_from_listing`/`workspace_entry_from_root_summary` 分别取本层文件列表/直接文档数；空目录隐藏条件仍看直接子目录+文件总数（只含子目录的文件夹保留卡片并显示 0 项）。
  - 回归：`index_tests` 新增「当前层只有子目录、子目录里有文件 → 卡片显示 0 项」，`entries_from_listing`/`folder_front`/`workspace_view`/`roots_view` 计数断言更新为本层文件数口径。
  - 文档：`gallery-cards.md` §2.4、`pages.md` 资料库根视图、`q-156` 方案计数口径同步。
  - 内存实测（2026-12-25，离屏独立子进程 × 5 次中位数；Windows private commit / working set，MB；合成目录仅文件夹卡）：空目录 8.50/18.14；8 文件夹（各本层 20 篇+深层 20 篇）关统计 9.34/18.90、仅加载统计摘要 9.55/19.18（+0.21/+0.28）、统计+前纸缩略 10.24/20.66（+0.90/+1.76）；200 文件夹（各本层 5 篇+深层 5 篇）关 12.42/21.56、摘要 12.61/21.80（+0.19/+0.24，仅可见/预加载 16 张卡加载摘要）、统计+前纸缩略 13.10/23.35；8 文件夹各本层 500 篇 关 11.27/20.62、摘要 11.50/20.96（+0.23/+0.34）、统计+前纸缩略 12.08/22.44。结论：统计数字自身仅约 +0.2 MB（可见 8–16 卡，不随文件夹总数/本层文件数增长），主要增量来自文件夹前纸缩略（既有行为）。
  - 验收与安装版：所有者 2026-12-25 实机验收通过（另确认宫格页内存占用大主要来自缩略图与页面上的文件夹/文档卡片，切列表视图内存明显下降；维持现状不另改）；`cargo build --release -p aimio --locked`（3m26s）→ `ISCC.exe installer\aimio-md.iss`（3.98s）→ `dist\aimio-md-0.1.0-setup.exe` **8,287,574 B**（2026-12-25 10:08:52，版本 0.1.0 未升）。
- **Q-215 修复审计 35 全部发现（2026-12-25；按所有者指示修复 [调研 35](docs/design/research/35-ponytail-audit-2026-12-25.md) 20 条编号发现 + 1 条未编号 Should + 13 条 Nice 未编号项；所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - Must（新状态层「失效与清理」面）：① 阅读视图「清除译文缓存」对新分域布局失效——`clear_cache_directory` 递归遇 `translation/` 改为整目录删除（与设置页 `clear_all_caches` 同口径），桶/域内文件全部可删；② 开箱默认域错位——未配置免费源时域判定/scope 与 provider 构建同口径回退 `FreeSource::ALL[0]`（开箱免费源译文不再落 model 域、首次选源不再集体重翻）；③ 删目录→重建同名读到「幽灵」节点——`apply_tree_change` 重写父节点时剪除已消失子目录的节点文件（`write_dir_node_pruning_gone_children`），`forget_dir_cache_under` 同前缀清 `sidebar_loaded`/`sidebar_wants`/在途读盘；④ 外部修改零失效——节点文件记录目录自身 mtime（`DirNode.dir_mtime`，节点版本 v4），命中校验比对不一致走 live 重读，协同场景可自愈；⑤ 宫格空文件夹卡摘要回填后消失——`entries_from_listing` 增加 `keep` 例外（本会话新建目录），回归 Q-052「新建文件夹要立刻可见」。
  - Should：⑥ 引擎域/工作区切换 × 后台读盘落地竞态——`LoadedDocument` 捕获域与工作区列表，落地不匹配按当前值重读缓存（不再跨域混写/重翻）；⑦ 远程图 Failed 终态跨文档滞留——`clear_remote` 一并清远程会话状态机，同 URL 切文档后可重试；⑧ Loading 骨架期解锁编辑页拦截（不再建空会话被磁盘全文覆盖输入）；⑨ 读盘线程意外死亡转 `Failed` 兜底（不再永久骨架且同路径重载入口被短路）；⑩ 草稿落点已存在外部同名文件时拒绝覆盖并提示另存为（草稿无 mtime 基线绕过外部修改检测）；⑪ 窗口滚动路径块缓存超限按骨架键 retain（旧键变体不再无上限积累）；⑫ 远程图恢复在飞上限 8（超出的让位、收割后按布局顺序下帧补发）；⑬ 缩略预取窗口整体移走（新旧无交集）时作废在途线程，可见优先不再被旧窗口拖死；⑭ UI 帧同步 IO 三处后台化（设置页存储统计/根视图每工作区根摘要/目录节点缺失时动作帧 live 读——统一「本地盘首帧短暂等待等效同步、慢盘超时骨架先行 + 后台收割回填」模式）；⑮ 路径归一口径收敛：`normalized_path_text` 共享 util（剥 `\\?\`、`\\?\UNC\` 还原 `\\`、Windows Unicode 折叠）贯通 `path_hash`/`cache_path`/`dir_view`，`plain`/`folder_key` 补 UNC 还原，译文桶删除侧 canonical+原样双候选；⑯ 工作区移除级联补清 `app.expanded`/`sidebar_wants`；⑰ 文件操作刷新保留在场兄弟文件夹摘要（卡片封面/计数不再集体闪消失）；⑱ 窗口签名注释诚实化（每帧 O(块数) 哈希仍在，省的是全文归一化与重排）；⑲ 闭字符 type-over 不再整篇克隆（`InputAssistHit` 改 enum，文档未变只移光标、不占撤销步）；⑳ 本地图片阅读/富编辑双宿主分别注入（不再同请求多解码一轮）；未编号 Should——`apply_tree_change` 刷新条件补「在侧栏树但已被水位淘汰」的目录。
  - Nice 13 条：`move_block_to` 原位放回不再假报错；`resync` 重用查找建 id→idx 映射（5000 块跨全篇拖拽 10-30ms→O(1)/块）；`preview_prefix_len` 空行后探一行不把松散列表切半；`safe_prefix_len`/`preview_prefix_len` 的 `$$` 闭合同口径（行首空 `$$` 行）；`set_deferred_local_images` 失效口径统一；未保存确认两处取消分支清 `suppress_sidebar_sync`；`debug_log` 改惰性闭包（14 处门控关闭不再求值 format!）；宫格槽位索引化（每可见卡每帧 clone 2 次→1 次）；启动期缓存维护移后台；`dir_size`/`collect_files` 不跟随符号链接（自指环防护）；目录写盘线程与 deferred 克隆已随后台化自然消化；工作区卡「N 项」统一为直接项数口径。
  - 回归新增 14 条（清缓存分域/域回退/落地竞态域字段/幽灵节点剪除/mtime 失效/双候选桶/UNC/plain/expanded 级联/刷新保摘要/远程状态重置/草稿覆盖拦截/死线程 Failed/在飞上限/窗口脱离取消/单测 inflight）与既有行为测试同步更新（域 scope 断言改按新口径）。
  - 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（**1124 通过 0 失败**，较基线 1110 新增 14 条回归）、`check-size`（2 项既有提醒）、`check-secrets`（352 文件）通过；`Cargo.lock` 零新依赖。
  - 文件体量守卫：`dir_cache.rs`/`media/image/cache.rs` 内嵌测试拆出独立文件，`workspace/document.rs` 的未保存确认对话框拆至 `workspace/unsaved_dialog.rs`，全部守住 600 行上限。
  - 验收与安装版：所有者 2026-12-25 实机验收通过（清缓存两路径、开箱选源不重翻、删目录重建同名、外部改目录自愈、空文件夹卡、慢盘观感、草稿覆盖拦截等验收重点全过）；`cargo build --release -p aimio --locked`（4m00s）→ `ISCC.exe installer\aimio-md.iss`（4.84s）→ `dist\aimio-md-0.1.0-setup.exe` **8,288,378 B**（2026-12-25 06:31，版本 0.1.0 未升）。
- **Q-214 缩略图首页余量/块边界与远程徽标加载（2026-12-25，Q-211 缩略链路缺陷修复；所有者实机验收通过“缩略图都 OK 通过”；安装版已重建，0.1.0 未升）**：
  - 首页截取余量/块边界：`aimio-markdown::parse::preview_prefix_len` 空行不计视觉行数、只作块边界；达到目标行数后停在完整块边界（普通段落/图片组/列表/表格等到下一个空行；frontmatter/围栏代码/块级公式等闭合行），不再切在块/图片组中间导致丢块与缩略图下半段空白；`THUMB_PREVIEW_ROWS` 48→64 留约 1.5–2× 向下余量；`read_preview_source` 用 `Read::take(64KiB+1)` 把超大无换行单行限制在安全阀内，不把整行/整篇读入内存。
  - 缩略图远程徽标：`gallery/thumb/base_render.rs` 排版后消费 `remote_wanted()`（仅缩略视口内块），经共享 `App.remote_images`（与阅读/编辑页同一会话与 `cache/remote-images` 磁盘缓存）后台读缓存/按缩略显示宽度解码/必要时下载，`Ready` 后 `set_remote_image` 注入缩略文档缓存并请求重排；`gallery::render` 每帧 take/configure（代理+缓存目录）/放回共享会话，`ThumbLayer.remote` 传入；转场快照 `remote=None`、转场 `defer` 不发请求；切列表不丢失共享会话。
  - 回归：`parse::tests::preview_prefix_len_extends_to_block_boundary_without_splitting_image_paragraph`、`preview_prefix_len_does_not_count_blank_lines_toward_the_margin`、`gallery::thumb::state::tests::remote_badge_loads_from_disk_cache_and_paints_in_thumbnail`（临时 `remote-images` 缓存 SVG 红色徽标→缩略图绘出红色像素）、`gallery::thumb::state::tests::long_document_thumbnail_keeps_only_first_screen_prefix`（含第 50 段、不含第 100 段）、`gallery::list_tests::gallery_render_configures_and_keeps_the_shared_remote_session`。
  - 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败）、`cargo xtask selfcheck --shots`（全 PASS）、`check-size`、`check-secrets` 通过。
  - 验收与安装版：所有者 2026-12-25 实机验收通过（Q-213 侧栏文件树/列表视图 + Q-214 缩略图“都 OK 通过”）；`cargo build --release -p aimio --locked`（3m47s）→ `ISCC.exe installer\aimio-md.iss`（4.42s）→ `dist\aimio-md-0.1.0-setup.exe` **8,252,902 B**（2026-12-25 02:01:06，版本 0.1.0 未升）。
- **Q-213 列表/侧栏缓存映射与文件属性图标（2026-12-25；所有者实机验收通过，含侧栏文件树与列表视图；安装版已重建，0.1.0 未升）**：
  - 列表视图直接映射当前目录缓存 `DirListing`：新增 `aimio-gallery::list_rows_from_listing`（不构造宫格前纸/摘要占位，不加载文件夹摘要、文档内容或缩略图；目录全部保留含空目录，与侧栏文件树/缓存一致；文件按选中格式过滤；复用统一排序规则 `compare_fields`/`sort_list_rows` 覆盖标题/创建/修改/最近/文件夹优先/空时间末尾）；App `gallery/data.rs::rows_for_listing` 提供应用内最近访问记录与时间字段；`rebuild::rows_for` 改走直接映射，不再经 `entries_for` 宫格条目。
  - 文件属性图标：新增 `aimio-workspace::file_kind`（按扩展名不区分大小写分类 Markdown/图片/代码/脚本/配置/JSON/数据/文本/归档/音视频/字体/其它）；`ui/icons.rs` 映射到 cpui 现成图标（Markdown → `FileMarkdown`、图片 → `FileImage`、代码 → `FileCode`、脚本 → `FileShell`、配置/JSON/文本/归档/音视频/字体/其它分别对应）；列表行 `ListRow.file_kind` 与侧栏文件行接入（目录保持 `Folder`/`FolderOpen` 展开态，尺寸颜色沿用图标规范）。列表显示名去掉 `.md`，故按原始文件名计算属性。
  - 保持既有的按层目录节点缓存口径（添加工作区仅建根层节点；子层首次进入/展开才读该层并写节点；应用内文件动作增量刷新；无变化不重建；Quick Open 首次/手动重扫才全量扫描）与切列表清缩略/不补摘要行为；补齐回归：`list_rows_from_listing_maps_cache_without_summaries_and_keeps_empty_dirs`、`list_rows_from_listing_matches_gallery_sort_order`、`file_kind_maps_extensions_case_insensitively`、`file_icons_map_markdown_and_other_types`、`list_view_maps_cached_directory_tree_without_summaries_or_thumbnails`、`sidebar_expanding_folder_reads_only_that_layer`；侧栏树测试图标断言更新为 `FileMarkdown`。
  - 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败）、`cargo xtask selfcheck --shots`（全 PASS）、`check-size`、`check-secrets` 通过。
- **Q-211 全链路加载与内存工作集收口（2026-12-25，按确认稿补齐；所有者实机验收通过“流畅，内存占用比之前低”；安装版已重建，0.1.0 未升）**：
  - 资料库根视图轻摘要：`aimio-workspace::read_root_summary` 只读工作区根直接层（直接项计数 + 直接 markdown 文档元数据），不进入子目录、不算子目录摘要；`aimio-gallery::workspace_entries_from_root_summaries` 装配根卡片；`gallery::data::roots_entries` 先查 `gallery_roots` 缓存（键 `scan_epoch/locale/sort`），miss 才读轻量根摘要，`breadcrumb::roots_exit_anchor` 复用同一排序入口；根视图不加载目录节点/子目录摘要/侧栏树。
  - 目录宫格文件夹卡摘要懒加载：目录节点升级 v3（只存本层直接项，不预存子目录摘要，旧 v2 自动重读）；进入目录只同步读当前层轻列表，文件夹卡先占位（不显示假“0 项”/空白纸）；`gallery::folder_summary` 仅为可见卡 + 向下预加载一行的文件夹后台读单目录摘要（`load_folder_summary`：直接子目录数/文档数/首篇文档名，不读内容不进入孙层），回填后失效卡片缓存并触发首文档缩略任务；屏外卡滚近再补，切目录/离开宫格丢弃旧通道，拖宽冻结期暂停发起；空/不支持目录在摘要到达后隐藏。
  - 缩略图首页流式截取：`aimio-markdown::parse::preview_prefix_len` 按行/块边界估算首页行数，达到目标即停（不切开 frontmatter/围栏代码/块级公式，受保护结构等闭合）；缩略 `parse_document` 改为 `read_preview_source` 逐行流式读取、达到首页即停不读整篇（64KiB 仅作超大单块安全阀），只把首页片段交给解析并常驻 `RichDoc`；保留缩略视口窗口/上方一行保留缓冲/预算/淡入与按缩略显示宽度解码。
  - 文档页离开回收补齐：`translate_base.clear()` 释放译文逐行 `RichDoc`/排版/图片缓存，在离开文档正文页及切/清文档时调用；其余四类文档页工作集回收沿用现有（编辑会话、源码行布局/高亮、本地图片、远程会话、阅读排版/图片缓存、保留文档模型懒回填）。
  - 测试与体量：新增 `roots_view_loads_only_workspace_root_summaries_and_front_thumbs`、`gallery_folder_summaries_load_only_for_visible_cards_and_follow_scroll`、`long_document_thumbnail_keeps_only_first_screen_prefix`、`preview_prefix_len_keeps_first_screen_and_waits_for_fence_close`、`clear_releases_rendered_rows`、`root_summary_reads_only_root_direct_layer` 等回归；`dir_view`/`index` 测试拆出 `dir_view_tests.rs`/`index_tests.rs` 守 600 行门禁。
  - 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败）、`cargo xtask selfcheck --shots`（fmt/clippy/check/test/check-size/check-secrets/10 shots 全 PASS）、`check-size`、`check-secrets` 通过。
  - 验收与安装版：所有者 2026-12-25 实测通过；`cargo build --release -p aimio --locked`（3m52s）→ `ISCC.exe installer\aimio-md.iss`（4.63s）→ `dist\aimio-md-0.1.0-setup.exe` **8,242,486 B**（2026-12-25 01:18:40，版本 0.1.0 未升）。
- **Q-211 长文档打开的交互优先与渐进加载（2026-12-24；所有者 2026-12-25 实机验收通过，与全链路收口一并验收）**：
  - 四类文档页面统一口径：打开动作帧只重置状态并显示 `Loading` 骨架；后台线程读盘/读译文缓存，落地后启动渐进解析。长文档先以 `safe_prefix_len(32KB)` 安全前缀 parse/import 出首屏，再后台整篇解析替换并重建大纲/脚注/翻译行；解析线程按文档代次可取消；AST 仅在解析落地时用于索引，不常驻 App（`Document::Loaded` 不再携带第四份全文，文本由 `source` 持有）。
  - 排版按视口懒加载与增量更新：`LayoutCache` 窗口键复用稳态帧；`origin_hash` 取代全篇每帧哈希；滚动复用块级骨架（`SkeletonKey`/`SkeletonRow`），只实排新进入视口附近的估算块并回算后续 tops，回写估算高度稳定定位；占位复用 `Rc<LaidBlock>`；媒体注入仅清块/窗口缓存并保留估算表。1MB 合成文档（约 13k 块，debug 离屏）实测滚动换视口 37–40ms→0.74–1.91ms，稳态阅读帧 47→9–10ms。
  - 编辑页长文档会话后台化：≥32KB 时后台构建 `RichEditor`，就绪前画文档骨架；短文档保持同步即时编辑。进编辑首帧锁切从约 1.2s 降到 0.46ms（编辑稳态约 9–11ms）。
  - 图片后台解码补齐：本地/data 图片延迟模式 + 后台线程解码回填（`md_base/local.rs`；取消 4 并发上限，当前视口全部可见需求并发解码，已结算/在途不重复发起）；远程图磁盘缓存读取/解码、下载+解码全在后台线程（`md_base/remote.rs`）；图片需求只登记当前视口块（`md_base/cache.rs` 按块几何与视口相交过滤）——先出首屏文字，首屏图片不设数量/并发门槛全部并发回填，下方内容滚动接近再按需登记解码/下载，越远越晚加载。
  - 内存回收与懒加载（从最远向当前页、预留缓冲界限）：排版实排块超出视口 ±2×排版余量（`WINDOW_RECLAIM_MARGIN`）后按距离最远先换回估算占位并移除块缓存（保留高度/tops）；`ImageCache` 高水位 64MB / 低水位 48MB，上一代旧图 → 当前代最久未访问 → 注入远程最久未访问先回收（`touch` 记录访问序）；目录缓存高水位 32 / 低水位 24，最久未访问先回收并保护工作区根/展开目录/导航栈/当前文档目录；宫格缩略加载窗口仍为可见行 + 下一行，保留缓冲含上方一行已加载行，只回收缓冲外旧行；侧栏树仅在资料库展开且侧栏可见时加载，节点写盘移出动作帧；离开文档正文页释放编辑会话、源码行布局/高亮、本地图片、远程会话与阅读排版/图片缓存（保留文档模型，返回时按当前视口懒回填）；切换/清文档释放上一文档全部缓存。
  - 回归测试：文档异步读盘与前缀先于整篇替换、窗口化增量滚动高度一致与远块回收占位、首屏图片全量登记/下方图片延后、本地图片延迟与不重复解码、离开文档页释放工作集、图片缓存高低水位与最远 LRU 回收、目录缓存最久未访问先回收、缩略保留缓冲不扩加载窗口、宫格视口缩略任务与滚动跟随、`dragging_window_width_keeps_prefetch_tasks_and_cache_frozen`（拖宽冻结期任务/缓存/预取线程不动）、`safe_prefix_len` 边界；既有图片集成测试等待后台解码后断言。
  - 实测回归修复：拉宽拉窄窗口时视口任务每帧变化导致 `retain_docs` 逐帧删缓存（连带清冻结基准）与预取线程逐帧取消重启；改宽冻结期改为暂停任务更新/缓存淘汰/新预取，停止解冻后再按最终视口更新任务并补缺失；滚动等任务窗口微调不再取消在途线程（仅目录/扫描代次变化作废），恢复 Q-212 的拖动顺滑。
  - 远程图修复：取消固定并发门槛（同屏远程图按布局从上到下顺序全部直接发起，不限制首屏图片数量）；修正无在途任务的 Pending 被短路而永久停在占位的问题（`is_settled` 只认 Ready/Failed）；并为初始下载失败加入退避重试（0.5s / 1.5s / 4s，最多 4 次尝试；`still` 与变宽升级失败不重试），等待期保持 Pending 以保留上层观察并在到期时 `request_repaint_after` 唤醒；最终失败才转 Failed。
  - 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败）、`cargo xtask selfcheck --shots`（fmt/clippy/check/test/check-size/check-secrets/10 shots 全 PASS）、`check-size`、`check-secrets` 通过。
  - 残余：1MB 文档整篇落地首帧仍约 71–73ms（首次全篇估算骨架），源码页首帧全篇折行约 16ms，编辑防抖仍走全篇重解析；后续按段落分片/视口折行再优化（见 [方案](docs/design/plans/q-211-long-document-progressive-load.md) §5）。
- **Q-212 宫格改宽缩略图冻结缩放（2026-12-24，规范 12 落地；所有者实机验收通过；安装版已重建，0.1.0 未升）**：
  - 宫格页拉宽/拉窄窗口或侧栏（网格体宽变化）期间进入缩略图冻结模式：每张卡沿用上一次稳定态的排版基准 `ThumbScale`（不按新尺寸重排/不重新计算缩略图数据），外层容器经 cpui 官方 `Container::scale(factor)` 只随卡片整体缩放（`.overflow_hidden()` 裁剪；文本按缩放后尺寸清晰光栅化）；缩略图区域越小/越大跟手变化。
  - 停止拉宽/拉窄约 120ms 后解除冻结：每帧最多重排 2 张可见缩略图（用新尺寸换清晰排版），未轮到的继续用冻结缩放顶上，全部更新完成自动停帧；新目录/切目录/离开宫格清空冻结基准；悬停前纸姿态、主题/字号等非改宽变化保持原有即时刷新。
  - 测试：`gallery::thumb::state::tests::resize_mode_holds_thumbs_then_settles_after_delay`（体宽变化进入冻结、持续拖动重置稳定计时、停止 120ms 后解除）；`gallery::thumb::prefetch::tests::resizing_window_freezes_thumbnail_scale_until_settled`（Harness 真实 `resize` 走冻结缩放渲染路径，`advance` 过稳定窗口后逐批重排）；缩略图预取测试外置 `prefetch_tests.rs` 守 600 行门禁；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（95 target，0 失败；日志 `%TEMP%\aimio-r3-full-test.log`）、`cargo xtask selfcheck --shots`（全 PASS）、`check-size`、`check-secrets` 通过；所有者 2026-12-24 验收通过；`cargo build --release -p aimio --locked`（3m26s）→ `ISCC.exe installer\aimio-md.iss`（4.17s）→ `dist\aimio-md-0.1.0-setup.exe` **8,170,228 B**（2026-12-24 21:48:20，版本 0.1.0 未升）。
- **规范 12：交互优先与渐进加载（2026-12-24，所有者定调；文档）**：新增 [standards/12](docs/design/standards/12-interaction-first.md) 并登记于规范索引 / 根 `AGENTS.md` / UI 标准地图：① 用户动作第一供应——检测到用户动作时后台写盘/加载/预取/解析/解码暂停让位；② 骨架先行、首屏只取轻摘要、数据后台回填（重活留后台线程，UI 帧不做 import/解码/写盘/整树过滤）；③ 转场/动画期间延迟缩略图绘制并暂停预取；④ 长文档与富媒体文档先显示首页内容 → 立即回填首屏图片/徽标/网络图片/链接 → 下半内容按视口懒加载，不要求一次完整加载/排版。草拟反例清单与验收证据要求（动作帧耗时 + 后台让位回归测试）。**Q-211 长文档打开的交互优先与渐进加载**入 roadmap backlog（未开始，下一轮优先实测首屏耗时并出方案）。
- **Phase-21 数据目录分类与清理、工作区移除级联、分层目录缓存、宫格进目录卡顿（2026-12-24，所有者实机验收通过“丝滑了、秒进”，安装版已重建（0.1.0 未升）；目录缓存、侧栏联动与转场/缩略图按所有者当日两次反馈修订）**：
  - 译文缓存改为 `cache/translation/{ws-<hash>|_loose}/{free|model}/<文档哈希>.json`：按工作区归属桶，免费源与大模型因译文质量不同物理分域、互不读取/回退/覆盖；旧平铺译文缓存启动一次性清理（可重建）；译文缓存自动回收（90 天未用或总量 200MB LRU）。
  - 设置页 › 通用 › 存储与清理：分类显示占用（免费源译文缓存 / 大模型译文缓存 / 远程图片缓存 / 目录树缓存 / 全部缓存）并分类确认清除；`config.json`、原文、本地图片、`models-dev.json` 不受影响。
  - 移除工作区级联清理：`config.recent` 文档前缀、`recent_workspaces`、`folder_sorts`、`folder_accessed`、译文缓存 `ws-<hash>` 整桶（两域一起）、该工作区目录节点目录 `data/workspaces/<ws-hash>/` 一并删除；不依赖磁盘上文档是否还存在；兄弟目录前缀不误删。
  - 分层目录节点缓存（原「整工作区单文件 JSON 整树快照」方案按所有者反馈否决并重做）：每目录独立节点 `data/workspaces/<ws-hash>/<dir-hash>.json`，节点存本层直接支持格式文档名/时间 + 每个直接子目录的轻量摘要（直接子目录数、支持格式文档数、首文档名；不存子目录完整直接项列表、不存更深层、不存内容）；进入某目录只读该目录自己的节点文件，缺失时 live 只读本层直接项 + 每个直接子目录的文档数/首文档名（不为子目录成员逐项 metadata、不读孙层、不写其它目录节点），写盘只写当前目录一个文件；任意深度/回退同理，回退与命中节点无需读盘；启动/添加工作区不再递归扫描或回放整树快照；侧栏仅展开/定位时按需加载该层（子目录 unloaded 占位）；应用内新建/复制/重命名/移动/删除/首次保存改为增量刷新受影响目录与父目录摘要（不重扫全工作区）；快速打开首次与手动重扫按需后台全量扫描，落地后旧两层缓存与节点作废；旧版 `data/workspaces/ws-*.json` 启动一次性清理、旧节点版本校验失效自动重读覆盖（外部改动监听顺延 backlog）。
  - 宫格/侧栏联动拆分（所有者反馈）：宫格/列表页内进入目录、面包屑回退、打开文档一律不联动侧栏（不展开/不高亮/不刷新侧栏树，侧栏保持静止不读盘）；侧栏内点击目录/文件仍联动宫格与文档；宫格/列表目录数据直接读 `dir_cache`，不写侧栏扫描树、不推侧栏代次；可见树过滤定位目录快路径对不在扫描占位树的按需目录直接放行，不触发整树重过滤。
  - 宫格进目录卡顿（Q-210，含二次反馈修订）：实测日志钩子（`AIMIO_MD_DEBUG_GALLERY`）；目录同步路径只读目标目录节点（缺失时只补子目录摘要），`cc-haha` 实测根冷读 32.6→3.6ms、src 冷读 118.8→5.2ms、热读约 0.15ms（debug 离屏）；转场期间实时页缩略图只画骨架并暂停预取/收割，转场结束再后台解析逐批淡入（点击 `release-notes` 含转场由约 906→62ms，余旧页快照捕获 36ms 固定成本）；缩略图统一模型 `import_document` 移到后台预取线程，UI 线程只建排版缓存；离屏快照像素转换改预分配；可见树过滤对常态非空目录导航复用旧树并放行按需目录；资料库/宫格浏览期间离屏转场快照 target 保持热态；空文件夹卡片隐藏、卡片项数/层数/前纸取自目录摘要（与 `cc-haha` 截图 6 文档/10 文件夹/项数一致）；缩略图保持骨架占位 + 后台预取 + 180ms 淡入。
  - 测试/门禁：新增路径分域、按桶定位、域清理隔离、子目录摘要计数/首文档不读孙层（含 40 层深树逐层只生成当前层节点）、节点往返/损坏降级、移除工作区节点清理、listing→条目摘要前纸/层数/空目录隐藏、转场期间暂停缩略图预取、存储占用与清理隔离、缓存自动回收、移除工作区 recent 清理、宫格加载目录不写侧栏树/不推代次、宫格/列表内操作不联动侧栏、侧栏操作仍联动、侧栏展开只加载一次、增量文件操作刷新缓存且不重扫等测试；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（95 target，0 失败）、`cargo xtask selfcheck --shots`（全 PASS）、`check-size`、`check-secrets` 通过（`list_page_snapshots_stay_list_for_workspace_and_roots` 并行首跑为已知偶发 flake，单跑通过）。
  - 验收与安装版：所有者 2026-12-24 实机验收通过（“可以了，现在丝滑了，秒进了”）；`cargo build --release -p aimio --locked`（3m36s）→ `ISCC.exe installer\aimio-md.iss`（4.08s）→ `dist\aimio-md-0.1.0-setup.exe` **8,165,249 B**（2026-12-24 20:40:54，版本 0.1.0 未升）。
- **设置页下拉与资料库面包屑视觉对齐（2026-12-24，所有者验收通过；已重建安装版 `dist\aimio-md-0.1.0-setup.exe`，8,111,954 B，2026-12-24 17:58，0.1.0 未升）**：
  - 资料库顶栏进入目录后的面包屑字号由 12 改为与根视图标题「资料库」一致的 13（`gallery/breadcrumb.rs`）；新增字号回归测试 `gallery::roots_tests::gallery_breadcrumb_keeps_the_library_title_font_size`。
  - 设置页下拉统一为**同页同组统一宽**（`ui::components::uniform_select_width`，最小 160）：按本页全部选项文本测量（原生 `ui.select` 按自身框架，自研带图标/logo 另加图标与对勾空间），取最大值应用到同页原生与自研下拉——同宽同高同右缘，长选项不截断、对勾不挤边、切换分支不跳宽。通用页界面语言（原生）与启动时打开（自研）同宽；翻译页免费源/模型商/模型三个下拉按最长模型名一起加长（所有者反馈：模型名长时面板被挤/对勾贴边）。自研触发器经公共 `select_trigger` 对齐原生：`surface` 底、Medium 内边距 12/间距 8、悬停 `border_strong`、键盘焦点 1px accent 发丝环、展开态 1px accent 边框（`menu_system::dropdown` 打开时补重绘）；三角改原生同款 10×6 / 1.5 笔画 `muted_foreground`（`select_chevron`），当前项对勾改原生同款 10×8 / 1.5 笔画 `accent`（`select_check`；自研菜单行 `menu_row.rs` 勾选也由黑改 accent）；选项行左右内边距 8、圆角 `radius_sm` 对齐原生。
  - 测试：`ui::components` 下拉记号像素测试（三角灰/对勾蓝）与 `uniform_select_width_grows_for_long_labels_and_keeps_the_floor`（长模型名撑宽、带图标框架另加空间、短选项保底 160）、`input_focus_style::self_built_dropdown_focus_and_open_border_match_native_select`（原生与自研焦点环/展开边框像素一致）、`layout` 启动时下拉与语言框同宽同高同右缘、翻译页免费源宽度与「大模型」分支模型商/模型同宽同右缘断言；fmt / clippy `-D warnings` / 全仓测试（95 target，0 失败）/ check-size / check-secrets / `cargo xtask selfcheck --shots`（全 PASS）通过。
  - 所有者复验后修订：自研菜单/下拉/三点/右键面板（`ui/menu_panel.rs` 共用）圆角由 `radius_lg` 12 改为 `theme.radius` 8，与原生 cpui `menu_panel` 对齐；下拉多选项高亮“平滑游走”（原生 `indicator` 同款）按所有者决定**现在先这样、暂缓**，后续与自研三点/右键菜单面板一起统一接入（见 roadmap backlog Q-204 迁移项）。
  - 安装版：`cargo build --release -p aimio --locked`（212s）→ `ISCC.exe installer\aimio-md.iss`（4.03s）→ `dist\aimio-md-0.1.0-setup.exe` **8,111,954 B**（2026-12-24 17:58，版本 0.1.0 未升；未推送）。
- **Q-204 UI 统一标准体系与动效库补齐（2026-12-24；标准已落、硬编码归一已做，面板/游动接线与 CLI 动作命令列 backlog；待所有者实机验收）**：
  - 标准文档：`docs/design/ui/component-standards.md` 扩为 UI 标准体系唯一入口（§0 地图、§5 面板五型规格：锚定浮层/模态弹窗/侧滑抽屉/内嵌卡/Toast，§6 颜色使用与装饰色例外、§7 悬停/选中唯一真源、§8 引用权威文档、§10 守卫）；新增 `motion-standards.md`（时长档唯一真源 + 效果→预设表 + 禁止清单 + 迁移清单）与 `action-standards.md`（一个动作一套注册、CLI 分层 T0~T3、快捷键口径、现状覆盖矩阵）；`typography.md` 收敛字号四档 {11,13,17,20} 与界面字重仅 400（明示例外品牌首字块/文档正文）；`layout-standards.md` 新增 §6 间距刻度/行距/对齐通则（含截断与可交互最小尺寸）；`icon-system.md` 对齐自研菜单面板 1.25 描边与关联文档。
  - 动效库：`ui/motion` 新增 `panel(ui,key,open)`（下拉/弹窗/侧滑进入退出，≈0.2s，与 cpui/fold 同档）、`slot(progress,distance)`（归一化位移）、`glide(ui,key,target)`（高亮/光标游走，走 `ui.spring`）与 `SCROLL_SECONDS=0.32` / `panel_seconds`；`quick_open` 入场改用 `panel`；`scroll_motion::JUMP_DURATION` 改引用 `SCROLL_SECONDS`（不再各写 0.32）。
  - 归一：行悬停/选中唯一真源 `tokens::row_fills`（亮 0.045/0.072、暗 0.06/0.10），`nav_fill` 改为同源（亮 hover 0.036→0.045，暗 hover/selected 0.036/0.072→0.06/0.10，需实机确认）；设置页 3 处 `font_medium()` 移除（对话框标题改用 `font_size_heading` 17）、设置侧栏标题硬编码 15→17、文件列表行名 +1→`font_size`(13)；自绘选区工具栏阴影 12,2→16,4 与菜单面板统一。
  - 守卫/测试：`structure_guard` 新增 `ui_font_weights_are_uniform`（禁 `font_medium/bold/semibold`，品牌 logo 例外）与 `manual_motion_timings_are_forbidden`（禁 `Motion::new`/`animate_with`，迁移白名单 ui/motion、outline、sidebar/tree、reading_base/shell）；`tokens` 单测行高亮同源、`ui::motion` 单测 `slot`/`panel_seconds`；fmt / clippy `-D warnings` / 全仓测试（95 target，0 失败）/ check-size / check-secrets 通过。
  - 未闭环（已入 roadmap）：面板进入退出接线（`menu_system`/`popup_list`/`selection_toolbar`/自绘模态/侧滑）、高亮/光标 `glide` 接入、动作注册表与 CLI `edit`/`batch`/`export`（Q-205）、T2/T3 命令（Q-206）；标准已立、不得只做标准不落地。
- **Q-203 全局焦点环统一与组件选型阶梯（2026-12-24，提交 `e90e131`；待所有者实机验收）**：
  - 新增 ADR-0022 与 `docs/design/ui/component-standards.md`：组件选型阶梯（原生 → theme/token/参数微调到标准 → 自定义原子件组合 → 自研，自研仍守统一属性/动作/状态）、全局 1px accent 发丝焦点环、统一状态/面板/颜色/悬停口径。
  - cpui 快照最小补丁（6 文件）：`Theme::focus_ring_width` 默认 3、应用置 1，`ring = accent`；补丁与上游候选登记 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`。
  - `tokens::app_theme` 设 `ring=accent`、`focus_ring_width=1`；自绘选择工具栏补 `focusable/keys`；`tests/input_focus_style.rs` 增加原生按钮与自定义导航行键盘焦点 1px accent 像素断言；`structure_guard::manual_focus_rings_are_forbidden` 禁页面手写 `Style::ring`。
- **Phase-20 M4 顶层块拖拽排序与阶段收尾（2026-12-24，所有者验收通过；拖拽动效顺延 backlog；已重建安装版 `dist\aimio-md-0.1.0-setup.exe`，8,098,441 B，2026-12-24 12:52，0.1.0 未升）**：
  - 按住块手柄拖动顶层块重排：移动超过 5px 进入拖动（不拖只单击仍打开块菜单）；块间显示水平落点指示线（正文列宽、主题强调色 2px，亮暗自动跟随）；落回原位不显示指示线、无操作、不产生撤销步；松开一步撤销，重排保留块内原书写字节。
  - 滚动视口上下边缘 28px 内按帧自动滚动；Esc / 右键取消不改文档、不弹块菜单/右键菜单；拖拽中不选字、不触发全局快捷键；取消后按住不放不会重新进入拖拽（P-060）。
  - 改动提交 `cb607b0`；app Harness 新增 3 条（阈值/指示线/原位/一步撤销；未过阈值松开弹菜单/Esc/右键取消；长文档底边自动滚动/暗色主题指示线）；结构守卫扩展；阶段报告 `docs/design/specs/phase-20/report.md` 落盘；`selfcheck --perf --shots` 全绿（`wysiwyg_200k` steady p95 2.68ms；`wysiwyg_1m` heavy scroll p95 48.91ms PASS；10 张自检图 PASS）。
  - 拖拽动效（被拖块跟随浮卡、落位让位/弹簧动画）按所有者决定「后期再加」顺延 backlog；**Phase-20 M1~M4 全部验收通过，方案/设计稿/报告/看板/CONTEXT 收尾**。
- **Phase-20 M3 块手柄、块菜单与 `Alt+↑/↓` 块移动（2026-12-24，所有者验收通过；已重建安装版 `dist\aimio-md-0.1.0-setup.exe`，8,093,595 B，0.1.0 未升）**：
  - 编辑页悬停或光标所在顶层块在正文列左缘外侧显示块手柄（列表/引用整块一只；只悬停不点击也显示；鼠标移向手柄经过留白缝隙不消失、不跳走；窄窗贴窗口左缘并收窄且不压侧栏/不覆盖正文首字符；键盘 Tab 聚焦与 Enter/Space 可激活）。
  - 点手柄打开块菜单：上移（首块禁用）、下移（末块禁用）、复制 Markdown（写剪贴板并提示，不改文档不进撤销）、删除块（一步撤销，光标落邻块起点；空文档可撤销恢复）；菜单显示当前快捷键提示，Esc/外部点击关闭并回焦编辑画布。
  - `Alt+↑` / `Alt+↓` 移动当前顶层块（光标随块保持；首/末边界不动；一步撤销）；动作进快捷键表可录制/恢复默认；设置 › 快捷键显示「上移当前块 / 下移当前块」。
  - 核心新增顶层块重排/删除事务与单块 Markdown 导出，未修改仅重排的块保留原书写字节（如 `__粗__` 不被规范化改写）；`query::block_at` 改二分定位。
  - 实现提交 `bb76bf0` + 实机修复 `3c52119`（悬停保持跨 gutter 缝隙）+ 安装版记录 `a7dff23`；核心/编辑页新增回归测试 10 条，结构守卫扩展；fmt / clippy / 全仓测试 / check-size / check-secrets / `selfcheck --perf --shots` 全绿（1MB heavy scroll p95 48.76ms PASS）；pitfall P-059（覆盖层按钮 widget id 须固定，否则大文档滚动帧耗翻倍）。
- **Phase-20 M2 嵌套容器斜杠/块转换与 `Definition` 编辑（2026-12-24，所有者验收通过；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`，8,080,396 B，0.1.0 未升）**：
  - 列表项、引用正文、callout 正文、脚注正文内可直接用斜杠菜单（`/code` `/table` `/math` `/callout` 等）插入块，或在右键/选区工具栏转换块类型；结果留在容器内，不脱出。顶层列表的段落/三种列表切换与顶层引用的段落/引用转换保留原整容器行为；其余目标只改当前局部块。
  - 容器内插入支持段首/段尾直接拼接、段中拆分保留首尾、空段落替换；嵌套表格单元格仍不支持转换/插入。
  - `Definition`（链接引用定义）在编辑页按原文位置显示可编辑源码框（空内容拒绝），阅读页/预览/翻译仍保持隐藏；编辑可一步撤销。
  - 斜杠命令查询文本清理与转换/插入同一事务（一步撤销回确认前）。
  - 改动提交 `bf36d96`；新增核心/编辑页回归测试 5 条，更新既有断言；fmt / clippy / 全仓测试（92 target）/ check-size / check-secrets / `selfcheck --perf` 全绿。
- **Phase-20 M1 编辑器输入手感（2026-12-24，所有者验收通过；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`，0.1.0 未升）**：
  - 编辑页键入 Markdown 定界符闭合即自动转换样式：`**粗**` / `__粗__` / `*斜*` / `_斜_` / `~~删除~~` / `==高亮==` / `` `行内代码` ``——去掉定界符并加对应样式，与键入同组撤销、不残留字面标记；代码块与源码框不参与，紧贴 ASCII 字母/数字或空内容不误触发，中文紧邻可用。
  - 自动配对：`(` `[` `"` `'` 自动补闭合（光标居中），有选区时包裹选区；`*` `_` `~` `=` `` ` `` 不做配对（避免与定界符转换冲突，格式用选区工具栏/快捷键）。
  - 智能标点：`--` → `—`（行首/空白后保留，不抢 `---` 分隔线输入）、`...` → `…`。
  - 设置 › 外观 › 文档 新增「输入辅助」开关（默认开启，`Config.input_assist`；关闭后全部退回普通键入）。
  - 改动提交 `aa06618`；核心/编辑页/设置新增回归测试 8 条，fmt / clippy / 全仓测试 / check-size / check-secrets / `selfcheck --perf` 全绿。
- **Q-198 修复审计 33 全部编号发现（2026-12-24，所有者验收通过；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`，0.1.0 未升）**：
  - **批次 A 行为修复（`4a32afe`）**：移除工作区改组件级前缀判定，不再误删路径互为前缀的兄弟工作区（如 `D:\data` 与 `D:\database`）的排序覆盖/访问记录（Q-185 引入的回归，补失败即红测试）；注入式远程图片缓存切文档即置换并改覆盖式注入（首次/升级返回 true 触发重排），注入与服务条目按**存储位图宽**判可用（`covers`），恢复远程图「变宽升级」链路——会话内存不再随浏览无界增长（补升级/覆盖/清空回归测试）；上一代图片缓存复用判定改比较位图宽而非原图逻辑宽，拉宽窗口后本地图/SVG 正确重解码不再永久糊（补回归测试）；解码失败错误进负缓存，`image_error` 不再每次重排重复读盘解码；GIF 帧矩形钳到逻辑屏幕，损坏文件的 disposal 清除/合成不再越行写像素（补超界帧回归测试）；根视图 Exit 转场锚点与真实渲染同 lookup（「最近访问」排序下锚点不再指错卡片）；正文跳转目标钳到 `max_offset`（末段动画不再被误判用户滚动而硬着陆，与 outline 同口径）；离开文档表面（主页/根视图/设置）即清目录跟随动画状态；`RemoteImageService` 的 lookup 刷新「最近使用」，淘汰从插入序 FIFO 修正为真 LRU（补 touch 回归测试）。批次内新增回归测试 6 条，全量测试 998 通过。
  - **批次 B 代码卫生（`f027f6e`，纯重构不改行为）**：贴顶文件全部拆分——`boot.rs` 593→338+`boot_offscreen.rs`、`gallery/transition.rs` 599→446+`transition_render.rs`、`editor/model.rs` 599→536+`word_nav.rs`、`scene/build.rs` 596→106+`build_items.rs`+`build_hits.rs`（505 行 `build` 变分类分发器）、`media/diagram/flow/graph.rs` 544→93+`graph_layout.rs`（448 行 `build` 拆装配/主轴几何/交叉轴定位/收尾四阶段）；`tex/table.rs lookup`（488 行纯查表）按「split by job」登记豁免；全部门禁复验通过。

- **Q-197 剩余基础语法对齐收口（2026-12-24，所有者验收通过；C 三项确认保留现状：rfd 文件对话框 / 快照转场 / 自研面包屑+官方语法；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`，8,064,470 B，0.1.0 未升）**：列表行、阅读区图片命中、lightbox 覆盖按钮、设置页 provider 身份块与对话框选择卡片、编辑页 `blocks` 操作按钮补 `focusable/keys/aria` + `activated`；lightbox 遮罩/前景色集中 `scrim()/overlay_fg()`；Q-197 清单 A/B 项全部标完成或记录保留自研理由（自研菜单、卡片纸张与目录 popover 阴影、quick_open 自绘行、编辑浮层非聚焦 canvas、自绘截断、快捷键文本、卡片弹簧、转场）；`cargo fmt --check`、`clippy -D warnings`、全量测试、`check-size`、`check-secrets` 通过。
- **组合控件键盘/无障碍补全（2026-12-24）**：目录条目、文档/宫格面包屑、`icon_select`、`provider_select` 的触发与选项统一补透明覆盖层 canvas（`focusable/keys(Enter,Space)/aria_role/aria_label` + `activated`，视觉不变）；`menu_system::dropdown` 支持画布触发器键盘打开；新增键盘下拉回归测试；全量测试通过。
- **正文/译文跳转动画改官方 animate_with（2026-12-24）**：进度 0→1 归一化映射 offset（参数三次贝塞尔等价 easeOutCubic），删 `ScrollJump::started`/`Instant` 与 `ease_out_cubic`/`jump_offset`；校正/打断/完成时用 `Motion::new(0.0)` 对齐进度；架构文档同步移除 `Presence` 旧描述；全量测试通过。
- **目录滚动跟随改官方 animate_with（2026-12-24）**：进度 0→1 由官方 `ui.animate_with` 驱动并映射到 offset（`from + (target-from)*t`），参数三次贝塞尔等价 easeOutCubic；打断/完成用 `Motion::new(0.0)` 对齐进度；删 `FOLLOW_DURATION`/`follow_offset`；全量测试通过。
- **quick_open 入场淡入改官方 animate_with（2026-12-24）**：key 常驻（关闭时目标 0、打开从 0 过渡），删除 `quick_open_just_opened`/`quick_open_opened_at` 字段与手算时钟；容器/布局审计确认 `Style::` 仅用于官方 overlay API 与文档基座；全量测试通过。
- **基础层键盘/无障碍/容器语法补齐（2026-12-24）**：新增 `components::activated`；主页行与窗口控制按钮画布补 `focusable/keys/aria` 与 Enter/Space 激活（新增窗口控制文案中英文）；菜单 Esc 改 `ui.take_key`；quick_open 分组标题画布补 `pointer_events_none` 与主题字号；全量测试通过。
- **状态/动效官方化（2026-12-24）**：删除自管时钟 `Presence`（`ui.local` + 手写补帧），设置页左导航/主侧栏/目录面板三处折叠改用官方 `ui.animate_with`（`motion::fold` + `motion::reveal`）；全量测试通过（已知偶发转场测试单跑通过）。
- **Q-197 A13 主题 token 首批（2026-12-24）**：界面裸字号改 `theme.font_size(_sm)` 派生、`rounded(8)` 改 `theme.radius`、`rounded(6)` 收进 `tokens::RADIUS_ROW`（视觉数值不变）；全量测试通过。
- **卡片「⋯」点击中心无反应 & 锁按钮两态图标大小不一（2026-12-24）**：卡片「⋯」内层画布补 `pointer_events_none`（新增回归测试并反向验证）；锁按钮改官方 §5 自绘锁体/锁梁（两态墨迹宽高一致，新增像素测试）；全量测试通过。
- **Q-197 A4 基础层悬停/按下对齐官方（2026-12-24）**：侧栏开关自绘外框上下压扁成矩形（18×14）并加宽高像素断言；自绘按钮悬停/焦点高亮改官方按钮同款圆角 `theme.radius`（非正圆），侧栏开关悬停色保留前景低透明度（侧栏底色=muted，ghost 官方 hover 不可见）；全量测试通过。悬停高亮统一走官方容器 `.hover/.active` 或自绘 canvas 官方 `p.response().hovered()`（按钮/下拉行/列表行/表头/卡片悬停按钮/lightbox/侧栏拖宽/窗口按钮），删多处 `hover_shown`/`hover_commit` 自管状态；面包屑文本变色因官方容器 hover 不支持文本色暂留。恢复两处因官方图标缺陷而自绘的图标并按 `widgets.md` §5 写（More 大三点、侧栏开关两态共用圆心，新增像素中心测试），其悬停高亮改用官方容器。全量测试与截图自检通过。
- **Q-197 A2 分段对齐官方（2026-12-24）**：删除自研 `ui/segmented.rs`（468 行）与 `SEGMENT_INSET`，8 处调用点改官方 `ui.segmented(&mut value)`（外观/显示/翻译/代理/正文宽度/更多菜单）；全量测试与截图自检通过。
- **Q-197 A1 按钮/图标对齐官方（2026-12-24）**：`ui/buttons.rs` 全部委托官方 `ui.button`（`icon_button`=ghost small 24、`toolbar_button`=ghost medium 32、`sidebar_toggle_button`=官方 `Sidebar`/`SidebarCollapsed`），删自研 `ButtonResponse`/canvas 悬停/手写键盘；`ui/icons.rs` 改官方 `ui.icon`/`Painter::icon`，删自研路径构造与笔画封顶，`md_base` 文档图标统一 `p.icon`。全量测试与截图自检通过。
- **Q-197 cpui 官方语法对齐（口径：基础原子层官方语法；复杂组件保留自研但按 `widgets.md` 自定义组件写法；2026-12-23）**：
  - 先整理清单 [Q-197](docs/design/plans/q-197-cpui-syntax-compliance.md)（基础层 A1~A24 / 自研复杂组件 B1~B12 / 待确认 C）；此前 R1~R4 全量替换官方组件已整体回滚（`81c40a4` 回到基线 `6b47bfd`）。
  - 样板 B1 侧栏文件树：`paint.rs::render_row` 用官方原子件组合行（`row`+`icon`+`text().truncate()`+`icon_button`）；局部 canvas 只画悬停旋转箭头与 1px 缩进竖线；透明命中 canvas 补 `.focusable().keys(Enter/Space).aria_role(TreeItem).aria_label` 与 `key_pressed_on`；折叠进度改 `ui.animate_with`（删树内 `Presence` 与手写补帧）；保留行高 30/高亮盒/缩进/竖线/+/右键/空态视觉；全量测试与截图对照通过。补：图标槽补 `justify_center` 修正图标与文字垂直错位，并新增像素对齐回归测试 `sidebar_tree::tree_row_icons_and_labels_align_vertically`（亮/暗，差 ≤1.5px）。
- **Q-196 图片渲染四项问题修复（2026-12-23，所有者实机验收通过；已重建安装版，未升版本号）**：
  - 图片改扁平显示：移除 cpui 元素 `.shadow` 与 App 自绘阴影层，不再给图片铺底色/投影（视觉基准图片规范同步改为无阴影/无底色）；阅读/编辑/缩略图/lightbox 共用路径。
  - SVG 改用 `resvg 0.49` 完整解码并后台光栅为 RGBA 位图，经既有一比一渲染管线以官方 `ui.image` 显示：支持渐变、clipPath/mask、滤镜、内嵌 data URL 位图、`@media`/`display` 样式与 `tspan`/`textLength`/旋转文本；删除自研 SVG 子集（9 文件约 1.9k 行）、app `preview/svg_paint.rs` 与 `SceneAsset::Svg`/`ImageContent::Svg`，直接依赖移除 `roxmltree`；系统字体一次性加载并对未知字体族回退无衬线 UI 字体。安全：不读本地文件、不联网，仅允许 data URL 内嵌位图。新增 `media::image::svg` 单测与坏 SVG 占位测试；离线样本（shields/Awesome/GitRanks/Star History）探针渲染正确；详见 [ADR-0021](docs/design/adr/ADR-0021-resvg-svg-rendering.md) / [调研 31](docs/design/research/31-svg-rendering-gap.md)，依赖与许可证登记见 `standards/02` 附录 A、`THIRD-PARTY-NOTICES.md`、`licenses/resvg/`。
  - 缩略图性能回归修复：SVG 光栅尺寸改为跟随请求显示宽度（`ScaleTo`，不再一律固定 2× 固有尺寸），新增进程级 32MiB 位图 LRU 缓存按内容哈希复用；宫格缩略图后台预取线程预热本地 SVG（512px），宫格入场、卡片滚动与窗口/侧栏拖拽改宽不再在 UI 线程重复解析/光栅化大 SVG；新增尺寸限制与预热缓存复用测试。
  - 所有者实机验收通过（2026-12-23：四项显示正确，宫格缩略图基本流畅）并重建 `dist\aimio-md-0.1.0-setup.exe`（8,032,853 B，2026-12-23 20:30，0.1.0 未升）。

- **Q-195 目录栏内容与交互精修（2026-12-23，所有者实机验收通过；验收后已重建安装版，未升版本号）**：
  - 目录头部开目录 / 收起 / 左右切换三按钮升 `toolbar_button` 32 档（图标外框 18）；内容列左右留白 18、取消标题层级缩进统一左对齐；条目默认浅灰 `muted_foreground`、仅当前项加深 `foreground`（保留选中底色）；滚动跟随改 200ms easeOutCubic 逐帧平滑（当前项已可见不滚、用户滚动让位、`reduce_motion` 直落）；条目字号/行高随正文字号 `z` 与行距比缩放（默认 13/28，悬浮高度同口径）；悬浮面板阴影改应用层紧贴圆角自绘微影（实机反馈后收紧为 2 层），消除 cpui 元素 shadow 在底部两角的方形残影。新增单测 + Harness 几何/平滑跟随测试；shot 自查通过；所有者实机验收通过，验收后重建 `dist\aimio-md-0.1.0-setup.exe`（7,304,298 B，2026-12-23 18:07，0.1.0 未升）；方案见 [q-195](docs/design/plans/q-195-outline-panel-polish.md)、规格同步 visual-baseline §4 / icon-system / pages.md。

- **Phase-18 已完成并所有者验收通过（2026-12-23；已重建安装版，未升版本号）**：
  - 核心 CLI v1：新增 `crates/aimio-cli`（bin `aimio-core`，只依赖 `aimio-markdown`/`serde_json`，零 cpui/aimio-app）：`capabilities`/`schema`/`parse`/`document`/`outline`/`links`/`footnotes`/`layout`/`scene`/`validate`/`version`/`help`；统一 JSON envelope、版本化 schema、结构化错误码/退出码、stdin/stdout、确定性 `FixedMetrics` 无头端口；测试与零 UI 守卫通过。[README](crates/aimio-cli/README.md)
  - 纯逻辑下沉 M1：脚注索引 → `aimio_markdown::document::footnote`（`semantic::footnote` 公开路径）并新增 `document::parse_rich`；阅读列宽/几何 → `render::reading`（`aimio-config` 提供 `BodyWidth → ColumnWidth`）；源码编辑器复用 `aimio_editor::normalize_newlines`；宫格排序规则 → `aimio-gallery::{to_sort_spec, effective_sort}`；删除 app `preview/footnote.rs` 与 `preview/body_width.rs` 并加入 structure_guard。Mermaid 纯解析迁入 `aimio_markdown::media::diagram::parse`（app 原 `preview/mermaid/parse` 已删）。app 全量测试通过。
  - M2~M4 收口：公式引擎（TeX 解析/盒子布局/缓存）→ `aimio_markdown::media::math`、Mermaid 解析/各图布局/缓存 → `media::diagram`、图片编排/缩放/SVG 子集/GIF/两代缓存/远程状态机 → `media::image`；端口收窄为 `TextEngine`/`RasterCodec`/`Localizer`/`PaintBackend`（删除 `MediaProvider`/`MediaHandle`/`Any` downcast）；新增 `scene::VectorAsset`/`VectorItem` 与类型化 `SceneAsset::{Vector,Raster,Gif,Svg}`，公式/Mermaid 统一输出矢量资产供 `CpuiPaint` 通用绘制；核心缓存并入 `LayoutCache`（`clear_all`/`reset_for_width`/`set_base_path_changed`/`set_remote_image`/`layout_math`）；app 删除 `preview/{math,mermaid,md_image}`，保留 `CpuiText`/`CpuiCodec`/`Strings`/通用 `CpuiPaint` 与远程下载线程/waker 适配（核心状态机）；新增 `tests/headless_pipeline.rs`（parse→document→semantic→typeset→scene/query，覆盖公式/Mermaid 各图/本地图/SVG/GIF/data URL/远程桩/脚注/表格/编辑态）与全逻辑 crate 零 UI/结构守卫；核心、app、CLI 全仓测试与 fmt/clippy/check-size/check-secrets 通过。
  - 自检与打包：`cargo xtask selfcheck --shots` 通过并生成 10 张标准页面自检图（另截公式/图表/图片区域目测通过）；`cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss` 重建 `dist\aimio-md-0.1.0-setup.exe`（7,311,677 B，未升版本号）；2026-12-23 所有者验收通过。报告见 [Phase-18 报告](docs/design/specs/phase-18/report.md)。
  - 规划状态：ADR-0019/0020 生效；设计 00/01/02 与 Phase-18 合同定稿，Phase-19 顺延定稿；roadmap Phase-18 已移入已完成/已验收表，文档同步 CHANGELOG/CONTEXT。
- **规划文档（2026-12-23，只写文档未动代码）**：纯后端内核全量下沉、核心 CLI 化与 Agent 铺垫规划完成，待所有者定稿开工——
  - 调研 29 审计：`preview/{math,mermaid,md_image}` 约 1.4 万行纯逻辑与脚注索引等仍在 app；高亮/公式/Mermaid 解析/布局部分适配自 plinth（Apache-2.0 旧快照），Markdown 解析用 `markdown-rs`。
  - 设计 00/01/02 + 方案 18/19：Phase-18 把 math/Mermaid/图片/脚注/阅读几何/缓存/调色板等**所有 UI 无关纯逻辑全量沉入** `aimio-markdown`（自有类型 + `VectorAsset` + 仅 `TextEngine`/`RasterCodec`/`Localizer`/`PaintBackend` 端口，headless 管线与守卫证明内核不挑 UI 栈，行为不变），并新增无 UI 的 `aimio-core` CLI（JSON/JSONL、版本化 schema、结构化错误/退出码、`capabilities`/`schema` 自描述、默认只读无网络）为后续 Agent 接入写文档/契约铺垫。**现状依赖全部保留**（继续 `markdown-rs`，不换 `pulldown-cmark`、不删 `gif`/`roxmltree`/`fluent-*`/`sha2`/`trash` 等）；**plinth 旧 Apache-2.0 快照适配代码保留**并在现有文件上继续完善，当前 GPL-3.0 上游只学思路不复制；Phase-19 改为后续在现有适配代码上改进 Mermaid/公式/高亮覆盖与观感、扩 CLI 域命令（顺延，非本轮强制）。[设计 00](docs/design/specs/phase-18/00-core-extraction-and-portability.md) / [设计 01](docs/design/specs/phase-18/01-self-built-engines-and-deps.md) / [设计 02](docs/design/specs/phase-18/02-core-cli-and-agent-groundwork.md) / [方案 18](docs/design/plans/phase-18-backend-core-portability.md) / [方案 19](docs/design/plans/phase-19-self-built-engines.md)
  - ADR-0019（内核全量下沉/UI 可替换契约 + 核心 CLI 化）/ ADR-0020（现状依赖与旧快照适配代码保留）状态：提议，待所有者确认。[ADR-0019](docs/design/adr/ADR-0019-backend-core-portability.md) / [ADR-0020](docs/design/adr/ADR-0020-self-built-first-minimal-deps.md)
- **调研 30：plinth 当前版本 Markdown 链路调研（2026-12-23，只写文档未动代码）**：plinth 自 v0.1.0 起改 GPL-3.0-or-later（v0.0.8 及更早为 Apache-2.0），只学思路禁止复制；其 Markdown 解析用 `pulldown-cmark`（+`serde_yaml` 等少量依赖），领域逻辑全自研（`plinth-markdown` 2.87 万行/`plinth-typeset` 2.19 万行/`plinth-syntax` 0.82 万行/`plinth-preview` 2.16 万行）：Mermaid 16 类解析+布局、TeX 解析+排版、68 语言高亮、SVG 子集、排版/增量编辑/导入导出；可借鉴共享图布局内核、实时编辑与测试语料思路。[调研 30](docs/design/research/30-plinth-markdown-research.md)

- **Phase-17 主页重设计与快速打开（2026-12-23，所有者验收通过；验收后已重建安装版，未升版本号）**：
  - **主页重做**（含 2026-12-23 按所有者反馈对照 `briefs/222` 重排版）：窄列 420 左对齐居偏上；标识区应用图标 logo 44 + `Aimio-MD` 20 + 版本 11 灰；「开始」分组四行动作（新建文档 / 打开文件 / 添加文件夹 / 设置，行高 32、图标 16 居中 x=18、文字 x=36、右侧快捷键胶囊）；「最近」分组文档与工作区混排（最多 8 条、行高 32、图标区分、路径 11 灰紧随名称、组头「清空」即时清空两类最近、空态文案），失效文档与已移除工作区自动过滤；快速打开入口行放在**最近区下方**（Search 图标 + 「快速打开…」+ `Ctrl+P` 胶囊）；点击最近工作区进入该工作区宫格、点击文档沿用原打开链路；亮暗同口径，页面转场与主页快照同步。
  - **新建文档无目录兜底**：主页动作与 `Ctrl+N` 共用解析（活动工作区 → 当前文档所在目录 → 最近使用的工作区 → 弹选文件夹并自动加入资料库再创建 `未命名.md`），修复无工作区时 `Ctrl+N` 静默无动作。
  - **最近工作区**：`config.recent_workspaces`（上限 20、路径归一去重、旧配置默认空、不升版本），在添加工作区、进入工作区宫格/其下目录、打开工作区内文档时记录，移除工作区时清理；`aimio-workspace::recent` 提供合并/过滤/排序装配。
  - **快速打开弹层**：新动作「快速打开」默认 `Ctrl+P`（设置 › 快捷键可录制）+ 主页入口；搜索范围 = 已添加资料库的 `.md`/`.markdown` 文档 + 工作区根（零 IO 读内存扫描树，不做全文搜索/命令面板/拼音）；空查询显示与主页同源的「最近」分组（≤8）；非空查询空格分词 AND、大小写不敏感、文件名连续优先 > 路径，限 50 条 + 截断提示，命中字符 accent 着色；居中偏上浮层（`theme.scrim` 遮罩、120ms 淡入、`reduce_motion` 直显），↑↓ 选择（边界停住并滚入可见）/ Enter 打开 / Esc 或点击遮罩关闭，IME 组合期 Enter 不触发；设置页与模态挂起时不响应，弹层打开期间阻断其它全局快捷键。
  - 测试与自检：`aimio-config` / `aimio-workspace` 新增单测（去重、上限、清空、合并排序过滤、分词/大小写/优先级/截断/命中区间/中文、50k 匹配耗时守卫）；新增 11 条 Harness 行为测试（主页渲染与清空、最近工作区进宫格、动作行、新建兜底、快速打开过滤/打开/边界/空态/IME/快捷键阻断）与主页布局锁定测试（420 列宽、左对齐 x=10/x=36、行高 32、组间距 20、入口行紧接最近行）；离屏样本 `shot --page home` 与 `shot --page quick-open` 亮暗/窄窗自查。门禁 fmt / clippy `-D warnings` / 全仓测试 / check-size / check-secrets 全绿；详见 [Phase-17 报告](docs/design/specs/phase-17/report.md)。

- **资料库根视图 + 右栏→侧栏联动分档 + 菜单「定位到侧栏」（Q-186~Q-188，2026-12-22~23，所有者验收通过）**：按所有者裁定落地 [ADR-0018](docs/design/adr/ADR-0018-gated-sidebar-sync-and-library-roots.md) / [设计稿 01](docs/design/specs/phase-8/01-library-roots-and-reveal.md)（初版两轮评审否决后的最终形态：**根视图 = 宫格/列表同一条渲染管线的另一个数据源，不存在第二套实现**）：
  - **Q-187 资料库根视图**：点「资料库」分组右栏显示工作区文件夹卡片宫格/列表（随「显示」菜单视图与全局排序）。`gallery::render` / `list::render` / `display_menu::button` 按表面参数化数据源与点击/菜单目标特化——弹簧槽位布局、列表表头四列（点击排序 + 箭头 + 窄窗隐藏）、缩略后台任务管线（根视图虚拟任务域键 + 前纸任务规划 → 真实文档内容矢量微缩）、时间列（根目录真实修改/创建 + 最近访问）、转场快照、滚动复位、空态全量继承；仅自造 `aimio-gallery::workspace_entries` 装配入口（复用 `GalleryEntry`/`sort_entries`/`card_data`/`list_rows`）。点卡片进工作区宫格、面包屑「资料库」段回根视图（Exit 转场回缩到对应工作区卡）；`LibraryOverview` 占位退役改名 `LibraryRoots`；无单文档卡片（条目即工作区目录）。
  - **Q-186 联动分档**：右栏→侧栏联动（`sync_to` 全调用链 + 打开文档父链展开高亮）以资料库分组展开状态为前置——分组收起时右栏导航/开文档不惊动侧栏，展开时保持原完整同步；树→右栏方向不变。测试 `sync_to_is_gated_by_library_expanded`、`gate_tests`。
  - **Q-188 定位到侧栏**：宫格卡片/列表行右键与「⋯」、顶栏当前目录菜单新增「在侧栏中显示」（`MenuOrigin` 来源参数，侧栏行菜单不显示）；触发 = 开侧栏面板 + 展开资料库分组 + **手风琴聚焦**（`sync_to` 同语义：展开恰好到目标层、收起本工作区其他展开项、高亮只落目标行、目标以下不展开）+ 滚动到可见（保存树虚拟列表 Response 走 cpui `scroll_to_row`，动画直接终态）；右栏不跳转。高亮条件改 `library_context`（根视图/内容层都在资料库分组内——根视图触发定位高亮可见，含像素回归测试）。
  - 侧栏行绘制层自 `tree.rs` 拆出至 `paint.rs`（单文件上限）；宫格内存回收把根视图纳入宫格判定。门禁：fmt / clippy `-D warnings` / 全仓测试 86 target 全绿 / check-size / check-secrets；宫格（真实前纸缩略+纸叠+计数）与列表（表头+时间列）shot 自查通过。所有者实机验收通过，验收后重建安装版 `distimio-md-0.1.0-setup.exe`（7,259,401 B，0.1.0 未升）。

- **Q-189 设置页进出场接入页面转场 + 左导航宽度快照（2026-12-23，所有者实机验收通过）**：
  - 设置页进入/返回接入既有页面转场组件（`gallery/transition.rs`）：进入走 `Enter`（主页/资料库根/宫格/列表旧画面快照以 `Live` 淡出，文档旧页不可快照则以 `Live` 淡入实时设置页），返回走 `Exit`（返回可快照页以 `Snapshot` 新画面进场，返回文档以 `Live` 淡入实时内容）；设置页不做离屏快照，`reduce_motion` 直切且不捕获快照；侧栏设置行、返回入口、空态引导、Settings 快捷键统一经 `snapshot` helper 在切换 `main_view` 前捕获旧画面并武装转场，启动即设置页不播转场。
  - 移除 Settings 的转场取消/跳过绘制排除；设置页作为满窗覆盖层脱离侧栏占位，`sidebar` 出现/消失状态机不再随设置页翻转，消除进入/返回时的旧占位联动侧滑；实时淡入首帧铺主题底色避免暗色白闪。
  - 新增 `App::settings_nav_width` 瞬态快照：每次进入设置页取当时主侧栏宽度，设置页期间左导航宽度、返回入口宽度、导航显示阈值均只读快照，退出不写回配置；删除固定 `SETTINGS_NAV_WIDTH` token；默认 280 时仍保持 252 行宽与既有标准断言，主侧栏拖宽/侧栏关闭/窄窗规则保留。
  - 回归测试：新增 `gallery::snapshot::tests::settings_transition_tests` 覆盖主页↔设置、文档↔设置、快速反向、宽度快照会话内冻结与再进入更新、侧栏关闭隐藏导航、减少动效、暗色首帧无白闪；门禁 fmt / clippy `-D warnings` / 全仓测试 / check-size / check-secrets 全绿。
  - 实机验收反馈修正：列表模式下从设置页返回/列表内进退仍播放宫格卡片快照——根因是资料库根视图快照分支写死取卡片（`roots_cards`/`list:false`），未按当前视图模式取列表行；现根视图与工作区共用 `snapshot_state` 按当前宫格/列表取快照，并补齐宫格快照的当前滚动窗口（`render_grid` 按绝对行位+视口裁剪）。新增根视图/工作区状态、宫格滚动窗口、列表往返位图对比回归测试。
  - 所有者实机验收通过；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,263,573 B，0.1.0 未升）。

### Fixed

- **更新检测代理 403 与启动自动检查提示（2026-12-28 所有者验收通过；暂不推送；安装版已重建）**：
  - 现象与根因：软件内开启代理检查更新报 `HTTP 403`——`api.github.com` 匿名请求按出口 IP 限流（60 次/时），共享代理出口被限流返回 `403 rate limit exceeded`（实测代理出口 140.235.141.193 返回 403、直连返回 200）；关闭代理可检测但直连下载慢；发布资产在 `github.com` 不受 API 限流，开代理下载正常（302 秒开）。
  - 修复：`aimio-update` 新增 `fetch_latest_resilient(proxy)`——先 4s/8s 短超时直连探测，失败且配置了代理时回退代理；`aimio-app` `settings_update::start_check` 改用该入口（下载仍走 `effective_proxy`）。效果：开代理可直接检测成功（走直连通的路）并通过代理下载，不再需要关代理妥协。
  - 启动自动检查：原实现已有（release、开启 `updates.auto_check`、非 mock 且存在配置文件，启动延迟 2.5s 后台检查；失败/无更新静默），但发现新版本只写设置›关于页状态、不提示，叠加代理 403 静默失败，用户感知不到。现改为发现新版本弹 toast「发现新版本 vX」（`settings-update-available`），无更新/失败仍静默；`settings-update-auto-check-desc` 文案同步（zh/en）。单测：`aimio-update` `resilient_fetch_prefers_direct_then_falls_back_to_proxy`、`aimio-app` `newer_release_is_offered`（startup toast 断言）。
  - 文档：ADR-0024 修订、`crates/aimio-update/README.md`、CONTEXT/P-074。
  - 验收与安装版：2026-12-28 所有者验收通过（**暂不推送**，提交 `551c315` 仅在本地 main）；验收后重建安装版（0.1.1 未升）：`cargo build --release -p aimio --locked --offline`（3m44s，`target\release\aimio.exe` 22,324,736 B，版本 0.1.1）→ `ISCC.exe installer\aimio.iss`（4.33s）→ `dist\aimio-0.1.1-setup.exe` **8,440,380 B**（2026-12-28 11:25:22）。注：GitHub Release v0.1.1 资产仍为发布时构建（不含本次修复），未重新发布。
- **宫格返回目录后重开同一文档预览白屏（2026-12-28，所有者验收通过；安装版已重建）**：离开文档正文页的工作集回收（Q-211）原用 `rich_editor.clear()` 把唯一活文档 `RichDoc` 随编辑会话一起清掉，宫格再次点击同一文档走 `open_document` 同路径短路不再解析，预览页读到 `editor=None` 只画骨架（白屏）；解锁编辑页重建会话后正常。修复：`RichEditor::release_editing_session`（`document/history/session.rs`）+ `RichEditorState::release_document_page`（`richtext/mod.rs`）保留活文档模型、只丢弃编辑历史/选区/待定样式与覆盖层状态，`gallery/memory.rs` 离开文档页改调它；返回预览按当前视口懒重排回填。新增 `gallery::memory::tests::reopening_same_document_from_gallery_still_renders_preview`；fmt / clippy `-D warnings` / 全仓串行测试 115 targets **1311 passed / 0 failed / 1 ignored** / check-size / check-secrets 通过。验收后重建安装版：`cargo build --release -p aimio --locked --offline`（3m54s，`target\release\aimio.exe` 22,322,176 B，01:12:48）→ `ISCC.exe installer\aimio.iss`（4.454s）→ `dist\aimio-0.1.0-setup.exe` 8,437,672 B，01:12:58（0.1.0 未升）。
- **分栏左右滚动跟随滚不动/卡顿（2026-12-26，所有者实机验收通过；安装版已重建，0.1.0 未升）**：`workspace/scroll_sync.rs` 修复两个根因——① 同步写入对侧后，对侧落点在后续帧被误判为用户滚动，反过来把主动侧拖回，右栏滚轮表现为 37→69→48 反复回弹；现在程序写入带一帧回声抑制，回声不算用户滚动。② 右栏原先只设 `viewport.pending_anchor` 等下一帧兑现，主动侧连续滚动时跟随侧隔帧步进；改为按块锚点换算偏移后同一次布局直接写入右栏滚动容器并同步视口锚点，同时不再设置 `pending_anchor`。新增 `workspace::panes::tests::split_wheel_on_right_keeps_scrolling_and_editor_follows` 与 `split_wheel_on_left_keeps_scrolling_and_right_follows`（双向上下滚动：主动侧不回弹、跟随侧不反向、右栏逐帧不隔帧跳跃），`workspace::scroll_sync::tests` 增两项回声抑制单测，`tests/phase23_guard.rs` 锁定直接写入并禁止 `viewport.pending_anchor = Some`。设计稿 Phase-23 §7 阶段 E 同步修订。实现提交 `e0904b9`；验收后重建安装版：`cargo build --release -p aimio --locked`（3m42s）→ `ISCC.exe installer\aimio-md.iss`（4.66s）→ `dist\aimio-md-0.1.0-setup.exe` **8,346,176 B**（2026-12-26 18:49:49，0.1.0 未升）。
- **输入框统一设计标准与原生粗焦点环清零（Q-202，2026-12-24，待所有者实机验收）**：
  - 新增 `crates/aimio-app/src/ui/input.rs`：`TextField` 统一输入框（圆角 + 1px 边框，悬停 `border_strong`，聚焦 `focus_within` 转 1px `accent` 蓝色发丝线；内层 `unframed()`，彻底不带 cpui 原生 3px 焦点环）；复合输入框（API key + 测试按钮、手动添加模型 + 加号）改用同一 `frame` 外壳。
  - 全仓 `ui.text_input` 调用清零并迁到 `TextField`：设置页（编辑模型商：API key / 名称 / 接口地址 / 环境变量名、模型搜索、手动添加、供应商筛选、代理地址、快捷键搜索）、重命名对话框、快捷打开、富编辑页链接/行内图片/行内公式/callout/代码语言顶部条与富编辑/源码查找替换条。原生粗焦点环不再出现在任何文本输入框（含「编辑模型商」名称框与链接地址框）。
  - 从源头堵死：`tests/structure_guard.rs::raw_text_inputs_go_through_design_system` 禁止页面直接调用 `ui.text_input` / `ui.textarea`；`tests/input_focus_style.rs` 聚焦设置页输入框后像素断言外壳外 2px 无蓝色、外壳内 1px 为 accent 发丝线。标准写入 `docs/design/ui/layout-standards.md` §5 与 `crates/aimio-app/AGENTS.md` 视觉纪律。
  - 改动提交 `94fc8f1`；fmt / clippy `-D warnings` / 全仓测试 / `cargo xtask selfcheck --shots` 全绿。
- **基础编辑与编辑会话闭环（Q-200，2026-12-24，待所有者实机验收；含 Q-199 一并复验）**：
  - 编辑态行尾空白计入行宽：键入空格（含连续空格/软折行/行内公式后/代码块/表格单元格/公式与 Definition 源码框）光标逐格前进，再输入文字顺序正确；阅读态仍不把行尾空白计入行宽。
  - 编辑辅助闭环（对照 ArcMD 编辑流程）：定界符/智能标点转换后紧接退格还原字面原文；空配对 `()` `[]` `""` `''` 退格一次删整对；Tab 在配对内跳到闭合符后（代码块除外）；Q-199 的转换后退出格式/闭字符跳过保留。
  - 编辑↔阅读同源：锁回阅读/切源码或分栏前立即把当前编辑投影到阅读模型，后台解析完成经 `ui.waker()` 唤醒刷新，不再丢刚输入的字或回退旧内容；再切回编辑保留内存内容。
  - 新建文档：作为内存草稿直接落编辑态并自动聚焦，可立即打字；不提前创建空文件、不进侧栏/最近，首次保存才写盘并登记，切换/关窗未保存仍三选确认。
  - 改动提交 `0e26d4e`；新增核心 `tests/editing_trailing_space.rs` 4 条、`tests/phase20_input_assist.rs` +2 条（共 9）、编辑页 `tests_trailing_space.rs` / `tests_editing_session.rs` / `tests_phase20_m1.rs` +1 条；全仓测试（app 253 等）通过，fmt / clippy `-D warnings` / check-size / check-secrets 通过；`selfcheck --perf` 未跑（待本轮统一收口）。
- **输入辅助退出机制（Q-199，2026-12-24，待所有者实机验收）**：
  - 定界符自动转换后退出新格式：键入 `**粗**` 变加粗后继续打字回到转换前的普通样式（原在加粗等外层样式内则回外层），可再次用定界符进入格式、来回切换；光标移动/点击/失焦/撤销沿用既有待定样式清理。
  - 自动配对支持闭字符跳过（type-over）：光标紧贴 `)` `]` `"` `'` 时键入同一闭字符只把光标移过它，不再多打一个重复闭字符（如 `(x` 后键入 `)` 直接退出括号继续普通输入）；不改文档、不占撤销步，代码块同口径。
  - 改动提交 `5eb5e91`；核心 `tests/phase20_input_assist.rs` 新增 2 条、编辑页 `tests_phase20_m1.rs` 新增 1 条；`cargo fmt --check` / `clippy -D warnings` / 全仓测试 / `check-size` / `check-secrets` 通过；`selfcheck --perf` 未跑（仅单字符输入路径分支，无每帧路径改动）。
- **锁按钮解锁态缺口不明显（2026-12-24，所有者验收通过，缺口大小定稿不能再大；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`，8,053,486 B，0.1.0 未升）**：解锁态锁梁改为在右上 315° 提前收尾（缺口上沿抬高、不再垂到右腿根部），锁住态不变；两态外接墨迹宽高一致（像素测试通过）；全量测试通过。
- **宫格转场快照窗口下溢（2026-12-24）**：滚动残留/首行落在末行之后且条目数不整除列数时 `entries.len() - start` 下溢；`gallery/data.rs` 新增 `grid_window` 把 start 钳到条目总数，补回归测试；另补 lightbox 滚轮不穿透背后正文的回归测试；全量测试通过。
- **宫格拉宽拉窄窗口/侧栏不跟手（Q-194，2026-12-23，所有者实机验收通过；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`，7,303,012 B，0.1.0 未升）**：移除 W3 布局过渡（网格卡宽弹簧、列数断点槽位滑入/滑出、文件夹↔文档交叉淡化、列数滞后带）——拖动期间弹簧每帧追赶目标、跨断点时叠加过渡动画，表现为慢半拍与一跳一跳；改为参照 quiet-md `folder_page::page_grid` 的即时布局：每帧由可用宽直接计算列数/卡宽/行高并当帧重排，保留可见行窗口化与槽位声明顺序稳定，卡片悬停/按压弹簧与页面转场不变。删除 `ui/motion/layout.rs`（`LayoutSpec`/`hysteresis_cols`/`Slide`）、`gallery/layout.rs` 槽位过渡状态与 `card_ghost` 淡化层；`gallery/layout.rs` 单测改为即时重排/窗口化/顺序/切目录重置，新增集成测试 `gallery_layout_follows_resize_and_sidebar_drag_within_one_frame` 锁定窗口 resize 与侧栏拖宽当帧到位。
- **已运行实例时双击桌面图标只弹「已在运行」提示框，不唤出已有窗口（2026-12-23，所有者验收通过；安装版 `dist\aimio-md-0.1.0-setup.exe`，7,312,123 B，0.1.0 未升）**：无参数第二实例原先只走 `notify_running()` 系统提示；现经命名管道发送专用聚焦请求（`aimio_platform::send_focus_to_running`，控制字符标记与文件路径区分），已有实例在 `App::update` 收到后调 `focus_window(Window::MAIN)` 恢复并置前主窗口（最小化也恢复），第二实例静默退出；仅管道不可达时回退提示框。平台 `take_incoming` 改为返回 `Incoming { paths, focus }`；平台单测覆盖标记分类，结构守卫覆盖无参数重启动路径；实机自动验证：正常/最小化后双击桌面图标均静默退出且主窗口置前（最小化恢复），最小化后双击文档仍打开 b.md 并恢复，关窗正常退出。
- **关窗后后台残留占着单实例锁：双击文档不弹窗、双击图标提示已在运行但无窗口（2026-12-23，所有者验收通过；后续修复安装版为 `dist\aimio-md-0.1.0-setup.exe`，7,312,123 B，0.1.0 未升）**：上次修复（`650a92e`）在自定义 `cpui::App::update` 时覆盖了默认实现，漏掉「最后一个窗口关闭即 `quit`」；关窗后进程留在后台继续持有单实例互斥锁，之后双击文档被转发给无窗口僵尸进程、双击桌面图标只弹「已在运行」而无窗口，必须强退才恢复。修复：`App::update` 先收外部打开路径，再保留 `app.windows().is_empty() → app.quit()`；结构守卫补断言；实机自动验证：关窗进程退出（反复 4 次）、最小化后第二实例打开文档窗口恢复并置前、再次关窗退出均通过。
- **最小化后双击另一份 .md，窗口不自动弹出（2026-12-23，所有者验收通过；验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`，7,310,733 B，0.1.0 未升）**：Windows 上窗口最小化时 cpui 不再跑 `App::ui`，而外部打开路径原先在 `apply_startup`（ui 帧内）才收，waker 唤醒后路径滞留、窗口也无动作。现把 `single_instance::poll_incoming` 挪到 `App::update`（最小化时仍随 waker 运行），收到路径后调 `AppControl::focus_window(Window::MAIN)` 恢复并置前（cpui 官方语义：restore + focus）；`apply_startup` 移除该调用。结构守卫新增 `external_open_requests_are_polled_in_update_not_ui`；实机自动验证（独立互斥名 + 临时 APPDATA，最小化后第二实例打开 b.md）结果：窗口恢复、置前、标题切到 b.md。已跑 fmt / clippy / 相关测试。
- **主页返回转场后内容下移一跳（2026-12-23，所有者验收通过；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`，7,312,355 B，0.1.0 未升）**：主页→设置→返回时，离屏快照直接渲染主区（`mw × mh`），`home::view` 却用 `窗口高 − 顶栏高` 再扣一次顶栏来算可用视口，垂直居中弹性留白少约 17px；转场结束切回实时主页后内容整体「噔」一下下移。修复：主页视口高度改为显式入参，实时传 `窗口高 − 顶栏高`、快照状态携带 `main_size.1`（主区高），两端口径统一；新增回归测试 `home_snapshot_height_matches_live_main_area` 与 `returning_home_snapshot_keeps_live_content_position`（旧算法下实测快照内容行 142 vs 实时 159，修复后一致）。
- **审计 28 修复批次（Q-185，2026-12-22，所有者验收通过）**：全仓健康审计 [调研 28](docs/design/research/28-ponytail-audit-2026-12-22.md) 的 18 条发现修复 16 条（另 2 条经实测勘误为误报），全程门禁全绿（fmt / clippy `-D warnings` / 全量测试 86 target 975 通过 0 失败 / check-size / check-secrets）：
  - **列表行缓存每帧失效（Must）**：列表渲染帧末漏 `store_rows` 写回（宫格有）→ 列表模式每帧全量克隆 + 排序重建，Phase-16 的行缓存形同虚设；补帧末写回后帧间复用，千项目录不再每帧 O(N log N)。测试 `list_rows_stay_cached_and_recent_sort_refreshes_after_opening_a_document`。
  - **「最近访问」排序打开文档后不更新（Must）**：卡片/行缓存键不含 recent 状态，打开文档（`remember_document`）与进目录（`remember_access`）更新访问记录后不清缓存 → 打开 → 返回后顺序与时间列纹丝不动；两处统一失效缓存（`invalidate_recent_cache`）。失败即红测试同上。
  - **进入/返回目录每步同步全量写盘**：导航改为只改内存 + 帧首 0.3s 防抖落盘（同阅读设置口径），慢盘/网络盘上连续下钻不再每步一次 fsync；退出路径既有 `save_config` 兜底。
  - **转场快照忽略滚动位置**：滚动到中部后导航，旧画面从列表顶部淡出（明显跳变）；`SnapshotState` 带 `scroll_off`，快照按当前滚动窗口取行、渲染平移；列表快照与实时行合并为同一份 `row_content` 渲染（此前两份手写实现图标 16px/字号漂移，转场首帧轻微「缩一下」）。
  - **经空目录中转的导航滚动残留**：空目录提前返回不执行滚动归零（reset 标志却被消耗）→ 之后新建内容的窗口化算出空区间首帧空白；空态分支归零（列表 + 宫格两处）。测试 `entering_an_empty_directory_resets_scroll_despite_consumed_reset_flag`（crate 内）、`scrolling_down_and_returning_via_breadcrumb_reopens_parent_from_top`。
  - **纯键盘/读屏用户无法展开子菜单**：子菜单父行只有 hover/点击激活，补 Enter/Space 键盘激活（与普通项同口径）。测试 `submenu_parent_reaches_keyboard_and_esc_collapses_submenu_first`。
  - **文件夹前纸全排序浪费**：`entry_with_front` 为取当前排序第一份 `.md` 克隆全部直接子项并全排序；改单遍扫描按同一比较规则取最小（千子项目录省整份克隆与 O(n log n)）。
  - **`folder_sorts`/`folder_accessed` 无界增长**：移除工作区按前缀清理两个 map（照 `expanded` retain 先例），config.json 不再残留已删工作区的目录结构。
  - **Esc 在子菜单展开时直达关闭**：改为先收子菜单、再按才关整个菜单（Windows 菜单惯例）。
  - **窄窗隐藏当前排序列时箭头无处显示**：标题列头代为显示激活排序箭头。
  - **重复点当前视图/排序仍写盘**：显示菜单各项只在值真正变化时落盘。
  - **列表时间列历史 DST 偏 1 小时**：`FileTimeToLocalFileTime` 按当前偏移换算改为 `SystemTimeToTzSpecificLocalTime`（按时间点本身的 DST 规则）。
  - **`folder_key` 大小写敏感共享限制**：文档注释登记（Samba/ext4 上两个真实目录折叠同 key）。
  - **死状态纯删 -476 行**：不参与编译的孤儿测试副本 201 行、`inline_html` 死模块 57 行、3 个死函数、3 个死 getter、5 个只写不读死字段（构造链同步简化）、测试像素统计 helper 三份本地复制统一到 `tests/common`、`import.rs` callout 头解析内联副本改调权威 `parse_head`（重复 3→1）、`Failed(String)` 死载荷简化；另登记 `image_meta` 预期消费方与 `folder_key` 限制注释。
  - **重复代码提取净 -238 行**：mermaid class/er 成员块排版共享、原文/译文阅读列脚手架合并（`reading_base/shell.rs`）、richtext 两个浮层条骨架共享（`richtext/bar.rs`）、`aimio-markdown` 测试 Mock 提炼 `tests/common`（9 个测试文件接入）、mermaid parse 上限校验共享；刻意镜像（document_theme/colors 等）按审计豁免不动。
  - **长函数批次（部分）**：`app.rs` 600 贴顶拆出 `app_init.rs`（448 行）；`sequence.rs` 535 行 `layout_sequence` 拆为 182 行 + `sequence_parts.rs`（文本预排/列位/消息行/注释框/参与者框/背景层各一函数，顶部与底部参与者框顺带消重）；审计报告勘误：caret.rs / input.rs 两条长函数为滑窗误报（实测 14/55 行），`scene/build.rs`（~500）与 `blocks_table.rs`（~460）登记后续批次。所有者实机走查通过，验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,252,330 B，0.1.0 未升）。
- **侧栏展开/折叠当前目录时右栏重建闪一下（2026-12-22，所有者反馈）**：点击侧栏目录行原先无条件调用 `gallery::open`（即使右栏已是该目录的宫格/列表）→ 重置滚动、登记/触发转场、缩略图与布局重建。现在当前右栏已是该目录宫格/列表时，点该目录行只切换侧栏展开/折叠，不重开右栏、不重置滚动、不触发转场（按下帧也不登记转场意图）；其他目录仍按既有语义进入宫格。测试 `clicking_the_current_gallery_folder_in_sidebar_only_toggles_the_tree`；Phase-8 设计稿 §2.3 第 4 条同步修订。
- **宫格面包屑样式与文档面包屑统一（2026-12-22，所有者验收反馈）**：宫格/列表页顶栏面包屑原先用 `ui.button(...).ghost().small()`（字号缩小 + 悬停背景高亮），与文档页面包屑（无背景、悬停字体颜色由 muted 变墨色、字号 `font_size_sm + 1`）不一致；现改为同款 `row + text` 悬停变墨色（`hover_shown/hover_commit`），保留点击返回与退出转场意图；集成测试改点 `Role::Label`。
- **从文档返回宫格/列表时闪一下才稳定（2026-12-22，所有者验收通过）**：
  - 根因一：Snapshot 转场收尾帧在 `render_over` 才清 `running`，该帧 `main_column` 已按 `render_active` 跳过实时内容、位图层又不再画，主区露出清屏色一帧；改为帧首 `poll` 到点即收尾（`due` 判定），本帧直接渲染实时页面，不再有白闪帧。
  - 根因二：离开宫格清空缩略图缓存后，返回宫格的 Snapshot 转场快照是占位骨架，转场期间预取已把真实缩略图插入缓存，转场结束「占位→真实缩略图」跳变；Snapshot 转场期间暂停缩略图预取（`poll_rebuild` 早退），转场结束再按需加载淡入。
  - 测试：`transition_is_due_once_its_duration_elapses`、`a_due_snapshot_transition_is_cleared_before_real_content_renders`、`snapshot_transition_holds_thumbnail_prefetch_until_it_ends`。
- **编辑页滚动跳顶 + Mermaid 上缘裁切 + 首开智能标记提前显 `#`（2026-12-22，所有者验收通过）**：
  - 滚动到中部/底部后点选区工具栏或右键菜单命令跳回文首：根因是 `ui.focus(&canvas)` 对超大
    画布按首端对齐触发 reveal，且右键菜单 `close_menu` 在同帧回焦先于下一帧 `refocus`。
    工具栏/菜单关闭帧记录 `scroll_to` 并在下一趟布局恢复，`scroll_caret_into_view` 真正滚动
    时清除恢复值让位给 follow；核心记录 [P-058](.agents/pitfalls/P-058-cpui-focus-scrolls-tall-editor-to-top.md)，
    回归 `tests_regressions::toolbar_click_keeps_scroll_offset_when_document_scrolled`（工具栏加粗 +
    右键复制，断言滚动偏移不变）。
  - 预览/编辑 Mermaid 从下进入视口正常、上边缘接触即整块消失：`scene::build` 的 `Item::Mermaid`
    按 `top + 24 < viewport.0` 剔除（套用行内公式短目标口径），改为 `top + layout.height < viewport.0`
    的矩形相交判断；核心单测 `scene::tests::diagram_ops_stay_visible_while_any_part_touches_the_viewport`。
  - 新开文档开启 Markdown 标记后首次解锁编辑，默认选区停在标题首位置导致 `#` 提前显示：
    智能标记注入 `BlockUiState.caret` 限定 `rich_editor.focused`；未聚焦的默认/旧选区不显示标记。
    核心 `m1a_show_markup` 与 app `m1a` 既有断言同步（未聚焦标题保持无 `#`）。
  - 证据：全量测试、fmt、clippy `-D warnings`、check-size、check-secrets、selfcheck 全绿。
    所有者实机验收通过，验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,161,486 B，0.1.0 未升）。
- **编辑页表格末字命中 + 代码块扁平同色 + Markdown 标记智能识别（2026-12-22，所有者验收通过）**：
  - 表格内文字点击不到末字之后：`inline_query::model_at` 增加叶末尾/起点回落（多叶拼接块
    如表格单元格，点击落在末字之后返回该叶末尾）；核心 `m2_code_table` 补回归。
  - 基座代码块扁平化：`code_fill` 与 `code_header_fill` 统一取 `table_header`（亮 `#F2F3F5` /
    暗 `#28292D`），移除内缘高光与悬停外框变色（不悬浮）；kbd 键帽面随 `code_header_fill` 同步。
  - 显示 Markdown 标记改智能识别：新增 `MarkVisibility::Smart`（设置开关打开传 `Smart`，保留
    `Shown` 核心显式全显）；`BlockUiState.caret` 传入光标（仅光标所在块进缓存键重排）；
    `inline_markup::smart_flags` 按模型范围判定前后标记（粗体/斜体/删除/高亮/行内代码/链接）
    仅在光标落入或紧贴两端时显现；单边标记在内容首位置显现（标题 `# `、列表/任务 `-`/`[ ]`、
    引用 `>`、代码块开围栏 ```` ```lang ````）；表格保持网格（单元格内联规则生效）、图片/徽标
    保持渲染、HTML 源码框平时渲染仅光标落入块时显示源码（点击渲染态落块首）。核心
    `m1a_show_markup` 新增智能与块标记 2 条；app `show_markup_config_controls_editing_layout_markers`
    改为智能行为。
  - 修复智能标记下单击误框选：光标处标记显现使文本重排后，按住指针时用同坐标重算命中会把
    刚点击的位置当成拖选终点而框选一段文字；`RichEditorState.drag_origin` 记录按下位置，
    指针未移动超过 3px 前不更新拖选（`richtext/input.rs`）；app `tests_m1a` 补回归
    `show_markup_click_inside_bold_does_not_select_after_marker_shift`。
  - 证据：`cargo test --workspace --locked --offline` 全绿；`cargo clippy --workspace
    --all-targets --locked --offline -- -D warnings`、`cargo fmt --all -- --check`、
    `scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --perf --shots` 全绿。
    所有者实机验收通过，验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,159,143 B，0.1.0 未升）。
- **Q-172 编辑页两个基础问题修复（2026-12-21，所有者验收通过）**：
  - IME 预编辑不占位导致后文重叠：编辑页渲染在聚焦且有组合文本时，把预编辑作为临时文档（克隆 `RichEditor` 后在当前选区插入，复用提交时的 marks 规则，不写真实文档/历史/投影）交给基座排版，使光标后的文字与折行随预编辑增长正确后移；覆盖层不再自绘预编辑文字，只在基座排版结果上按预编辑区间画下划线并定位 `ime_caret`。
  - 阅读↔编辑切换跳回文首：`RichEditorState.clear()` 不再留下首帧归零的 `scroll_reset`；核心新增 `query::scroll_anchor`/`query::scroll_offset_for`（视口顶内容块 + 块内偏移），阅读页 `ReadingBase` 与编辑页 `RichEditorState` 各存当前锚点，`toggle_lock`/`set_layout` 双向带上锚点并在目标页首帧换算成滚动偏移（两边块缓存估计/实排状态不同，纯像素偏移会错位，锚点才能保持同一段落在同一位置）；`preview_scroll_reset` 恢复为 `preview_scroll` 而非固定 0，从而兼容换文档归零与编辑回切恢复。
  - 回归：`richtext::tests::regressions` 2 条（`ime_preedit_is_typeset_and_shifts_following_text`、`toggling_edit_mode_keeps_scroll_position`，新增 `tests_regressions.rs` 拆出以守 600 行）；证据：`cargo test --workspace --locked --offline`（全绿）、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo fmt --all -- --check`、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --shots`。
  - 同时提出下一轮规划草稿 [Phase-13 编辑页体验回归](docs/design/plans/phase-13-editor-experience-restore.md)（统一基座上恢复行内写作闭环、属性块编辑重设计、交互细节与收口），待所有者定稿；所有者实机走查通过，验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,053,596 B，0.1.0 未升）。
- **Q-171 修复全仓审计 27 的 20 条发现（2026-12-21，所有者验收通过）**：按 [research/27](docs/design/research/27-ponytail-audit-2026-12-21.md) 逐条修复并补回归测试——4 个 Must（代码块行首回车缩进翻倍；横向滚动长行 `clip_text` 平方级前缀测量改单字符累加 O(n)；窗口化实排高度回写估算表消除滚动反复跳变；全选选区矩形视口过滤下推，视口外行不再逐帧测量）；10 个 Should（链接 url/title 拒换行、代码语言拒反引号、行内公式拒 `$`；TSV 判定与解析单一真源，带标题/不齐整内容不再整段误变表格；保存的外部修改守卫与基线刷新补测试；本地图片解码缓存宽度变化保留最近一代，拖窗口不再逐帧磁盘重读重解码；场景 `Item::Image` 补 rect 级视口剔除；`move_vertical` 改顺序游标免全量行表；带样式段落 roundtrip 验证加结果 memo、`apply` 哈希短路免每键全文档深比较；fuzz 新增非空选区回车/表格编辑/链接/硬换行算子；aria 无障碍值改 `Arc` 缓存免每帧 256KB 克隆；翻译防抖加代次门控免每帧全量比较）；Nice（侧栏把手悬停走 `hover_shown/commit`；顶层段首回车支持上方插空段；切文档/清文档清大纲消费状态；本地图片缓存键改 url 哈希免 data URL 整串常驻；死代码/守卫/每帧小浪费 Lean 批次）。fuzz 新算子另挖出并修复 3 个确定性 bug：顶层列表项 outdent 的子列表、段落转换/空段粘贴产物与相邻列表合并（Markdown 无法表达相邻列表边界，导出必失真）。时间派生种子 fuzz 定位为探测器（`#[ignore]`，发现即打印种子可复现）；「空行 + 缩进子列表」的 roundtrip 长尾与行内公式段 CJK Tok 合并（与折行/一比一原则冲突）登记 backlog。证据：`cargo test --workspace --locked --offline`（865 通过）、clippy `-D warnings`、fmt、`check-size`、`check-secrets`、`cargo xtask selfcheck --shots`（9 页离屏图）全绿；所有者实机走查通过，验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,036,313 B，0.1.0 未升）。

- **Q-169 窗口缩放时宫格内存累积（2026-12-21，所有者验收通过）**：`md_base::LayoutCache` 的块缓存按精确 `width` 作键、每文档上限 4096 条，本地图片缓存按 `(url, max_px)` 无上限；缩略图随卡片宽度连续变化，每次缩放都留下不再命中的旧宽度缓存，反复拖宽拖窄堆到数百 MB~1GB，离开宫格才随缩略缓存释放。现在宽度或缩放因子变化时自动丢弃与宽度绑定的缓存（核心块、公式/图表布局、本地图片解码；远端图按 URL 复用保留）；`cargo run` 临时探针实测：纯文本工作区反复缩放活跃堆 58 MB → 2.9 MB、仓库根目录（含图片）峰值 871 MB → 17.8 MB 且多轮稳定。新增单测 `md_base::cache::tests::width_change_drops_layout_caches_instead_of_accumulating`（app lib 333）；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,006,318 B，0.1.0 未升）。
- **Q-168 窗口控制/自绘悬停滞后（2026-12-21，所有者验收通过）**：cpui 普通容器（row/column）的 hot 变化不会自动重绘，多个自绘控件用 `ui.local` 缓存悬停态后只读上一帧值，指针移到相邻按钮时停在旧高亮（窗口最小/最大/关闭按钮最明显：放到最大亮最小、放到关闭亮最大）。新增 `ui/components.rs::{hover_shown, hover_commit}`：提交悬停态变化时 `request_repaint()` 补一帧；替换窗口控制、面包屑段、宫格悬停按钮、lightbox 按钮、设置下拉行、provider 选择行的旧写法。新增回归 `tests/window_controls.rs::window_control_hover_follows_pointer`（最小→最大→关闭依次悬停只亮目标按钮）。
- **统一基座段落内联图片/徽标行排版错乱（2026-12-21，AI 自测通过）**：`md_base/images.rs::layout_paragraph_with_images` 原先逐张竖排段落内的 Markdown/链接包裹图片；现与 HTML 图片路径共享 `md_base/html.rs::layout_image_flow`，空白/软换行分隔的连续图片横向流式换行、行内垂直居中、整行居中。`layout_mixed_paragraph` 原先把 `<a>`/`</a>` 等非图片 `RawHtml` 的占位符当可见文本，导致 `<a><img></a>` + 裸 `<img>` 徽标（ArcMD README 顶部）每张单独成行并把原始标签画成文字；现改用 `images.rs::has_visible_text` 忽略空白/硬换行/纯 HTML 标签占位，非空可见文本才打断图片组；独占 `<br>` 段落按旧预览 `Break` 块计 4z 高（修复徽标区后整体多出 48px 偏移）。新增 `md_base::tests::{consecutive_inline_images_flow_and_wrap, raw_html_anchor_images_flow_without_text_splits, standalone_br_paragraph_keeps_html_break_height}` 与双路径截图门禁 `workspace::reading_base::tests::base_badge_rows_flow_like_legacy`（Markdown/原始 HTML 徽标 + `<br>`，亮暗零可见差异；真实 ArcMD README 顶部基座与旧预览图片坐标一致）；同步 [W2 记录修正](docs/design/specs/phase-12/w2-reading.md)。

### Changed

- **迁移期门面 crate 退役删除（2026-12-23）**：删除 `crates/aimio-md`、`crates/aimio-richtext` 两个重导出门面目录及 workspace 依赖；原门面 11 个集成测试迁入 `crates/aimio-markdown/tests/` 并改经 `aimio_markdown::{parse,document}`；`aimio-app`/`aimio-translate`/`xtask` 全部切到 `aimio-markdown` 公开路径；`aimio-markdown/tests/dependency_guard.rs` 固化两目录不得重建；同步 `AGENTS.md`、架构总览/模块、standards/01/02 与各 README；根 `aimio-md/` 可执行薄壳保留不变。
- **Q-170 cpui 0.4.3 升级（2026-12-21，所有者实机验收通过）**：`third_party/cpui/` 快照由 `v0.4.0`（0 本地补丁）替换为 `v0.4.3`（commit `1ae45c625a4f63c00e7c4814a406711393dda7bc`，0 本地补丁；保持 `members = ["crates/*"]`、不含上游 `examples`/`tests`、`LICENSE`/`NOTICE` 解引用）。`Cargo.lock` 四 crate 0.4.0→0.4.3，新增 11 个 unix-only 包（`zed-xim`/`encoding_rs` 等，Windows 不编入），`tokio 1.54.2→1.54.1` 随 lock 重解析。相对 0.4.0 的净变化：字形缓存/代软上限随显示缩放 2→4 MiB、轮廓 scaler 缓存 8→24、AVX2 coverage mask、2×2 圆角覆盖、linear-sRGB 渐变、RGBA 双线性放大、Windows ClearType 对比度读取/监听，以及 IME 组合期忽略编辑键/触控板跨区手势/toast 关闭键可达/select 弹层与高亮修复；新增 `FontPreload`/OpenType features/springs/reveal 等可选 API。0.4.1/0.4.2 的 Windows DXGI 呈现与 0.4.2 线性文本渲染/分数 DPI hinting 已被 0.4.3 回滚，不算相对 0.4.0 的净收益。证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（app lib 333 + 全部集成/核心测试）、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --shots`（9 页离屏图）全绿；5 页与 0.4.0 基线像素对比差异 0.001%~0.179%（max 通道差 ≤11/255）。同步 `AIMIO-MD-SNAPSHOT.md`、`THIRD-PARTY-NOTICES.md`、[standards/02 附录 A](docs/design/standards/02-coding.md)、根 `Cargo.toml`、roadmap；所有者实机走查未发现差异，验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,034,598 B，0.1.0 未升）；调研与净收益见 [research/26](docs/design/research/26-cpui-0.4.3-upgrade-evaluation.md)。
- **Q-167 宫格布局过渡阻尼/刚度调整（2026-12-21，所有者验收通过）**：`ui/motion/layout.rs::LayoutSpec` 默认参数由 `k=300 / c=40` 先调 `c=30`（拖影偏慢），再整体提速一倍为 `k=1200 / c=60`（k 为弹簧刚度，时间尺度 ∝ 1/√k，快一倍需 k×4；c 随 √k 同倍放大保持阻尼比 ζ≈0.866、轻微过冲不变）；滞后带 24px 不变。同步 `gallery/layout.rs` 注释、`examples/motion_lab.rs` 原型默认值/滑杆范围、`architecture/03-motion-library.md`；单测 `default_spec_matches_owner_tuned_values` 更新为 1200/60。
- **Q-166 宫格内存归还与峰值收敛（2026-12-21，所有者实机验收通过）**：
  - 缩略缓存（A）：`ThumbDoc` 导入 `RichDoc` 后不再保留 `aimio_md::Document`（重复源码 + AST）；估算系数统一 `DOC_ESTIMATE_FACTOR=8`（`bytes = source_len*8 + DOC_FIXED_BYTES`，任务列表最坏估算同口径），`MAX_BYTES` 仍 12 MiB、单目录大文档上限由约 94 篇收紧到约 23 篇；9 篇真实工作区文档 `in_gallery` private commit 实测 23.5→22.3 MB、活跃堆减约 1 MB。
  - 离宫工作集回收（C）：新增 `gallery/memory.rs`（`App.gallery_memory`），离开宫格 2.5s 后触发一次 Windows `SetProcessWorkingSetSize(-1,-1)`（重新进宫格取消、非 Windows 空实现）；实测同目录往返：工作集 35.3 MB（回主页 200ms）→ 2.6 MB（2.6s 后），private commit 不变（20.5 MB）。
  - 测试：`gallery::memory` 2 条（离宫清缩略缓存+2.5s 触发一次不重复、重进宫格取消）、`gallery::thumb::state::tests::cached_entry_uses_calibrated_byte_estimate`；`cargo test --workspace --locked --offline` 全绿（app lib 332）。方案见 [Q-166 方案](docs/design/plans/q-166-gallery-memory-release.md)。
  - 所有者实机验收通过（回主页内存降到初开软件状态）；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,006,683 B，0.1.0 未升）。
- **Phase-12 M4d：编辑显示层统一基座，删除编辑专用排版层（2026-12-21，AI 自测门禁全过；ADR-0017）**：
  - 方向修订：编辑页不得自造渲染排版，显示必须与预览页一比一；图片/网络图片/徽标、代码块、表格、callout、列表、引用、HTML、frontmatter、脚注等全部按基座预览渲染（图片不再隐藏成源码框）；仅公式/Mermaid 保留「源码 + 渲染同显」编辑显示态（后期细化）；第一轮只做基础文本类编辑（段落/标题/列表项/引用正文）+ 公式/Mermaid 源码框编辑，属性块只读、编辑后期重设计；编辑器只提供编辑能力。
  - 删除：核心 `crates/aimio-markdown/src/edit/` 整个目录（18 文件 5,273 行：展示投影/叶布局/绘制项/代码卡/表格/几何盒/图片视觉/标记/几何/场景/缓存）与 `lib.rs` 的 `pub mod edit`；核心测试 `m4b_edit_layout.rs`/`m4c_show_markup.rs` 与 `dependency_guard` 的 edit 守卫（现 6 条）。app `richtext/` 删除 `geometry`/`media`/`preview`/`chrome`/`chrome_ui`/`find`/`menu`/`menu_groups`/`slash`/`toolbar`/`table_scroll`/`callout_panel`/`inline_panels`/`link_panel`/`navigate`/`popup` 及旧测试文件；删除 `preview/md_image/cache.rs`（`ImageCache`/`CacheLookup`）与 `App.image_cache`；`paint_layer` 删除编辑页 `custom_area` 位图分支（只留转场）；`settings` 移除「显示 Markdown 标记」开关（`Config.show_markup` 字段保留兼容、暂不生效）；`ui/menu_system` 删除未用 `is_open_on`/`custom_item`。
  - 基座收窄/新增：`typeset/source_box.rs` 仅保留 MathBlock/Mermaid 源码+渲染同显（删 HTML/Image/frontmatter 源码框）；`typeset/layout.rs` 删除 HTML 编辑源码框分支；新增 `md_base::paint_media`（编辑页复用同一图片/GIF/SVG 媒体元素绘制，`PaintConfig` 与阅读一致）；新增核心 `query/caret.rs`（`resolve_block`/`editable_pos`/`editable_selection`/`initial_pos`/`hit_editable_pos`/`move_horizontal`/`move_vertical`/`move_line_edge`/`normalize_caret`，只消费 `RichDoc` + `LaidDoc`，不排版）。
  - app 编辑页：`richtext/` 收敛为最小覆盖层 `mod`/`bridge`/`overlay`/`input`/`input_source`/`clipboard`/`command`/`tests`；`render` 走 `md_base::LayoutCache`（`editing=true`）→ `scene` → `canvas`（`paint_ops` + 选区/光标/IME）→ `paint_media`，布局与阅读页一致（`reading_geometry` 列宽/页边距、远程图片轮询复用基座）；鼠标点击只落可编辑位置，拖选/方向键/Home/End/上下行用核心 `query::caret`，输入/IME/退格/删除/回车/Tab/撤销重做/复制剪切粘贴/格式快捷键/块转换仅作用于可编辑选区（跨只读块拒绝）；公式/Mermaid 源码框经 `input_source` + `edit_source_block` 保留编辑。
  - 测试/守卫：核心 `tests/m4_edit_display.rs` 改 4 条（Math/Mermaid 源码+预览；图片/远程图片/HTML/frontmatter 编辑态与阅读一致；`query::caret` 可编辑范围/导航/选区）；app `richtext/tests.rs` 重写为 6 条（锁/解锁/输入撤销保存/IME 复制剪切/外部重导入/基座块渲染与只读属性块/图片预览与公式源码框编辑）；app `structure_guard.rs` 重写 `richtext_uses_base_scene_and_has_no_self_layout`（核心 `edit/` 与 app 旧自造模块不得回潮，`source_box` 仅 Math/Mermaid，`richtext` 必须经 `md_base::scene`/`paint_ops`/`paint_media`/`query`）。证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（app lib 329 + `structure_guard` 5；核心 lib 47 + `dependency_guard` 6 + `m4_edit_display` 4 + 其余全过）、`scripts/check-size`、`scripts/check-secrets` 全绿；离屏截图对照 `翻译演示.md` 编辑页与预览页一致（本地 `tmp/shots/m4d/`）；所有者 2026-12-21 实机验收通过，安装版 `dist/aimio-md-0.1.0-setup.exe`（7,005,060 B，0.1.0 未升）已构建。
  - 移交：属性块编辑重设计、公式/图表细化、显示 Markdown 标记恢复（基座 inline）、查找替换/链接面板/右键菜单/斜杠/选区工具栏/表格横滚/悬停按钮/图片 lightbox 等登记 roadmap §3.3；详见 [M4d 报告](docs/design/specs/phase-12/m4d-report.md)、[ADR-0017](docs/design/adr/ADR-0017-editor-display-uses-base.md)、[01 §11](docs/design/specs/phase-12/01-md-backend-layering.md)。


### Added

- **Phase-16 宫格 / 列表视图与排序（2026-12-22，所有者验收通过）**：
  - 顶栏显示按钮（图标随当前视图：宫格 `Modules` / 列表 `List`）点开合并菜单：视图（宫格/列表）、排序字段（标题/创建时间/最近修改时间/最近访问时间）、升序/降序、文件夹优先、仅此文件夹（子菜单：跟随全局 + 字段快捷）；菜单系统扩展分组标题、勾选标记与二级子菜单（跨帧保持），面板绘制拆入 `ui/menu_panel.rs`。
  - 列表视图（`gallery/list.rs`）：表头四列 + 行（图标/标题/时间/⋯），窄窗按阈值隐藏时间列，千项目录按可见行窗口化；点击文件夹逐级进入、点击文档打开、面包屑返回；右键与「⋯」菜单与宫格共用 `show_card_menu` 实现；点击转场动效保留（快照在 `gallery/list_snapshot.rs`，Exit 锚点回退主区中心）；不加载缩略图、不跑弹簧布局（不调 `gallery_layout.update`），切列表即清空缩略图缓存并取消在途预取，回宫格按需重建。
  - 列表行「⋯」菜单锚定在按钮下方 4px、右缘与按钮右对齐（不盖住按钮）；进入目录（列表/宫格点击、面包屑、侧栏树、`gallery::open`）记录目录最近访问时间（`gallery.folder_accessed`），文件夹的「最近访问」列与排序随之生效。
  - 排序与作用域：扫描条目补修改/创建时间（`aimio-workspace`）；`aimio-gallery` 新增 `SortField`/`SortOrder`/`SortSpec`/`entries_from_sorted`/`entries_under_sorted`/`ListRow`/`list_rows`/`format_time`，宫格与列表共用同一排序入口；「最近访问」取应用内打开记录（文档）与目录访问记录（文件夹）；`aimio-config` 新增 `GallerySettings`（视图模式、全局排序、每目录覆盖 `folder_sorts`、目录访问 `folder_accessed`，不升配置版本），仅此文件夹保存完整规则、「跟随全局」清除覆盖。
  - 测试与自检：gallery 排序/时间格式单测 5 条、config 宫格设置与往返单测 3 条、app `gallery::list_tests` 2 条（切列表清缓存、列表行点击登记并启动转场）、集成 `tests/gallery_list_view.rs` 3 条（列表点击逐级进入/面包屑返回/打开文档/右键菜单、表头排序与宫格同步、仅此文件夹覆盖与跟随全局）；`boot::offscreen` 新增 `+list` 自检后缀，`cargo xtask selfcheck --shots` 增加 `gallery+list` 页；i18n 中英文案同步。
  - 证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --perf --shots` 全绿；文档见 [Phase-16 方案](docs/design/plans/phase-16-gallery-list-view.md)、[设计稿](docs/design/specs/phase-16/00-gallery-list-view.md)、[阶段报告](docs/design/specs/phase-16/report.md)。所有者 2026-12-22 实机验收通过；验收反馈的列表分隔线/字号/悬停高亮留白/内容左缩进/「⋯」菜单右对齐下移/文件夹最近访问/进出场收尾闪/宫格面包屑样式已修并复验；验收后重建安装版。
- **Phase-15 后端域下沉 P2~P4：ADR-0016 收口（2026-12-22，AI 自测门禁全过，所有者验收通过）**：
  - P2 新建零 UI `crates/aimio-editor`（ADR-0016 P2）：承接源码编辑器模型/行布局/高亮、查找状态与全部替换计划、选区包裹/链接命令计划、富文本源码框纯计算、富文本查找状态；`lib.rs` 唯一公开入口；`aimio-app` 对应实现删除或收薄为适配，`preview/highlight` 只重导出 `Token`/`TokenKind`；42 lib + 2 依赖守卫。
  - P3 扩展 `crates/aimio-translate`：新增 `window`（目标/可见源块/窗口泵）、`export`（导出判定/缓存清理）、`session`（`TranslateEvent`/`spawn_session` 注入唤醒端口/缓存节流）、`probe`（探测/目录/models.dev）、`parse`（`Parsed`/`parse_units`）；`aimio-app` 翻译/设置探测只留事件循环、线程适配与文案映射；102 lib + 既有集成测试全绿。
  - P4 新建零 UI `crates/aimio-gallery`（卡片模型/目录装配/文件夹前纸/路径归一、缩略预算与任务规划、缩放规格）与 `crates/aimio-platform`（单实例互斥/命名管道 IPC/路径转发、注入唤醒端口，零外部依赖）；`aimio-app` 保留渲染会话/预取线程/`MessageBoxW`/路径落工作区适配。
  - 结构守卫：三个新 crate 各 `tests/dependency_guard.rs`；新增 `crates/aimio-app/tests/phase15_structure_guard.rs`（`backend_domain_logic_lives_in_extracted_crates`：app 禁回潮 P2~P4 实现符号与 OS IPC FFI，必须经各后端公开入口，manifest 依赖与守卫文件存在；app 结构守卫合计 7 条）。
  - 文档：新增 [Phase-15 方案](docs/design/plans/phase-15-backend-remaining.md)、[设计稿](docs/design/specs/phase-15/00-backend-remaining.md)、[阶段报告](docs/design/specs/phase-15/report.md)、`aimio-gallery`/`aimio-platform` README，更新 `aimio-editor`/`aimio-translate` README、架构 02、根 `AGENTS.md`、`crates/aimio-app/AGENTS.md`、`standards/01 §2`、03 清单、roadmap、CONTEXT。
  - 证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --perf --shots` 全绿；默认不重建安装版、不升版本号。
- **Phase-14 后端域下沉 P1：`aimio-workspace`（2026-12-22，AI 自测门禁全过，所有者验收通过）**：
  - 新建零 UI 逻辑 crate `crates/aimio-workspace`（ADR-0016 P1）：承接工作区扫描/路径规范化/侧栏行模型/文档面包屑/显示格式过滤（`WorkspaceFilter`）/文档加载与译文缓存目录·作用域·外部修改判定/文件动作（新建·副本·重命名·移动·删除到回收站·缓存迁移）/保存写盘与另存规划/链接解析与 GitHub 标题 slug/大纲标题提取，`lib.rs` 为唯一公开入口；零 `cpui`/零 `aimio-app`（`tests/dependency_guard.rs`）。
  - `aimio-app` 对应实现删除或收薄为适配：`workspace/{mod,filter,document,section,sidebar/model,links,outline}.rs`、`files/{file_ops,file_ops_fs,save}.rs` 只保留状态收集、结果应用、确认框/toast/刷新与 UI 映射；`trash` 依赖移入 workspace，用户可见行为不变。
  - 结构守卫：`crates/aimio-app/tests/structure_guard.rs` 新增 `workspace_domain_logic_lives_in_aimio_workspace`（app 不得再定义扫描/过滤/写盘/链接/大纲/文件动作实现与 `trash::`，必须经 `aimio_workspace::` 入口，依赖不含 trash）。
  - 文档：新增 [方案](docs/design/plans/phase-14-workspace-backend.md)、[设计稿](docs/design/specs/phase-14/00-workspace-backend.md)、[阶段报告](docs/design/specs/phase-14/report.md)、[crate README](crates/aimio-workspace/README.md)；同步架构模块文档、根 `AGENTS.md`、`standards/01 §2`、03 清单、roadmap。
  - 证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（75 个测试二进制全绿，0 失败）、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --perf --shots`（性能与 9 页离屏图全 PASS）全绿；默认不重建安装版。
- **Phase-13 M4 收尾与阶段报告（2026-12-22，AI 自测门禁全过，所有者验收通过并重建安装版）**：
  - 结构守卫扩展（M3/M4）：app `richtext/` 全域新增禁止自造规则/高亮/剪贴板解析函数断言（`detect_block_rule`/`apply_block_rule`/`highlight_source`/`highlight_line`/`looks_structured_markdown`/`paste_markdown`/`selection_markdown` 只归核心），并断言 `blocks::render_hits` 先于 `context_menu::render`（操作按钮 overlay 不盖右键菜单）。
  - 阶段报告 [docs/design/specs/phase-13/report.md](docs/design/specs/phase-13/report.md)（交付概览、A1~A7 逐条、证据与提交、性能实测、体量/规范复查、UI 走查、已知风险、对下阶段影响）。
  - 沉淀 pitfalls：[P-055](.agents/pitfalls/P-055-editor-attribute-hit-and-empty-anchor-traps.md)（编辑页属性块桥接基座四类陷阱）、[P-056](.agents/pitfalls/P-056-large-code-block-edit-frame-budget.md)（大代码块编辑帧耗先拆段计时）、[P-057](.agents/pitfalls/P-057-roadmap-overview-no-chronicle.md)（路线图总览禁流水账）。
  - 路线图总览重整理：进行中只留真正在途项；Phase-12/Phase-13 收口移入已完成并压缩为一句结论+链接；已完成表去除过程/文件/数值流水账；backlog 清理已实现条目（属性块编辑重设计、编辑页高级能力恢复；图片类编辑仅保留「另开版顺延」）；看板规则新增第 6 条强制限制「严禁路线图总览记流水账」，同步 [standards/06 §4](docs/design/standards/06-documentation.md)。
  - 证据：fmt、clippy `-D warnings`、`cargo test --workspace --locked --offline`（app lib 358）、`scripts/check-size`（2 项既有软提醒）、`scripts/check-secrets`、`cargo xtask selfcheck --perf --shots` 全绿。
  - 验收与安装版：所有者 2026-12-22 验收通过并按要求重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,146,972 B，0.1.0 未升，对应 `c50a10e`）；Q-177/Q-179 验收当时按要求暂未重建，本轮一次性收口。
- **Phase-13 M3 / Q-179 交互细节与回归（2026-12-22 实现并所有者验收通过）**：
  - 回归测试（app `richtext::tests::m3` 3 条）：块输入规则（`# `/`> `/`- `/`1. `/`- [ ] `/全角空格标记 + 空格转换、围栏+Enter 代码块、非首段 `---`+Enter 分隔线，转换一步撤销回段落/再撤销回原文）；跨叶格式（跨两段加粗/撤销、空选区 pending 包裹输入、带格式全选复制输出 Markdown）；剪贴板（结构化 Markdown 粘贴生成块一步撤销、纯文本粘贴不拆块、公式/HTML 源码框内粘贴走源事务一步撤销）。悬停胶囊/无障碍名/复制反馈超时由 M2a/M2b 回归覆盖复核。
  - 空段落编辑态锚点行（输入规则回归暴露）：Enter 新拆/清空的空段落原先无模型 span，每帧被 `query::caret::normalize_caret` 拉回第一段（续写落到前段、空段不可点且光标不显示）；新增 `typeset::blocks::layout_empty_paragraph`（原 `layout.rs` 分支移出）在编辑态用 `inline::empty_anchor_line` 补零宽锚点行（高度保持正文行高，阅读态不变）；核心回归 `tests/m3_editing_flow.rs` 2 条（空段落锚点/caret/normalize/命中；代码块快路径行盒/文本项/叶框/超宽折行回退）。
  - 大代码块编辑重排超预算修复（`xtask selfcheck --perf` `wysiwyg_code` type p95 30.48ms > 16.7ms）：`HighlightCache` 增加最近结果行级增量高亮（`render/highlight/incremental.rs`：公共前/后缀复用、变化行重算与状态传播、重收敛复用，单测与全量逐行等价）；`inline::layout_code_line` 单行快路径（分片宽度一次测量回传、整行 metrics 一次、跳过通用折行）；`code.rs` 行号度量提循环外+按位数缓存、快路径直接生成文本项与叶子（免 `items`/`push_inline` 二次 shaping 与 span 克隆）、容器预分配、`inline_query::items_into`；实测 30.48 → 12.89ms（`selfcheck --perf` 复跑 13.41ms；open 39.4→26.7ms、steady 0.36ms），`wysiwyg_200k` type 7.19~8.51ms 不劣化，1MB heavy 与宫格 perf 均 PASS。
  - 证据：`cargo fmt --all -- --check`、clippy `-D warnings`、`cargo test --workspace --locked --offline`（app lib 358）、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --perf --shots` 全绿；亮暗 `shot` 编辑/预览对照。图片类编辑仍跳过（Q-178 暂缓另开版）；安装版按要求暂不重建。
  - 验收：所有者 2026-12-22 实机验收通过。
- **Phase-13 M2b / Q-177 属性块编辑：callout 与源块（2026-12-22 实现并所有者验收通过；安装版暂未重建）**：
  - 核心：`query::caret` 放开 callout 子树、`Frontmatter`/`HtmlBlock`/`Raw` 文本与 `FootnoteDefinition` 子树；新增 `Scene::ActionKind::CalloutEdit`（`layout_callout` 仅编辑态在头部生成命中，阅读态不生成；`scene::build`/`md_base::adapters` 文案映射，阅读 overlay 忽略）；`typeset::source_box::layout_editable_source` 复用源码卡片；`typeset/layout.rs` 编辑态 HTML 块改显示源码框（不展开子块），frontmatter 展开态编辑页为「摘要行（含折叠按钮）+ 可编辑源码框」（阅读展开仍键值卡，`layout_frontmatter_summary` 编辑态跳过键值卡）。
  - app：新增 `richtext/callout_bar.rs`（顶部面板：无/5 类型选择 + 标题输入 + 应用/取消；回显走核心 `parse_head`，写入 `RichEditor::set_callout_head` 一步撤销，去类型即普通引用；Esc 取消回焦）；`blocks.rs` 处理 `ActionKind::CalloutEdit`（打开面板不抢焦点）与右键 `menu_callout`；`context_menu.rs` 追加「编辑提示块…」；`input_source.rs` 扩展 `Frontmatter`/`HtmlBlock`/`Raw` 源文本读写（复用 `edit_source_block`）；`mod.rs` 接入 `callout_edit` 与 `focus_reset`/选区工具栏抑制。
  - 测试/守卫：核心 `tests/m2_containers.rs` 3 条（另含含图片 HTML 保持图片预览且不可编辑）；app `richtext::tests::m2b` 3 条（另含本地/网络 HTML 图片保持预览、无源码框、点击不改文档）；结构守卫新增 M2b 断言；既有 `m4_edit_display` 作用域与 HTML/frontmatter 断言按 M2b 口径更新。
  - 图片类暂跳过（所有者 2026-12-22 口径）：编辑页所有图片（本地/网络、Markdown 独占与行内、HTML `<img>`/`<picture>` 及表格内图片）保持原图片渲染，不退化源码框；仅纯文本 HTML 块显示可编辑源码框，含图片 HTML 块编辑态按预览展开且 `editable_pos` 拒绝编辑；Q-178/M2c 图片类编辑暂缓，另开版按所有者单独要求实现（修复提交 `abacd8d`）。
  - 验收：所有者 2026-12-22 实机验收通过；按要求暂不重建安装版（现有 `dist\aimio-md-0.1.0-setup.exe` 仍对应 Q-176 `8d4dc93`）。
  - 边界：`Definition` 块编辑入口顺延；Raw 复用既有 `RawFallback` 源码框与 `input_source`。
- **Phase-13 M2a / Q-176 属性块编辑：代码块 + 表格（2026-12-22 实现并所有者验收通过）**：
  - 设计：[M2 属性块编辑设计稿](docs/design/specs/phase-13/01-attribute-block-editing.md)（统一基座编辑态表达 + 代码块/表格/容器源块/独占图片四块族，分 Q-176~Q-178）。
  - 核心：`query::caret` 放开全部代码块与表格单元格（`editable_pos`/`block_is_editable_area`）；`document/table.rs` 增 `TableContext`/`table_context`/`table_step_selection`/`TableEnter`/`table_enter_action` 与 `RichEditor::{table_tab, table_enter}`；代码块/单元格首尾退格删除不跨叶；编辑态空表格单元格生成零宽高度 0 的 `Anchor` 占位行（阅读态不生成、不改行高）；`typeset::scroll_clip` 随横向滚动平移滚动区内行盒（查询几何与裁剪绘制一致）；新增 `Scene::ActionKind::CodeLanguage`（编辑态语言胶囊命中，阅读态不生成）与 `scene::build`/文案映射；`inline_query::base_offset_for_model` 支持行内对象（硬换行）之后的位置映射（修复单元格 Shift+Enter 光标被规范化回文首）。
  - app：新增 `richtext/blocks.rs`——编辑页持久交互态与每帧 `UiState`（代码不折行/悬停块/逐按钮悬停/复制反馈 1.5s/横滚偏移）、消费 `Scene.hits` 的 `Action` 透明可访问按钮（语言胶囊开语言顶部条、复制写剪贴板并反馈、折行切换）与 `ScrollRegion` 横向滚轮（`Input.scroll_x` / Shift+滚轮，不叠加会拦截单元格点击的代理容器）；`RichEditorState` 增交互态与 `last_origin`/`laid`（`focus_reset` 清空）；`mod.rs` 传 `UiState`、渲染 `blocks::render_hits`；`input.rs` 操作按钮点击不落光标、Enter/Tab 接表格 `table_enter`/`table_tab`、编辑叶文本改 `text_at`；右键菜单追加表格行列增删/对齐项（禁用态来自核心 `TableContext::can`，执行经 `edit_table` 一步撤销）；原「代码块只读」断言更新为可编辑。
  - 测试/守卫：核心 `tests/m2_code_table.rs` 3 条；app `richtext::tests::m2a` 3 条（代码块输入/撤销/缩进/Tab/语言胶囊/复制反馈/折行/边界；表格空单元格编辑/Tab/上下同列/Enter 新行/Shift+Enter `<br>`/首格退格/右键行列与对齐/复制 TSV；宽表横滚后单元格仍可编辑）；结构守卫新增 M2a 断言（`UiState` 不再用 default、`blocks.rs` 只消费 `Scene.hits` 与模型事务）；既有 `m4_edit_display` 作用域断言按新口径更新。证据：`cargo test --workspace --locked --offline`、clippy `-D warnings`、fmt、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --shots` 全绿（app lib 352）。
  - 边界：Q-177（callout 头面板/正文、frontmatter 展开源码框、HTML/Raw 源码框、脚注正文）与 Q-178（独占图片面板）待排；横滚滚动条拖拽留 M3。
  - 验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,138,566 B，0.1.0 未升，对应 `8d4dc93`）。
- **Phase-13 M1c / Q-175 选区浮动工具栏 + 右键菜单 + 斜杠命令（2026-12-21 实现，2026-12-22 所有者验收通过）**：
  - 核心查询：新增 `document/activity.rs`（`SelectionActivity`/`selection_activity`，按 `editable_leaves` 统计选区可见正文 runs 的全选格式+链接激活态，忽略对象与空白）；`document/convert/availability.rs` 新增 `can_convert_target`/`can_insert_block`（原 app 菜单可用性规则下沉，覆盖 12 个 `BlockTarget` 与插入门控）。
  - 选区浮动工具栏：新增 `richtext/selection_toolbar.rs`（核心 `query::selection_rects` 定位首/末行，上方不足翻到下方并 clamp 在正文列与滚动视口；五项格式 + 链接 + 「转换为 ▾」下拉；`selection_activity` 激活态、非聚焦 canvas 保焦点/选区、Esc 先关下拉再收起直到选区变化；公式/Mermaid 源码框不显示）与共用 `richtext/popup_list.rs`、`richtext/command_choices.rs`。
  - 右键菜单：新增 `richtext/context_menu.rs`（复用 `ui::menu_system::context`；`ui/menu_system` 恢复 `is_open_on`/`custom_item`）——撤销/重做、剪切/复制/粘贴/粘贴纯文本/全选、五项格式、链接（链接内回显编辑并追加移除）、转换为/插入可展开分组（核心可用性门控 + i18n/快捷键提示）、右键只读代码块（`query::block_at` 定位）追加「代码语言…」（新 `richtext/lang_bar.rs` 顶部条经 `RichEditor::set_code_language` 一步撤销）与「复制代码」、行内公式/图片追加「编辑公式…/编辑图片…」（走 M1b `inline_edit`）。
  - 斜杠命令：新增 `richtext/slash_menu.rs`——顶层 Paragraph/Heading 行首或空白后 `/` 触发、17 项候选（中英/拼音/id 别名过滤、无命中提示）、↑↓/Enter/Tab/Esc/点击、核心 `query::caret_rect` 锚定 `/` 行（翻转/clamp/视口 60% 滚动）、`[trigger, caret)` 清理与目标转换/插入同一 `EditKind::Structure` 一步撤销；`input.rs` 接文本触发/按键拦截/右键落点/Esc 收起。
  - 测试/守卫：核心 `tests/m1c_menu_state.rs` 2 条；app `richtext::tests::m1c` 3 条（工具栏位置翻转/激活态/转换/源码框隐藏、斜杠触发过滤/键盘/点击/清理一步撤销/滚动/上下文门控、右键转换·插入·链接·语言条·公式入口）；结构守卫新增 M1c 模块只消费核心 query 与命令层断言。证据：`cargo test --workspace --locked --offline`、clippy `-D warnings`、fmt、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --shots` 全绿（app lib 349）。
  - 边界：表格行列/对齐与 callout 编辑随 M2 属性块编辑；代码块 pill/复制反馈待 M2（本轮右键复制只写剪贴板）。
  - 验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,127,530 B，0.1.0 未升，对应 `0188a95`）。
- **Phase-13 M1b / Q-174 链接面板与行内对象浮层（2026-12-21，所有者验收通过）**：
  - 核心对象锚点与命中：L1 `InlineSource::Anchor` 经 L3 传入 `Item::Math`/`Item::Image`/`Item::A11yImage` 的 `anchor: Option<DocPos>`（`LayoutBlock.object_anchor` 传递源自行内对象的图片块；块公式/HTML 展开/表格/独占 `BlockKind::Image` 为 `None`）；`scene::build` 对带锚点的行内公式/占位生成 `HitPayload::InlineObject { pos }`，`ImageLightbox` 增 `anchor` 字段；新命中不挂 `a11y`（阅读覆盖层仍按非交互节点声明公式/图片角色）。
  - 链接面板：新增核心 `document/link.rs::{link_context, LinkContext, LinkContextMode}`（非空单叶选区新建、光标处已有链接回显、引用链接回显 `ref_target`，跨叶/代码块/空白/含行内对象拒绝）；编辑页 `Ctrl+K` 打开顶部条（文字/URL/标题 + 应用/移除/取消，Enter 提交、Esc 取消），新建空选区校验失败 toast 且面板保持，写入经 `RichEditor::apply_link`（一步撤销，清空 URL/移除保留文字去链接）；引用链接填 URL 应用转内联。
  - 行内对象浮层：新增 `richtext/inline_edit.rs`——点击 `Scene.hits` 中带锚点的公式/图片/占位（或对象选区 Enter）打开；公式为锚定浮层（命中区下方/上方翻转 + 窗口 clamp，TeX 输入 + `preview::math` 实时预览复用 `md_base::LayoutCache::layout_math`，Esc/外点取消，经 `RichEditor::set_inline_math` 一步撤销）；图片/引用图为顶部三字段条（`set_inline_image_full`/`set_inline_image_ref`）。
  - 测试/守卫：核心 `tests/m1b_inline_hits.rs` 3 条（锚点与 Scene 命中、`link_context` 分支、`set_inline_math` 一步撤销）；app `richtext::tests::m1b` 3 条（链接面板全链路、公式浮层/选区 Enter/Esc、图片与引用图字段往返）；结构守卫断言 `links.rs`/`inline_edit.rs` 只用核心 `link_context`、`Scene.hits` 与模型事务。证据：`cargo test --workspace --locked --offline`（app lib 346）、clippy `-D warnings`、fmt、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --shots` 全绿；所有者实机走查通过，验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,085,526 B，0.1.0 未升）。
- **Phase-13 M1a / Q-173 显示 Markdown 标记开关 + 编辑页查找/替换（2026-12-21，所有者验收通过）**：
  - 核心显示标记：新增 `typeset/inline_markup.rs`，`DisplayOptions.mark_visibility = Shown` 时按行内原子样式/链接合成规范标记（标题 `# ` 前缀、`**`/`*`/`~~`/`==`/反引号、链接 `[text](url)`/引用链接 `[text][id]`；`FlatInline` 增 `link_markup` 保留闭合片段），标记 span 为次要色 `ModelMap::Synthetic`，模型偏移/源码不变；缓存键已含 `DisplayOptions` 自动重排。偏移映射：`inline_query::offset_for_model` 越过边界处合成标记（光标在开/闭标记后），新增 `offset_for_model_before` 供选区终点（不越过闭标记），`selection_rects` 起点用前者/终点用后者；`hit_test` 点击合成标记映射相邻正文边界；左右移动跳过纯标记位置不卡死；`model_at` 支持合成标记回落。首轮边界：仅 `build_spans` 文本叶（段落/标题/列表项文本/引用正文/表格单元格/callout 标题/footnote 头），代码块/公式/Mermaid 源码框与含行内公式的专用排版路径不叠加标记。
  - app 设置与编辑页：恢复 设置 › 外观 › 文档「显示 Markdown 标记」开关（`Config.show_markup` 写盘，i18n 文案沿用）；编辑页 `DisplayOptions` 按配置传 `MarkVisibility::Shown/Hidden`，阅读/译文/缩略图固定隐藏。
  - 编辑页查找/替换：新增 `richtext/find.rs`（`FindEdit` 独立于源码 `App.find`，按 query+revision 重算缓存、当前命中/滚动待办、关闭与重导入清空）；复用共享查找条 `render_find_bar`（查询/计数/上一下一/替换行/替换当前/全部替换/关闭/Esc）与模型层 `aimio_markdown::document::search`（ASCII 大小写不敏感、跳过行内对象占位、公式源码框不参与、代码块/表格单元格参与、10,000 命中上限）；高亮在 `paint_ops` 前按 `query::selection_rects` 绘制（当前实色 `HIGHLIGHT_CURRENT` + 其余 0.22 透明、视口过滤），跳转滚动用 `query::caret_rect`（未实排块回退 `LaidDoc.tops`），不移动模型选区；替换当前独立撤销步、全部替换一步撤销（模型 `RichEditor::replace_match/replace_all`），关闭查找回焦编辑画布（`refocus` 接线）。
  - 守卫/测试：结构守卫允许 `richtext/find.rs` 并要求其高亮/跳转只经核心 `query::selection_rects`/`query::caret_rect`；核心新增 `tests/m1a_show_markup.rs` 2 条（标记显隐与模型不变、缓存切回；光标/选区/左右移动/点击标记映射）；app 新增 `richtext/tests_m1a.rs` 4 条（查找快捷键门控隔离、命中范围与 10,000 上限、当前/淡色高亮与跳转滚动、替换当前/全部撤销与中文替换、显示标记配置控制编辑布局）与 `settings::reading::tests::show_markup_switch_updates_config_and_persists`。证据：`cargo test --workspace --locked --offline`、clippy `-D warnings`、fmt、`scripts/check-size`、`scripts/check-secrets`、`cargo xtask selfcheck --shots` 全绿（其中一次并行跑 `aimio-app --test layout` 的既有宫格转场用例偶发失败，单跑与重跑通过）；所有者实机走查通过，验收后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,053,596 B，0.1.0 未升）。
- **cpui 0.4.3 升级调研（2026-12-21，无应用行为改动）**：核对上游 `v0.4.1`~`v0.4.3` 源码 diff，并在仓库外临时副本用 `v0.4.3` 快照替换（本仓 0 本地补丁）实测：公开 API 只增不改、无破坏；`cargo test --workspace --locked --offline`、`clippy -D warnings`、`fmt --check`、`check-size`、`check-secrets` 全绿（app lib 333 + 全部集成/核心测试）；5 个标准页离屏截图与 0.4.0 基线对比仅圆角/渐变/图片缩放细节差（改变像素 0.001%~0.179%，最大通道差 ≤11/255）。0.4.1/0.4.2 的 Windows DXGI 呈现与 0.4.2 的线性文本渲染/分数 DPI hinting 已被 0.4.3 回滚，不是相对 0.4.0 的净收益；保留的净优化为按显示缩放扩容的字形缓存（2→4 MiB/代）、轮廓 scaler 缓存 8→24、AVX2 掩码混合、2×2 圆角覆盖、linear-sRGB 渐变、RGBA 双线性放大、Windows ClearType 对比度监听，以及 `FontPreload`/OpenType features/`Ui::reveal`/`Ui::spring` 等可选新 API；另含 IME 组合期忽略编辑键、触控板跨区手势连续、toast 关闭键可达、select 弹层/高亮等修复。`Cargo.lock` 将新增 11 个 unix-only 包并重解析 tokio 1.54.2→1.54.1。详见 [research/26](docs/design/research/26-cpui-0.4.3-upgrade-evaluation.md)；升级与否待所有者决定。
- **Phase-12 M4c-2：旧预览回退清理（W5）+ 结构守卫固化 + M4c 阶段报告（2026-12-21，AI 自测门禁全过；未改用户行为）**：
  - 删除 `ReadingBase.enabled` 与 `AIMIO_MD_LEGACY_PREVIEW`；阅读 `workspace/panes.rs` 无条件 `reading_base::render_document`；译文 `translate_view.rs` 只保留 `StreamingBlock`/`estimate_row` 并转交 `translate_base::render`；缩略 `gallery/thumb` 删除 `ThumbParams.base_enabled`/旧 `render.rs`，无条件 `base_render::render_base`。`App` 删除 `block_window`/`translation_window`/`row_docs`/`code_session`/`math_cache`/`mermaid_cache`/`heights_for`（`gifs: GifPlayer` 承接基座绘制），`translate/mod.rs`/`document.rs`/`gallery/{mod,snapshot}.rs` 同步。
  - 删除旧 `preview/` 渲染外壳：`md_view.rs`(+`md_view_tests`)、`md_window.rs`、`md_extra.rs`、`link_action.rs`、`md_inline.rs`、`md_list.rs`、`table.rs`(+`table_tests`)、`callout.rs`、`code.rs`、`html/`、`inline_text/`、`math/{inline,inline_layout,inline_select,inline_source,inline_tests}.rs`；删除 `gallery/thumb/render.rs`、`md_base/shadow_tests.rs`、`richtext/tests_baseline.rs`。保留共享支撑 `preview/{mod,body_width,document_theme,typography,diagram_theme,fonts,footnote,highlight,lightbox,math,md_image,mermaid}`；`LinkClick`/`OutlineMap`/`click_link`/`open_in_browser` 迁 `workspace/reading_base/action.rs`；旧渲染死代码顺带收口（`ui/buttons` 删 `PillStyle`/`pill_button`、`ReadingStyle` 删 `block_align`/`list_depth`、`footnote` 删旧定义渲染、`md_image`/`mermaid`/`math` 删旧 `render*`/`inline*`/`ImageOptions`）。
  - 测试/守卫：app `tests/structure_guard.rs` 扩至 5 条（新增 `legacy_preview_fallback_and_second_layout_stay_deleted`：旧模块文件不得存在、源码禁现回退开关/旧渲染符号、阅读/译文/缩略唯一入口）；核心 `tests/dependency_guard.rs` 扩至 7 条（新增 `edit_respects_core_layers_and_lower_layers_never_depend_on_edit`：`edit` 禁读 `crate::parse`、下层禁引 `crate::edit`）；退役旧双路径对齐测试（阅读/徽标行/译文/缩略图/影子/W0 基线）；`remote_tests` 改调 `poll` 并保留静态只读/宽度升级/超预算常驻/预算淘汰回归。
  - 证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（app lib 395 passed + `structure_guard` 5 + 全部集成测试；核心 lib 47 + `dependency_guard` 7 + 既有集成全过）、`scripts/check-size`、`scripts/check-secrets` 全绿；详见 [M4c 阶段报告](docs/design/specs/phase-12/m4c-report.md)。同步 [01 §11](docs/design/specs/phase-12/01-md-backend-layering.md)、[02 矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md)、[03 清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)、roadmap、`architecture/02-app-modules`、`crates/aimio-app/AGENTS.md`、`crates/aimio-markdown/README.md`、CONTEXT。Phase-12 核心 M0~M4 收口，待所有者实机验收；后续 P1~P4 后端域另排期。
- **Phase-12 M4c-1：显示 Markdown 标记开关（2026-12-21，AI 自测门禁全过）**：
  - 配置/设置：`aimio-config::Config` 增 `show_markup: bool`（默认关；缺字段按 serde 默认补齐，不升 `FORMAT_VERSION`）；设置 › 外观 › 文档新增「显示 Markdown 标记」开关（中英文文案 `settings-show-markup`/`-desc`）并写回配置。
  - 核心：`edit/markup.rs` 由 `DisplayBlock` 块类型与行内 runs 合成规范标记（标题 `#` 前缀 + `**`/`*`/`~~`/`==`/反引号 + 链接 `[text](url)`/`[text][id]`），`MarkVisibility::Shown` 时以 `DocumentColors.caption` 插入 `BlockLayout.display_text`；模型文本 `DisplayBlock.text` 与模型偏移不变；`StyleSpan` 新增 `model`（模型范围），`BlockLayout` 新增 `display_text`/`markup_shown`；`edit::markup` 映射（隐藏态恒等）与 `edit::geometry`（`caret_geom_in_block`/`caret_geom_state`/`hit_pos`/新增 `line_model_range`/`line_width_for_offset`/`hit_line_in_block`/`font_at_model`）、`edit::scene::build`（选区/查找高亮按展示范围生成且在文本下）；`CachedLayout` 缓存键增 `mark_visibility`（开关切换自动重排，关闭恢复隐藏无残留）。
  - app：`RichEditorState.show_markup` 每帧从配置同步并传入 `EditEnv.mark_visibility`；`richtext/` 覆盖层（光标/IME、行首尾/上下行、选区浮条、对象胶囊 chrome）改调核心模型↔展示映射接口；阅读/翻译/缩略图固定 `Hidden`。
  - 测试/证据：核心新增 `tests/m4c_show_markup.rs` 3 条（隐藏默认/展示标记与模型文本不变、光标/命中/行首尾/选区与查找高亮映射、缓存重排与关闭恢复）；app 新增 `settings::reading::tests::show_markup_switch_updates_config_and_persists` 与 `richtext::tests_m4c` 2 条；config 新增 `show_markup_defaults_off_and_round_trips`。`cargo test --workspace --locked --offline` 全绿（app 库 434 含 `richtext::` 63 + `structure_guard` 4；核心全过，含 `m4c_show_markup` 3 + `m4b_edit_layout` 4；三组双路径截图门禁/shadow/perf 通过）；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`、`scripts/check-secrets` 全绿。同步 [01 §11](docs/design/specs/phase-12/01-md-backend-layering.md)（M4c 方案 + M4c-1 记录）、[02 矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md)、[03 清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)、roadmap、`crates/aimio-markdown/README.md`、CONTEXT。移交 M4c-2（旧预览清理/W5 + 守卫固化 + 阶段报告）。
- **Phase-12 M4b：编辑页切换核心 `edit` 排版/几何/场景（2026-12-21，AI 自测门禁全过）**：
  - 核心新增顶层 `edit/`（17 文件均 ≤600 行，零 UI/零 cpui）：展示投影（`display.rs`/`display_walk.rs`/`stamp.rs`）；整篇编辑排版状态 `EditLayout` 与 `EditLayout::ensure`（叶缓存/列宽/展开态/图片态/复制态失效、大文档 `HEAVY_DOC_BYTES` 估算与滚入重排）；编辑叶布局 `BlockLayout { lines, items, pre_items, card, card_h, ... }` 与绘制项 `items.rs`（行内/胶囊/背景/边框/删除线/公式 `Item::Math`/Mermaid `Item::Mermaid`/图片 `Item::Image` 或占位、题注）；代码卡（语言 pill、复制按钮常显、`copied` Check+`code_copied_fill` 过期回 Copy、行号槽、Mermaid 预览/错误行）；表格（列宽、行等高、单元格对齐、共享行顶、宽表横滚 offset clamp）、几何盒 `TableBox`/`CalloutBox`/`QuoteBar`、`edit::geometry` 光标/命中/选区/任务/当前单元格查询；图片视觉 `ImageVisual`/`resolve_visual`；`edit::scene::build(&EditLayout, &EditEnv, viewport, selection_color, &overlays) -> Scene` 输出 `DrawOp`+资产表，选区/查找高亮在正文文本之下。
  - app `richtext/` 切换：删除 14 个自算模块（`boxes`/`display*`/`layout*`/`table_layout`/`geometry` 原实现/`image`/`paint*`，约 3,974 行）；`RichEditorState.layout: EditLayout` 经 `Deref/DerefMut` 兼容旧字段访问；`render()` 改为 `collect_display` → `EditMedia`（公式/Mermaid 复用 `PreviewCaches`）→ `EditLayout::ensure` → app `media::prepare_images`（保留 `ImageCache` 异步解码/视口 near 并写 `layout.images`）→ `edit::scene::build` → `md_base::paint_ops` → app `media::overlay`（消费 `DrawOp::Image` 经 `Scene::asset` 还原 `ImageContent`，位图 `custom_area` + `image_paints`，SVG canvas）+ `overlay::paint_caret`；`geometry.rs` 为薄适配（cpui `Font` 闭包 ↔ 核心 `FontSpec`），`preview.rs` 只留 `PreviewCaches`，`md_base/cache.rs` 暴露 `localizer()`/`cpui_font`。
  - 守卫/测试：app `tests/structure_guard.rs` 增 `richtext_consumes_core_edit_layout_and_scene`（共 4 条：旧自算模块/符号不得回潮、`richtext` 经核心 `EditLayout`/`edit::collect_display`/`edit::scene::build`/`MediaProvider`/`DrawOp`/`edit::geometry`、核心 `edit` 必须持有 boxes/layout/geometry/scene）；核心新增 `tests/m4b_edit_layout.rs` 4 条（列表/任务/引用/callout/脚注/分隔线；代码卡 pill/复制按钮/行号/copied 反馈失效；表格列宽/等高/对齐/共享行顶/宽表 clamp；源码框/图片占位↔Ready/Mermaid 预览/高亮在文本下/资产可还原）。
  - 证据：`cargo test --workspace --locked --offline` 全绿（app 库 431 含 `richtext::` 61 条 + `structure_guard` 4 条；三组双路径截图门禁、`shadow_preview_vs_base_corpus` 0 mismatch、`probe_cache_performance_200kb_and_1mb` 通过）；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`、`scripts/check-secrets` 全绿。同步 [01 §11](docs/design/specs/phase-12/01-md-backend-layering.md)（M4b 记录）、[02 矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md)、[03 清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)、roadmap、`architecture/02-app-modules`、`AGENTS.md`、`crates/aimio-markdown/README.md`、`crates/aimio-app/AGENTS.md`、CONTEXT。移交 M4c（显示标记开关 + 旧预览清理/W5）。
- **Phase-12 M4a：核心编辑显示态源码框与预览（2026-12-21，AI 自测通过；未改用户行为）**：
  - L1：`semantic/source.rs::LayoutBlock` 增 `edit_source: Option<String>`（编辑显示态源码文本；`SemanticDoc` 等价不变）；`semantic/block.rs` 为 `HtmlBlock`（首块）/`Image` 填源码；`semantic::html::preview_text` 迁入核心（app `preview/html/preview_text.rs` 改重导出）；`scene::IconName` 增 `ChevronUp`。
  - L3：新增 `typeset/source_box.rs`：`layout_math_source`（公式源码框 + 下方公式预览）、`layout_html_source`（HTML 源码框 + 纯文本预览，预览为装饰不进模型文本）、`layout_image_source`（独占图源码框 + 图片预览/占位/alt 题注，card 宽只缩不放、远程不加载）、`layout_frontmatter_source`/`layout_frontmatter_summary_edit`、`layout_mermaid_code`（Mermaid 代码卡 + 图表预览/错误行）；`typeset/layout.rs` 在 `editing=true` 按块族分派；`typeset/code.rs` 语言 pill 对 mermaid 显示 "Mermaid"；`typeset/blocks.rs::layout_math` 删除旧编辑分支。
  - 测试/证据：新增核心 `tests/m4_edit_display.rs` 6 条（公式/HTML/图片/远程与失败占位/frontmatter 折叠展开/Mermaid 代码卡与错误）；`cargo test -p aimio-markdown --locked --offline` 全过（6 新 + 既有 64）；`cargo check --workspace --locked --offline` 通过；同步 [01 §11](docs/design/specs/phase-12/01-md-backend-layering.md)（M4 三批方案 + M4a 记录）、[02 矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md)、[03 清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)、roadmap、CONTEXT。移交 M4b（编辑页切核心）与 M4c（显示标记开关 + W5 清理）。
- **Phase-12 M3：图片/徽标/HTML 混排入口收口与媒体请求入场景（2026-12-21，AI 自测门禁全过）**：
  - L1 投影：`semantic` 保持纯 `SemanticDoc` 等价输出，新增 `source.rs` 源位置/模型路径投影（`LayoutGroup`/`LayoutBlock`/`LayoutFamily`/`LayoutCell` + `SourcedInline`/`InlineSource`/`SourcePiece`）；`semantic::html` 公开为唯一 HTML 解析/构树/`HtmlCache` 实现（`Block/Piece/ImageSpec/HtmlTable/blocks_of/html_blocks/track_align`）；`semantic/{block,inline}` 拆出 `html_bridge`/`inline_atoms`/`inline_build` 守单文件 600 行；删除 `typeset/html` 重复解析与旧预览重导出类型。
  - L3 收口：`typeset` 输入改为 `FlatInline`（`inline_flat.rs`）与 `LayoutGroup`；删除 `layout_paragraph_with_images`/`layout_mixed_paragraph`/`layout_html`/`layout_image_flow`/`html_layout.rs`/`html_table.rs`；段落连续图片（含链接包图/HTML `<img>`/徽标链）与 HTML 展开组共用唯一 `layout_image_row`（`layout_flow.rs`），可见文字/公式走 `InlineFlow`、段间 6z；块图保留 Markdown alt 题注、HTML `<img>` 无题注旧口径；`blocks_table.rs` 以 `LayoutTable{from_html}` 统一 GFM/HTML 表格列宽/行高/单元格图文/复制胶囊（`table_width.rs` 拆出列宽）；`cache` 命中路径不归一、离屏估算缓存保持性能。
  - 媒体：`LaidBlock.media_requests`（`MediaRequest{source,origin,format,target_px_width}`，同源取最大目标宽）→ `Scene.media_requests`（可见块合并）；app `LayoutCache::remote_wanted()` 从核心 `laid.blocks` 派生过滤 Remote，`Host` 不再旁路登记；统一 block/compact 占位模板与 `image_error` 原因；空 alt 图片无障碍名统一 `image_a11y_name`（alt → 源 URL → `"image"`）；app `preview/html` 改消费 `semantic::html` 类型（`Align: Option`/`ImageSizing`/`Piece.link_title`）。
  - 测试/守卫：核心新增 `tests/m3_image_pipeline.rs` 6 条（来源/格式/尺寸轴与亮暗 `<picture>`、Markdown/HTML/链接包图等价几何、段落连续图流/折行/占位、统一占位/空 alt A11y、表格单元 Px/GFM 图、`Scene.media_requests` 合并/缩放）；app 新增 `tests/readme_badges.rs` 离线夹具（ArcMD/cc-haha README 顶部 logo、徽标行、`<sub>`、cover、下载徽章、HTML 表格图；记录来源、不联网、不写死本机路径）；核心 `dependency_guard` 扩至 6 条（`typeset` 禁读源形态/`semantic` 不依赖上层）与 app `structure_guard` 扩至 3 条（旧布局函数与 `typeset::html` 不得回潮）。
  - 证据：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline` 全绿（核心 lib 47 + `dependency_guard` 6 + `semantic_normalize` 22 + `typeset_flow` 3 + `scene_query_flow` 3 + `m3_image_pipeline` 6 + doctest 1；app lib 431 + `structure_guard` 3 + `readme_badges` 1 + 既有集成全过）；三组双路径截图门禁通过（既有边界不变）、`shadow_preview_vs_base_corpus` 0 mismatch；perf 200KB steady 981.76µs/滚动 965.22µs、1MB steady 7.97ms/滚动 5.35ms；`scripts/check-size`/`scripts/check-secrets` 全绿。同步 [01 §11](docs/design/specs/phase-12/01-md-backend-layering.md)、[02 矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md)、[03 清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)、roadmap、架构 `overview`/`02-app-modules`、根/app `AGENTS.md` 地图、`crates/aimio-markdown/README.md`、CONTEXT。
- **Phase-12 M2c：L4 场景/查询出口与覆盖层切换（2026-12-21，AI 自测门禁全过；未改用户行为）**：
  - 核心 `scene/`：`DrawOp` 补齐 `Rect`（fill/border/`Corners`，`inside` 描边在生成时换算）/`Circle`/`Vector`/`Icon`（`IconName`+`native`）/`Image`/`Math`/`Diagram`/`Clip`；`ImageOp`/`MathOp`/`DiagramOp`/`HitPayload::ImageLightbox` 仅携带 `AssetId`，`Scene` 增 `assets: Vec<MediaHandle>` 与 `asset(id)`（`MediaHandle` 收口为场景资产表内部载体，实现指针相等比较）；`HitRegion` 带 `a11y: Option<usize>` 关联无障碍节点；`HitPayload` 改类型化载荷（`Link`+`LinkUnderline`/`Task{scope,checked,start}`/`Action{kind,scope,payload}`/`ImageLightbox{asset,alt,source}`/`ScrollRegion{axis,scope,content_w}`）；`ActionKind` 归 `scene`（`typeset` 重导出）；`Localizer` 增 `text_with(key, arg)` 供任务切换文案。
  - 核心 `scene/build.rs::build(LaidDoc, viewport, UiState, Localizer) -> Scene`：按旧绘制口径生成内容坐标 `DrawOp`、按 240px 交互余量生成 `HitRegion` 与 `A11yNode`（叶/标签/公式/图表/图片 Label·Image、任务 Checkbox 经 `preview-task-toggle`、胶囊 Button 按 `UiState` 选键）。
  - 核心 `query/`（纳入禁读 `parse` AST 守卫）：命中/光标/选区矩形/选区文本/词与叶范围/链接·任务命中/块定位/交互块悬停/大纲 tops/跳转几何/命中区查询；几何用 `scene::{Point, Rect}`、测量经 `TextEngine`。
  - app `md_base/paint.rs` 改为 `PaintBackend` 适配器 `CpuiPaint`（`PaintConfig { width,height,offset,z,shadow,still,passive,gifs }`）：主画布绘制非媒体原语（文本/矩形/圆/矢量/图标/公式/图表），按场景资产表统一声明图片/GIF/SVG 元素（圆角裁剪/阴影/静态首帧/GIF 推进）；`open_image_lightbox`/`a11y_role` 适配；`md_base/query.rs`、`reading_base/image_layer.rs`、`preview/md_image/item_static.rs` 删除。
  - 覆盖层切换：`workspace/reading_base/overlay.rs` 消费 `Scene.hits/a11y` 声明滚动/链接/任务/胶囊/图片点击与无障碍控件，选区高亮/拖选/词叶/复制/悬停块/大纲跳转改调核心 `query`；`gallery/thumb/base_render.rs` 消费 `Scene` + `PaintBackend`（`still=true, passive=true`）+ `Scene.a11y`；`ReadingStyle`/旧 `preview` 回退路径保留。
  - 证据：新增核心独立测试 `tests/scene_query_flow.rs` 3 条（Scene 出口/资产表/本地化、光标选区词叶、大纲跳转交互块）；`cargo tree -p aimio-markdown --depth 1` 仍仅 `icu_segmenter`/`markdown`/`unicode-segmentation`；`cargo test --workspace --locked --offline` 全过（app 库 431 + `structure_guard` 2）；三组双路径截图门禁通过（既有边界不变）、`shadow_preview_vs_base_corpus` 0 mismatch；`probe_cache_performance_200kb_and_1mb` 200KB steady 1.00ms/滚动 0.96ms、1MB steady 6.30ms/滚动 6.06ms；fmt/clippy `-D warnings`/check-size/check-secrets 全绿。同步 `01/02` 文档、架构 `overview`/`02-app-modules`、`AGENTS.md` 地图、`crates/aimio-markdown/README.md`、CONTEXT；移交 M3：媒体请求入库 `Scene`/图片徽标 HTML 混排收口。
- **Phase-12 M2b：L3 排版核心迁入 `aimio-markdown::typeset` + 端口适配，`md_base` 变薄门面（2026-12-21，AI 自测门禁全过；未改用户行为）**：
  - 核心新增 `typeset/`（零 UI/零 cpui，仅纯 Unicode 依赖 `icu_segmenter`/`unicode-segmentation`）：`types.rs`/`style.rs`（`RenderStyle` 与 `LaidDoc`/`LaidBlock`/`Item`/`Span` 等核心自有类型，几何/颜色/字体用 `scene::{Rect, Color, FontSpec, Corners, IconName, Align}`）；`inline*.rs`/`math_inline*.rs`/`wrap.rs` 唯一 `InlineFlow`（UAX#14 折行/标点挤压/禁则迁移自 `preview/inline_text/wrap.rs`）；`layout.rs`/`blocks*.rs`/`code.rs`/`html_layout.rs`/`html_table.rs`/`images.rs`/`scroll_clip.rs`/`cache*.rs` 唯一 `BlockFlow`、各块族与块级缓存/窗口化/离屏估算；`html/` 原 `preview/html` 解析/构树/对齐纯逻辑（含单测）；`table`/`list`/`callout`/`footnote`/`quote`/`image` 纯函数单一真源。
  - 端口（`ports.rs`）：`TextEngine`（`FontSpec` 增 `tabular_nums`/构造器，`FontMetrics` 增 `x_height`/`cap_height`/`cell`）；`MediaProvider::{load_image, image_error, layout_math, layout_mermaid}`（图片解码/缓存/远程需求、TeX 公式布局、Mermaid 布局与本地化错误由 app 适配器承担；媒体经 `MediaHandle` 不透明句柄传递）；`Localizer`（callout 默认标题/代码胶囊/表格复制文案键）。
  - app：`md_base` 缩为薄门面（7 文件：`mod`/`cache`/`paint`/`query`/`types`/`tests`/`shadow_tests`）——`cache.rs` 为 `LayoutCache` 包装 + `CpuiText`/`Host`/`Strings` 适配器；`paint.rs` 映射核心 Item → cpui；`query.rs` 暂留 app 消费核心 `LaidDoc`（M2c 迁核心）；`reading_base/overlay.rs` 拆出 `image_layer.rs` 守 600 行；旧 `preview` 共享纯函数/HTML 构树改为重导出核心。W2/W3 覆盖层调用面与行为不变。
  - 证据：`cargo tree -p aimio-markdown --depth 1` 仅 `icu_segmenter`/`markdown`/`unicode-segmentation`（无 cpui/aimio-app）；核心单测 52（含迁入的 html parse/build 11 条）+ `semantic_normalize` 22 + `dependency_guard` 4（`render`/`typeset` 纳入禁读 `parse` AST）+ 新增 `typeset_flow` 3；`cargo test --workspace --locked` 全过（app lib 431，11 条随实现迁核心）；三组双路径截图门禁通过（零可见差异，既有边界不变）、`shadow_preview_vs_base_corpus` 0 mismatch；`probe_cache_performance_200kb_and_1mb` 200KB steady 1.00ms/滚动 0.94ms、1MB steady 5.50ms/滚动 5.92ms（同量级）；fmt/clippy `-D warnings`/check-size/check-secrets 全绿。
  - 同步 01 §11、02 覆盖矩阵、roadmap、架构总览/`02-app-modules`、`AGENTS.md` 地图、`crates/aimio-markdown/README.md`、CONTEXT；遗留 M2c（`Item → Scene`/查询迁核心/覆盖层切场景/结构守卫）与 M3（TeX/Mermaid/图片解码核心化评估）。
- **Phase-12 M2a：L2 渲染样式单一真源迁入 `aimio-markdown::render`（2026-12-21，AI 自测门禁全过；未改用户行为）**：
  - 新增 `render/`（零 UI/零 cpui，自有 `scene::Color`）：`reading.rs` 阅读字号/行高常量与 clamp（`aimio-config` 改为重导出，保持配置入口与排版推导同一真源）；`typography.rs` 排版规格表 `TYPOGRAPHY`/`Typography`（`from_reading`/`scaled`/`heading*`）与全部 spec；`colors.rs` 亮暗调色板 `DocumentColors`/`SyntaxColors`/`CalloutKind`（统一用 `document::callout::CalloutKind`）/`CalloutTone`/`callout_tone`；`diagram.rs` `DiagramSpec`/`DiagramColors`/`diagram_colors`；`highlight/` 原 `preview/highlight` 语言表/词法/缓存（13 文件，公开 `Language/LineState/Token/TokenKind/HighlightCache/highlight_source/highlight_line/language_label/resolve_fence`）。
  - app `preview/{typography,document_theme,diagram_theme,highlight}` 改为核心类型门面 + cpui 颜色映射/`ReadingStyle` 适配（删本地调色板/规格/词法常量与重复 `CalloutKind`；`to_cpui` 分量逐一照搬）；其余调用方零改动。
  - 证据：`cargo tree -p aimio-markdown` 仍仅 `markdown → unicode-id`；`aimio-markdown` 单测 41 通过（含迁移的高亮/规格/调色板/阅读偏好测试）；`cargo test --workspace --locked` 全过；双路径截图门禁（阅读/翻译/缩略图三组）通过、零可见差异；`probe_cache_performance_200kb_and_1mb` 200KB steady 1.30ms/滚动 0.93ms、1MB steady 5.98ms/滚动 5.81ms；fmt/clippy/check-size/check-secrets 全绿。
  - M2 分三子批（M2a 样式 → M2b L3 排版核心与端口适配 → M2c L4 Scene 出口/覆盖层切换/结构守卫），见 `docs/design/specs/phase-12/01-md-backend-layering.md` §11；同步 01/02、roadmap、架构总览、根 `AGENTS.md`、`aimio-markdown` README、CONTEXT。
- **Phase-12 M1：Markdown 总后端 `aimio-markdown` 骨架 + `parse`/`document` 迁入 + L1 语义归一（2026-12-21，AI 自测门禁全过；未改用户行为）**：
  - 新增零 UI/零 cpui/零 app crate `crates/aimio-markdown`：`parse/` 承接原 `aimio-md`（AST/原文偏移/大纲/引用定义），`document/` 承接原 `aimio-richtext`（`RichDoc`/往返/编辑事务/`DocMeta`）；旧 `crates/aimio-md` 与 `crates/aimio-richtext` 改为重导出兼容门面（迁移期保留、app/translate 零改动，原测试全过）。
  - L1 `semantic/`：`normalize(RichDoc, DocMeta) → SemanticDoc`（块族/行内语义节点/对齐/链接/表格/脚注/公式/图片分类与媒体状态）；行内流式 HTML 标签归一（跨 `RawHtml` 片段配对 `<a>/<kbd>/<sub>/<sup>/<code>/格式标签/img/br`、单图链接折叠为 `Image{link}`、未知标签保留内容不漏字形）；独占单图→`ImageBlock`、连续图片→`BadgeChain`、`HtmlBlock` 拆子块、跨块 HTML 对齐栈；纯 HTML 片段解析从 app `preview/html` 迁入 `semantic/html/`（旧路径冻结并存至 M2/M3）。
  - L4/端口骨架：`scene/` 自有几何/颜色/字体规格/`DrawOp`/`HitRegion`/`A11yNode`/`Scene`；`ports.rs` 定义 `TextEngine`/`MediaProvider`/`Localizer`/`PaintBackend`；场景生成器与 app 适配留 M2。
  - 依赖守卫 `tests/dependency_guard.rs`（manifest 无 cpui/aimio-app、源码无 `cpui::`/`aimio_app`/`crate::preview|workspace|translate`、`semantic`~`scene` 不读 `parse` AST、`parse`/`document` 单向下行）+ `cargo tree -p aimio-markdown` 仅 `markdown → unicode-id`；`tests/semantic_normalize.rs` 22 条等价/分类/块族用例（覆盖矩阵 §3 各行）；`01 §10` 记录 M1 微调与证据。
  - 同步 `01/02/03` 状态、ADR-0015 实施注记、roadmap、架构总览/`02-app-modules`、根 `AGENTS.md` 仓库地图与分层红线、`crates/aimio-markdown/README.md`、旧 crate README 门面注记；全门禁 fmt / clippy -D warnings / workspace tests / check-size / check-secrets 通过。
- **新增规范 11：后端优先与新能力归属判定（2026-12-21 所有者立规，文档）**：新功能/能力实现前必须先做「后端归属判定」——分析能否独立成后端核心逻辑块（脱离 app/cpui/窗口/画布/App 状态可单测）；除必须由 UI 接管的绘制适配/交互覆盖层/瞬态界面状态/平台界面适配外，所有解析、领域模型/状态机、算法、fs/网络/进程/缓存/调度、校验/归一、文档几何/命中、业务数据一律归后端分组并暴露唯一公开入口；判定结果写入任务单/设计稿后再写码，例外需逐项明示并经所有者确认。配套：[standards/11-backend-first.md](docs/design/standards/11-backend-first.md)（含判定流程、后端块最低要求、App 禁止清单、流程接入点）、根 `AGENTS.md` 红线/一轮工作/文档索引、`standards/00` 索引与 `02`/`08` 流程接入；ADR-0016 与 03 清单补执行规范链接。
- **2026-12-21 架构设计：Markdown 后端总分组 `aimio-markdown` + app 可独立后端清单（仅文档，未改代码；评审中）**：
  - 新增 [ADR-0015](docs/design/adr/ADR-0015-independent-markdown-core.md)（部分取代 ADR-0014 的「`md_base` 留在 app/不新增 crate」表述）与 [后端分层设计](docs/design/specs/phase-12/01-md-backend-layering.md)：Markdown 后端收归零 UI 总后端 crate `aimio-markdown`，内部类 `parse`（承接原 `aimio-md`）→ `document`（承接原 `aimio-richtext`）→ 语义归一（SemanticDoc）→ 渲染样式（StyledDoc）→ 排版几何（LaidDoc）→ 出口场景（Scene）；`aimio-md` 成为总后端内的一类，旧 crate 迁移为 shim 后退役；UI/覆盖层只消费绘制指令、命中区、无障碍节点与几何查询；文本测量/媒体解码/绘制/文案经端口注入，网络仍在 update/translate。
  - 新增 [语法覆盖矩阵](docs/design/specs/phase-12/02-syntax-coverage-matrix.md)：先归一为有限语义节点 + 正交属性轴再进唯一渲染/排版入口，按域分组登记（图片细分本地/远程/data、位图/SVG/GIF、链接包图、徽标链、引用图、HTML img/picture/表格单元、失败占位等；文本/链接/对齐/列表/代码/公式/图表/表格/HTML/frontmatter/脚注/显示态同逻辑）；新增/修复只在对应分组与归属层补并补等价写法归一测试，禁止 app 按语法分支或多入口布局。
  - 新增 [app 可独立后端清单](docs/design/specs/phase-12/03-app-backend-extraction-inventory.md)（2026-12-21 静态扫描，app 约 8.4 万行）：除 Markdown 家族（preview/md_base/richtext 的渲染排版纯逻辑整体迁 `aimio-markdown`）外，今日零 `cpui`/零 `App` 且边界清楚约 2,361 行（工作区扫描/树模型/面包屑/文件路径 1,171 + 源码编辑器 model/layout/highlight 1,190）与约 3,000~4,500 行混合在 App 文件中的纯逻辑候选（文档/链接/文件/保存、编辑器命令/查找、富文本显示/会话、媒体解码、翻译会话/导出、探测/目录、宫格数据/预取/状态、单实例 IPC）**全部按 ADR-0016 下沉后端**；入口草案与排序：P0 `aimio-markdown` → P1 `aimio-workspace` → P2 `aimio-editor` → P3 扩展 `aimio-translate`/`aimio-config`/`aimio-update` → P4 `aimio-gallery`/`aimio-platform`（可先模块）；不为每模块造 crate（目标 7~9 个逻辑 crate）。
  - 新增 [ADR-0016](docs/design/adr/ADR-0016-ui-only-app-backend-core.md)（UI 零纯逻辑原则）：`aimio-app` 只留 UI/适配/瞬态界面状态/编排；解析、领域模型/状态机、算法、fs/网络/进程/缓存/调度、校验/归一、文档排版几何/命中、第二份业务数据全部归后端；每域暴露唯一公开入口（命令/查询/事件/数据结构），调用方向 app→后端、后端零 cpui/零 app；混合文件先拆接缝，新能力先开后端入口再接 UI；结构守卫与调用链可循。
  - 同步 ADR-0014/ADR INDEX、Phase-12 设计稿/合同、roadmap 决策日志与 CONTEXT；待所有者评审定稿后按 M1~M4 迁移（核心骨架+parse/document 收拢+归一 → 渲染排版+适配 → 图片/徽标收口 → W4/W5 核心收口与清理），app 其它后端域按 03 清单与 ADR-0016 逐域下沉。
- **Phase-12 W3：翻译视图与缩略图卡片切换统一基座（2026-12-21，AI 自测通过；含内部回退开关）**：
  - 翻译视图逐行走 `RichDoc → LaidDoc` + 阅读覆盖层（行高来自基座，取代 `RowWindow` 估高）；「翻译此段」链接经基座覆盖层触发单段翻译并回填，滚动窗口续译/表格列宽/对照仅译文正常，原文与源文件不变；双路径截图门禁四组合通过（已知边界：代码卡阴影、对照表格水平细线 ≤15 通道抗锯齿差）。
  - 缩略图卡片走同一 `LayoutCache`/`paint_doc`（`still` + 缩放参数、跳过文首 H1、首屏行数预算、静态图片层与透明无障碍叶）；双路径截图门禁亮暗通过（已知边界：缩略比例下代码卡阴影集中超 8 阈值，其余区域零差异）。
  - 补齐 W2 微交互：链接悬停/聚焦下划线、代码/表格胶囊按钮自身 hover 底色；基座修正缩略 `still` frontmatter 摘要行高与 `render_document` 显式 `top` 参数。
  - 全门禁通过（fmt / clippy -D warnings / workspace tests / check-size / check-secrets）；详见 [W3 记录](docs/design/specs/phase-12/w3-translate-thumb.md)。
- **Phase-12 W2：阅读页切换统一基座（2026-12-20，AI 自测通过；含内部回退开关）**：
  - 阅读正文走 `workspace::reading_base`（`RichDoc → LayoutCache::layout_windowed_with_ui → paint_doc` + 覆盖层）；`App.base_reading.enabled` 内部回退开关可切回旧预览。新路径补齐：远程图片（需求登记→轮询→注入重排）、宽表/不折行代码横向滚动代理与基座裁剪、lightbox 本地 source、图片阴影/圆角、公式/Mermaid/代码胶囊/行号/列表序号/脚注标记无障碍、段落内 HTML `<img>` 与链接包裹图片混排、占位失败原因。
  - 双路径截图门禁：四套语料 × 亮暗逐像素对比，可见差异（通道差>8）core/image/complex-light/complex-dark(2px)/extra-light(8px) 均在已知圆角边框抗锯齿边界内（≤10px/图）；修正列表 marker、内描边、语言胶囊宽度、callout 正文色、frontmatter 按钮、脚注基线、行内公式基准字号/基线、`<kbd>` 边框等。
  - 覆盖层行为回归：拖选/双击/三击/Ctrl+A/Ctrl+C、代码折行/复制/悬停胶囊、表格复制/横滚、frontmatter 展开、脚注跳转、任务锁定忽略、图片 lightbox；既有集成 `code_block`/`diagrams_images`/`list_markers`/`math_block`/`w4_content`/`w5_table_lightbox` 全过；全量 workspace 测试通过（lib 446 passed + 集成全过）。已知缺口：链接 hover 下划线/胶囊按钮 hover 底色留 W3 前补齐；详见 [W2 记录](docs/design/specs/phase-12/w2-reading.md)。
- **Phase-12 W1 收尾：绘制/交互环节迁入（2026-12-20，AI 自测；未接入用户路径）**：
  - 行内公式真实 TeX 混排（`math_inline.rs`/`math_inline_source.rs`）：token 折行、公式盒宽度/基线、表格单元格撑高，口径对齐预览 `preview::math::inline`。
  - 交互状态契约：`UiState`/`BlockUiState`（悬停/复制/frontmatter 展开/代码不折行）进入块级缓存键；新增 `Item::{FillCorners, Icon, Border, Action}`（`ActionKind` = 代码折行/复制、表格复制、frontmatter 展开）。
  - 代码块完善（`code.rs`）：卡头圆角、语言胶囊、折行/复制胶囊、横滚区、行号等宽数字、内缘高光/外框/悬停描边；表格完善：列竖线、表头圆角、外框、复制胶囊、宽表横滚；callout 图标/描边；frontmatter 折叠/展开卡片与缩略摘要行；HTML 表格单元格图片与连续同对齐多图流式排布。
  - 拆分 `html_table.rs`/`math_inline_source.rs` 守 600 行；影子对比保持 0 差异，全量 lib 测试 438 项通过；逐行行盒/绘制项像素对比移交 W2 双路径截图。
- **Phase-12 W1：统一排版内核 + 影子对比 + 性能回测（2026-12-20，AI 自测；未接入用户路径）**：
  - `md_base/` 补齐统一内核：块级缓存/局部重排/窗口化/离屏降级（`LayoutCache`），按顶层块语义哈希 + 块环境 + 列宽/显示条件命中，未变块复用 `Rc<LaidBlock>`、下方块仅平移；块内坐标统一为块内坐标。
  - 块/行内环节迁入：代码语法着色+行号+语言胶囊、Mermaid 布局/绘制/回退、块图片与段落内联图片同步解码/圆角/题注、HTML 块与表格/图片、callout、脚注定义编号+回链热点、链接/脚注/任务命中（`link_at`/`task_at`）、`<kbd>/<sub>/<sup>` 行内 HTML、引用式链接/图片解析。
  - 模型层新增 `aimio-richtext::meta` 作为脚注索引/引用定义表/图片解析/frontmatter 摘要唯一口径；编辑展示页与其统一。
  - W1 影子对比转为正式测试：四组语料 × 多宽度 × 亮暗逐块高度/top 全绿；性能回测 200KB 稳态 0.76ms / 窗口滚动 0.75ms，1MB 稳态 4.34ms / 窗口滚动 4.43ms（均优于 Phase-11 基线）；详见 [W1 记录](docs/design/specs/phase-12/w1-kernel.md)。
  - G9 表格单元格 `<br>` 所有者确认=硬换行：预览与已知边界测试同步为两行口径；剩余逐行/绘制项对比与行内公式/位图绘制/部分交互环节留 W1 收尾。
- **Phase-12 W0：覆盖度审计 + 垂直切片探针（2026-12-20，AI 自测通过，未接入用户路径）**：
  - 新增 `crates/aimio-app/src/md_base/` 统一排版基座垂直切片（ADR-0014）：`RichDoc → LaidDoc/LaidBlock/Item`
    整页方框流、唯一行内排版（复用 `wrap_styled`）、表格权重列宽、块高变化下移、命中/光标/选区几何查询、
    可见块绘制；7 个单测通过（含 320×120 画布绘制冒烟与 200KB 采样：测试构建导入 46.7ms + 整篇布局 29.4ms，
    无缓存/无窗口化、非门禁）。
  - `docs/design/specs/phase-12/w0-audit.md`：`RichDoc` 覆盖度矩阵与缺口 G1~G9 处置（定义表/脚注索引统一、
    HTML 渲染改吃 raw 片段、图片块解析、行内 HTML 状态机、frontmatter、任务定位、callout 嵌套源范围、表格
    `<br>` 口径待定）；现有预览 vs 编辑页样本基线与 W1 移交清单（全量影子对比工具、缓存/窗口化、完整绘制项）。
  - 新增 `richtext/tests_baseline.rs` 样本基线（1300×820 亮色混合夹具：预览顶层高度合计 515.05px = 编辑页
    正文占高 515.05px）；`preview::md_window::BlockWindow::measured_heights()` 仅 `#[cfg(test)]` 访问器。
  - 同步：Phase-12 合同/设计稿定稿、`02-app-modules` 与 `crates/aimio-app/AGENTS.md` 登记 `md_base/`、roadmap、
    CONTEXT。未改阅读/翻译/编辑/缩略图运行行为。
- **架构决策 ADR-0014 与 Phase-12 设计稿：统一 Markdown 排版基座（2026-12-20，评审中，仅文档）**：
  - 所有者决定彻底取消预览与所见即所得编辑页的两套排版层：解析/渲染/排版统一为唯一可调用基座，
    阅读、翻译回填、编辑、缩略图卡片都是基座之上的覆盖层；编辑为整页全块编辑态（块高变化时下方块
    整体下移），源码符号显隐作为显示设置项；基座只有一个以保证全软件样式永远统一。
  - 新增 [ADR-0014](docs/design/adr/ADR-0014-unified-markdown-base.md)（部分取代 ADR-0013 中两套排版层的
    后果；富模型真源/往返保真/锁两态继续有效）与 [Phase-12 设计稿](docs/design/specs/phase-12/00-unified-markdown-base.md)
    （目标架构、基座接口合同、模式职责、模块落位与删除清单、W0~W5 迁移、验收 A1~A12、风险）；
    同步 ADR INDEX、ADR-0013 横幅、roadmap 看板/风险簿/backlog。未改代码、未改运行行为。
- **Q-165 图片 / 徽标识别与圆角（2026-12-20 AI 自测通过；所有者验收通过并构建安装版）**：
  - 远程图片请求发送前对 URL 中的非 ASCII（emoji/中文）、空格与不安全字符做百分号编码（保留已有
    `%XX`），修复 shields.io emoji 徽章返回 HTTP 400；实测 cc-haha `README.en.md` 全部徽章与
    repostars 星图下载成功。
  - SVG 子集：颜色支持 `#RGB`/`#RGBA`/`#RRGGBB`/`#RRGGBBAA`、`rgb()`/`rgba()`（逗号或空白分隔、
    百分比、斜杠 alpha）与更多 CSS 命名色；未知 paint 沿用继承值而非整图失败（shields social 徽章
    `rgba(0,0,0,0)` 与 repostars 8 位 hex 颜色可渲染）；`<rect rx/ry>` 输出圆角矩形轮廓。
  - 图片圆角：预览 SVG/徽章与编辑页矢量图包裹 `rounded` + `overflow_hidden` 容器（`image_corner_radius`
    按 8z 且短边 20% 封顶，小徽章不被裁成胶囊）；位图与占位既有圆角不变；lightbox 保持不变。
  - HTML `<table>` 单元格内图片：`<td>` 里的 `<img>`/`<picture>`/`<a><img></a>` 不再降级为 alt 文本，
    单元格保存 `images` 与 `width` 属性并按图文上下顺序渲染；列宽支持 `<td width="%">` 百分比份额、
    `<th width="px">`/图片固定 px 作列宽下限（最小需求超宽时等比压到可用宽，不滚）；渲染抽到
    `preview/html/table.rs`（mod.rs 守 600 行）。实测 cc-haha README.md 功能预览 6 图、赞助商 logo、
    打赏二维码表格正常显示。
  - 滚动图片反复"加载中"修复：cpui 粗测 pass 的 `available_width` 是整窗宽（1400）而最终
    pass 是正文列宽（820/单元格内宽），同一图按两套 `max_px` 解码（100% 宽图曾被解成 2100px 宽、
    6.3MB/张），挤爆 16MiB 缓存触发淘汰瀑布、每次滚动重新解码。现解码宽度按正文列宽封顶
    （`stable_content_width`）并让表格图片按单元格内宽显式求值（`ImageOptions.available`、
    `img::render_image_in`、`render_html_image` 增 available 参数），两遍缓存 key 一致；cc-haha
    README 实测滚动前后缓存 miss 98→15（=唯一本地图片数）、无 trim/enforce 淘汰。
  - 测试：`aimio-update` URL 编码单测；`aimio-app` SVG 颜色/圆角矩形、HTML 表格单元格图片解析、
    `decode_width_is_stable_across_measure_and_final_passes` 单测；Harness
    `svg_image_canvas_is_clipped_to_rounded_corners`、`editor_vector_image_renders_in_rounded_overlay`、
    `html_table_cell_images_render_with_declared_widths`。
  - 验收与安装版（2026-12-20）：所有者验收通过；`cargo build --release -p aimio --locked`（3m40s）→
    `ISCC.exe installer\aimio-md.iss`（3.67s）→ `dist/aimio-md-0.1.0-setup.exe`（7,223,028 B；
    exe 版本资源 0.1.0，未升版）。
- **Phase-11 W5 收尾与验收（2026-12-19 自检；2026-12-20 所有者实机验收通过并构建安装版）**：
  - 全量门禁通过：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D
    warnings`、`cargo test --workspace --locked`（`aimio-app` lib 421 passed）、`cargo xtask selfcheck --perf
    --shots`（含 9 页标准自检图）、`scripts/check-size`、`scripts/check-secrets`。
  - 性能（release）：`wysiwyg_200k` open 150.8ms / steady p95 1.56ms / scroll p95 3.90ms / type p95 9.98ms
    （≤16.7ms PASS；相对 Phase-10 基线 1.41/2.55/9.23 略高 +0.15/+1.35/+0.75ms，独立复跑 1.56~2.33 /
    3.53~4.55 / 9.98~12.26ms，预算内但如实登记偏差）；`wysiwyg_code` 25.9 / 0.47 / 2.38 / 9.19ms PASS；
    `wysiwyg_1m` open 2260.1ms（≤4s）、滚动 p95 21.23ms（≤50ms）PASS，输入 p95 53.56ms 为 heavy 已知边界；
    `gallery` p95 1.9ms。
  - 亮暗截图：selfcheck 9 页亮色 + 另行生成 `tmp/shots/w5/{light,dark}/`（9 页暗色 + `wysiwyg.png` 与
    `w5-mini.md` 综合样张亮暗）；逐张自查 frontmatter 摘要、callout 卡片、代码卡 pill/复制/行号高亮、
    行内胶囊、宽表底部滚动条与亮暗 token 一致。
  - 无障碍与自绘控件语义：新增 `richtext/chrome_ui.rs`，为代码卡语言 pill、复制代码/已复制代码、callout 头、
    frontmatter 展开/折叠、行内公式/图片/引用图胶囊叠透明非聚焦 `Role::Button` + aria label + tooltip
    （动作与画布路径一致，移除 input.rs 重复命中分支）；公式浮层实时预览 canvas 增 `Role::Image` +
    `richtext-inline-math-preview`；i18n 增 `richtext-code-copied`、`richtext-frontmatter-expand/fold`、
    `richtext-inline-math-preview`。新增 Harness `tests_phase11_w5.rs`（self-drawn chrome 按钮角色/名称/点击
    动作、公式预览 Image 角色、浮层与下拉/斜杠 MenuItem、Esc 关闭）。`tests/code_block.rs` 4 题改用
    `common::wait_until` 等待后台解析，修复自检竞态 flake。阶段报告见 `docs/design/specs/phase-11/report.md`。
  - 验收与安装版（2026-12-20）：所有者实机验收通过；`cargo build --release -p aimio --locked`（2m00s）→
    `ISCC.exe installer\aimio-md.iss`（3.97s）→ `dist/aimio-md-0.1.0-setup.exe`（7,213,816 B；
    exe 版本资源 0.1.0，未升版）。
- **Phase-11 W4 剪贴板与复杂块 UI（2026-12-19，UI 层完成，AI 自测通过）**：
  - **剪贴板**：`input.rs` 复制/剪切改调模型 `aimio_richtext::selection_markdown`（marks/块前缀/整表 GFM/
    单元格 TSV），删除 `geometry.rs` 手写 `selected_markdown`/`object_markdown`；新增 `richtext/clipboard.rs`
    统一粘贴：`looks_structured_markdown` 命中先试 `paste_markdown`（列表/表格/代码等结构化块），失败或
    非结构化回退 `editor.paste` 原规则；`plain=true` 强制纯文本；源码框（公式/HTML/图片/frontmatter）内
    粘贴改走 `source_insert`（修右键粘贴与 IME 粘贴路径不一致）。IME pasted 与右键 Paste/Paste as plain
    text 均经该入口。
  - **行内公式就地浮层 / 图片与引用图面板**（新增 `richtext/inline_panels.rs`）：`MathEdit` 改为锚定对象
    胶囊的 `Ui::overlay(Place::At)` 卡片（`Place::Fill` 透明遮罩接外点取消）：TeX 输入（每帧 autofocus）+
    下方实时渲染预览（复用 `MathCache`，失败显示错误行）+ 应用/取消；点击公式胶囊或对象选区按 Enter 打开，
    Esc/外点取消，Enter/应用走 `set_inline_math` 一步撤销；浮层在 `input::handle_input` 之前渲染，避免当帧
    Enter 被新输入框误当提交。`ImageEdit` 扩 `ImageKind::{Image, ImageRef}`：图片三字段 url/alt/title，
    引用图 identifier/label/alt（导入 shorthand 的 label 等于 identifier 时预填为空，改标识即改引用）；
    点击胶囊或对象选区 Enter 打开，右键菜单 `EditImage` 同时匹配 `Image` 与 `ImageRef`，失败 toast 保持面板。
  - **代码块 chrome / callout / frontmatter**：`BlockLayout` 增 `chrome_pill`/`chrome_copy`/`chrome_fold`
    （相对卡片左上，布局算、绘制与命中共用）；`paint_code` 常显复制按钮（`Copy`/已复制 1.2s 切换 `Check` +
    成功底色，`copied_code: Option<(id, until_ms)>` 基于 `ui.elapsed` 过期重绘）；`input.rs` 按下先判 pill
    （打开语言面板预填当前语言）与复制按钮（`ui.copy_text` 代码文本），右键菜单补「复制代码」。新增
    `richtext/callout_panel.rs`：点击 callout 卡片头或右键「编辑提示块…」打开顶部条（应用层分段控件 5 类 +
    无、标题输入、应用/取消），应用/清除走 `set_callout_head` 一步撤销；普通引用右键「转为提示块 ▸ 类型」
    经 `menu_groups::callout_choices` 直接设置默认标题 callout。frontmatter 摘要行点击/箭头展开为
    `DisplayKind::Source(SourceKind::Frontmatter)` 源码框（可编辑 raw，卡片右上角折叠按钮收起），`display`
    收集接收 `expanded_frontmatter` 集合、`chrome.rs` 负责点击命中/切换/对象胶囊矩形与命中；模型
    `set_source_block` 拒绝空 frontmatter raw（保持原值），非法 YAML 原样保留不重新解析；`display` 的修订
    戳拆到新 `display_stamp.rs` 以守 600 行上限。
  - i18n：zh-CN/en-US 补 `richtext-code-copy-action`、`richtext-image-title-placeholder`、
    `richtext-image-ref-*`、`richtext-inline-math-error`、`richtext-callout-*`（5 类型名/无/标题/编辑/转换）。
  - 测试与门禁：新增 Harness `tests_phase11_w4.rs`（4 题：复制 Markdown、结构化 Markdown/TSV 粘贴/回退/
    纯文本/源码框粘贴；代码 pill/复制按钮/菜单；公式浮层点击与对象选区 Enter/Ctrl+A 应用/Esc/实时预览、
    图片与引用图三字段；callout 面板编辑/清除/引用转换/右键入口）+ `tests_phase11_w4_blocks.rs`（2 题：
    frontmatter 展开编辑/空 raw 拒绝/非法 YAML 保留/折叠；公式源码框粘贴）；`tests_w4` 图片面板断言改 3 输入。
    `cargo fmt --check`、`clippy --workspace --all-targets --locked -- -D warnings`、`test --workspace
    --locked`、`scripts/check-size`、`scripts/check-secrets` 通过；`selfcheck --perf --shots` 属 W5，本轮 not run。
    已知边界：代码块标题栏 copy/pill 为画布内自绘命中区（编辑器 canvas 统一 aria label，无独立按钮节点）；
    frontmatter 空 raw 删除被静默拒绝保持原值；公式浮层外点遮罩与 Esc 均取消（Esc 已 Harness 覆盖）。
- **Phase-11 W3 浮动工具栏、斜杠命令与表格修复（2026-12-19，UI 层完成，AI 自测通过）**：
  - 新增 `aimio-app/src/richtext/toolbar.rs`：选区浮动工具栏（Bold/Italic/Strikethrough/Highlight/
    InlineCode/Link + Convert ▾）挂在 canvas 后的 `Ui::overlay(Place::At)` 窗口坐标层，自绘非聚焦按钮
    （按下时请求焦点回 canvas，不抢编辑器焦点），选区首行居中并 clamp 正文列，上方空间不足翻到选区下方；
    格式激活态按选区内全部可见文本判定（含链接全在 link run）、tooltip + aria label；转换下拉复用
    `menu_groups::convert_choices` 经 `run_block_target` 同一命令分发；Esc 收起工具栏保留选区/焦点直到
    选区变化，源码框内选区不显示。
  - 新增 `aimio-app/src/richtext/slash.rs` + `popup.rs`：顶层 Paragraph/Heading 行首或空白后输入 `/`
    弹出斜杠菜单（17 项：正文/标题 1~6/无序/有序/任务/引用/提示块/代码块/公式块/表格/分隔线/图片，
    中英/拼音别名子串过滤）；`↑↓` 循环、`Enter/Tab` 确认、`Esc` 关闭、点击确认；无匹配显示
    「无匹配项」；确认以 `cleanup = [trigger, caret)` 调模型 `set_block_kind`/`insert_block` 单步
    Structure 一步撤销；菜单锚定 `/` 光标行，上下翻转/clamp 正文列，最大高度视口 60% 内部滚动保持
    选中可见；列表/引用/表格/代码块/源码框内不触发。`popup.rs` 为两者共用的 32px 行自绘弹层
    （aria `Role::MenuItem`，外部点击遮罩，不抢焦点）。
  - 表格修复：`boxes.rs`/`table_layout.rs`/`layout.rs` 增 `viewport_w`/`scrollable`/`offset_x` 与
    `RichEditorState.table_hscroll`（按表 id 存偏移并每帧 clamp/retain），`table_scroll.rs` 负责滚动条
    几何/绘制/拖动、横向滚轮与 Shift+滚轮（抵消外层页面滚动）、光标单元格最小可见对齐；`paint_table.rs`
    按视口裁剪网格/圆角/表头底色并绘制表底滚动条；`paint.rs` 拆出 `paint_inline.rs`，表格单元格按偏移
    绘制并对文本/选区/高亮/对象/光标手动画字形截断（cpui `Painter` 无公开裁剪 API）；`geometry.rs`
    命中/光标几何应用偏移并钳在视口内；`navigate.rs` 表格内 `↑↓` 按同列移动（Shift 扩选成跨格选区，
    表头再上/末行再下越界到相邻可编辑叶）；`input.rs` 接入滚动条拖动/滚轮/斜杠键盘拦截/表格自动滚动。
  - 单元格 `Shift+Enter` `<br>` 探针：导出/重导入往返一致、编辑页表格单元格折为 2 行且行高随内容增长；
    锁定阅读页预览将单元格 `<br>` 渲染为空格（"x z"）而非换行——登记为已知边界（预览管线本轮不改，
    编辑页单元格 `Shift+Enter` 保留）。
  - 测试与门禁：新增 Harness `tests_phase11_w3.rs`（4 题：浮条位置/翻转/按钮/点击不丢焦点/转换下拉/
    激活态像素/Esc/源码框隐藏；斜杠过滤/键盘/点击/清理一步撤销/空白与 Esc/滚动/上下文门控）+
    `tests_phase11_w3_table.rs`（4 题：宽表偏移 clamp/横向与 Shift 滚轮/滚动条拖动/命中与光标偏移/
    视口裁剪像素；同列方向键/跨格 Shift 选区/越界；方向键自动滚动表格；单元格 `<br>` 往返/编辑页布局/
    预览边界）；既有 `tests_w4` 在 Shift+Tab 选区后点击表头前补 Esc 收起浮条；`cargo fmt --check`/
    `clippy --workspace --all-targets --locked -D warnings`/`test --workspace --locked`、
    `scripts/check-size`、`scripts/check-secrets` 通过；`selfcheck --perf --shots` 属 W5，本轮 not run。
  - i18n 新增 zh-CN/en-US `richtext-slash-empty`；`aimio-app` 源文件均 ≤600 行。
- **Phase-11 W2 编辑页查找/替换（2026-12-19，UI 层完成，AI 自测通过）**：
  - 新增 `aimio-app/src/richtext/find.rs`：`FindEdit` 状态与按 `(query, editor.rev())` 重算缓存、按叶
    分组命中索引（绘制/定位只读）；`Ctrl+F`/`Ctrl+H` 在编辑页门控（与源码 `App.find` 独立互不污染），
    底部查找条复用 `editor/find_replace.rs` 抽出的 `render_find_bar` 外壳，查询框自动聚焦、Esc 关条并回焦
    编辑区；替换当前（独立撤销步，焦点定位到替换点之后的下一个命中）、全部替换（一步撤销）、中文替换、
    无命中/空查询 toast。
  - 命中高亮：`paint.rs` + `aimio_richtext::search::find` 可见文本叶范围叠加（全部命中淡琥珀
    `HIGHLIGHT_CURRENT.alpha(0.22)`、当前命中实色 `0xfab818`；不改 layout 缓存；跳过源码框/行内对象）；
    当前命中变化（查询/Enter/Shift+Enter/按钮/替换）滚动到命中可见（不改选区）；10,000 上限在计数处
    显示 `+` 与提示。
  - 复用与兼容：源码查找改为调用 `aimio_richtext::search::find_ranges`（单一算法真源），`FindState` 保持
    外观/计数/替换行为零回归；共享条补输入框聚焦时的 Esc 关闭、Shift+Enter 上一个、替换输入 Enter 替换
    当前；i18n 补 zh-CN/en-US 查找条提示键（`editor-replace-current`/`editor-replace-toggle`/
    `editor-search-close`/`editor-search-truncated`）。
  - 测试与门禁：`richtext/tests_phase11_find.rs` 4 题（门控/互不污染、可见叶/跳过对象与源码框/上限标记、
    高亮像素与跳转滚动、替换当前/全部一步撤销与中文替换/无命中 toast）；既有 `source_editor` 10 题与
    `editor/find_replace.rs` 单测通过。`cargo fmt`/`clippy`/`test --workspace --locked`、`scripts/check-size`、
    `scripts/check-secrets` 通过；`selfcheck --perf --shots` 属 W5，本轮 not run。
- **Phase-11 W1 结构编辑、块转换、pending 与链接面板（2026-12-19，UI 层完成，AI 自测通过）**：
  - `aimio-app/src/richtext/` 接入 `aimio-richtext` W0 规则：`input.rs` 把 Enter/Shift+Enter/Tab/
    Shift+Tab/Backspace 路由到 `flow`、输入成功检测 `rules`（空格/全角/Enter，两段撤销），拖选/方向键/
    失焦/Esc/锁/切布局/离开编辑页清除 pending marks；`command.rs` 增格式（空选区 pending）/块转换/
    插入/移除链接与失败 toast，`link_panel.rs` 升级三字段链接面板（非空选区预填文字 + URL/title、
    空选区新建、光标在链接内回显/编辑/移除、引用链接转内联、校验保持面板）；`menu.rs` + `menu_groups.rs`
    补右键「粘贴为纯文本」、「转换为/插入」可展开分组（按 4.2 可用性禁用）与链接内「编辑链接…/移除链接」；
    `input_source.rs` 拆出源码框输入；i18n 补 zh-CN/en-US 文案。
  - 快捷键：cpui `mod-alt-0..6` 在 Windows 即 Ctrl+Alt 与 AltGr 冲突，7 个块转换动作加入 DEFS 但默认
    留空（可录制），`keymap()` 修正配置 id→cpui 动作名映射（含既有下划线 id）；门控仅编辑页聚焦生效。
  - 测试与门禁：`tests_phase11.rs`（3 题）+ `tests_phase11_ui.rs`（3 题）+ `shortcuts_tests.rs` 单测；
    `cargo fmt/clippy/test --workspace --locked`、`scripts/check-size`、`scripts/check-secrets` 通过；
    `selfcheck --perf --shots` 为 W5 项，本轮 not run。
- **Phase-11 W0 模型规则与事务（2026-12-19，模型层完成，AI 自测通过）**：
  - `aimio-richtext` 新增 `flow`（Enter/Tab/Backspace 列表/引用/代码块/任务结构规则）、`convert`（顶层块
    转换矩阵、cleanup、插入表格/代码/公式/callout/分隔线/图片）、`rules`（半角/全角块级输入规则与两步
    撤销）、`search`（find/replace/replace_all，跳过对象/源码框、10,000 上限）、`clipboard`（选区
    Markdown 切片与表格 TSV/GFM）、`callout`；扩展 `paste`（结构化 Markdown/TSV 粘贴、邻块字节保留）、
    `edit`（跨叶格式、带 marks 插入、硬换行、完整链接命令、图片 title/引用图）、`source`（callout 头）、
    `history`（`pending_marks`、`revision` 与全部 Phase-11 façade）、`import`/`inline`（`<br>`↔`Break`
    与段首/段尾/相邻/独立段落 `<br>` 规范化往返）；大文件按目录拆分子模块以过 `check-size`。
  - 测试：新增 `tests/phase11_structure.rs`（20 题）、`phase11_search.rs`（6 题）、`phase11_paste.rs`
    （5 题）、`phase11_clipboard.rs`（5 题）；`tests/fuzz.rs` 扩到 21 类操作（结构规则/转换/插入/
    结构化粘贴/替换），每步校验不变量、语义往返与撤销重做精确一致。
  - 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
    `cargo test --workspace --locked`、`bash scripts/check-size`、`bash scripts/check-secrets` 通过；
    `cargo xtask selfcheck --perf --shots` 为 W5 项，本轮 not run。W0 未接线 `aimio-app`；设计稿
    `specs/phase-11/01-ui-interaction.md §9` 已回填实施记录。
- **Phase-10 W7 图片源码化与剩余块对齐（2026-12-19，所有者验收通过）**：
  - 独占图片块改为可编辑 Markdown 源码：`aimio-richtext` 新增 `BlockKind::Image { source }`（导入单图片段落
    为源块、导出原文、源字符串事务/撤销/空源拒绝，行内图片对象不变）；编辑页显示 fallback 源码框
    （`![alt](url)`）+ 下方 `md_image` 预览与 alt 题注；行内图片仍为胶囊（右键 alt/url 面板）。
  - 剩余块核对：行内 HTML `<kbd>/<sub>/<sup>` 在编辑页隐藏标签并按预览样式渲染（0.84em 键帽 500 字重+
    Popover 底/1px 边/圆角 4.5z，上下标 0.72em 基线偏移；标签在模型保留可往返）；Mermaid 失败预览补 `⚠`
    错误行（源码卡即源码框）；嵌套列表/引用/多段引用/callout 内列表与代码/表格内行内样式/脚注/分隔线
    经综合样本亮暗截图核对与预览一致。
  - 测试与门禁：`aimio-richtext` 新增 `tests/image_source.rs` 2 测；`richtext::tests_w5` 图片测试改为源码框
    编辑+预览断言；`tests_align.rs` 增 inline HTML 断言（5 测）；fmt/clippy/test/selfcheck --perf --shots/
    check-size/check-secrets 全绿（详见 `report.md`）。
  - 边界：行内其他 HTML/行内公式/图片仍原子胶囊；HTML 块为源码框+纯文本预览；宽表 >5 列无横向滚动裁切；
    图片无阴影；frontmatter 仅摘要行不展开；Math 失败仅源码卡。
- **Phase-10 W6 编辑页逐块排版对齐预览（2026-12-19，所有者验收通过）**：
  - 与预览自研渲染同口径：表格按内容量权重智能列宽（≤5 列铺满正文列、>5 列每列最小列宽）、同行等高
    垂直居中、圆角外框/表头整行底色/行间列间 1px 线；块外间距按 `block_spacing`（标题规格表、表格 22z、
    callout 16z/24z、图片 16z/18z、其余 block_gap、相邻取 max）；标题字重 400/粗体 700/表头 500；
    行内代码/高亮/删除线/链接色、行盒基线、字形背景与删除线位置对齐 `preview/inline_text`。
  - 折行复用 `preview::inline_text::wrap_styled`（UAX#14/全角标点挤压/行首禁则/字素拆分/制表位/Tab 去尾）；
    代码卡 36z 标题栏+语言 pill+行号列（源行数 ≥2）+高亮折行；源码框按 `render_fallback` 卡片规格 + 公式/
    Mermaid/HTML 预览区；callout 卡片（tone 底色/边框/图标/标题与正文间距）；普通引用竖线贯穿容器；
    列表层级圆点/编号/任务框与已完成任务删除线；脚注引用上标编号、定义标记+`↩` 回链；frontmatter 折叠摘要行。
  - 新增 `richtext/{display_meta,boxes,layout_code,paint_code,paint_table}.rs` 与 `tests_align.rs` 4 测
    （表格列宽/行高/间距、行内样式、callout/引用几何、脚注/frontmatter/分隔线）；`tests_w5` 列宽断言同步。
    门禁 fmt/clippy/test/selfcheck --perf --shots/check-size/check-secrets 全绿；200KB 编辑页稳态 p95 1.44ms、
    滚动 3.11ms、输入 9.83ms PASS；1MB 打开 2.31s、滚动 13.13ms heavy PASS（输入 56.5ms 仍记边界）。
  - 边界：行内 HTML（kbd/sub/sup）、行内公式/图片仍为原子胶囊；HTML 块为源码框+纯文本预览；宽表无横向滚动
    裁切；图片块无阴影；frontmatter 仅摘要行不展开。
- **Phase-10 W5 视觉精修、性能与验收（2026-12-19，自动化通过，待所有者实机验收）**：
  - 视觉：表格网格按行分组 `ys`（修 W4 扁平单元格纵向堆叠错位）+ 列对齐 `Line.x` 同步绘制/光标/命中/键盘
    左右移动 + `TableSpec`（内边距/最小行高/表头字重）；列表圆点层级与任务框对齐预览；代码卡 36z 标题栏+
    分割线；页首/页尾复用 `typo.page`（锁住↔解锁内容起点一致）；亮暗 `wysiwyg`/`preview` shot 自查。
  - 编辑页图片：独占段落图片复用 `preview/md_image` 解码/缓存；位图经内容层 `custom_area` +
    `App::paint` `pixels_scaled` 叠加（圆角裁剪/指针穿透；`paint_layer.rs` 统一转场/图片分发），SVG 画布内
    矢量，加载中/失败/远程占位卡 + alt 题注；行内图片仍胶囊（右键 alt/url 面板）；i18n 增
    `richtext-image-failed`/`richtext-image-remote`；无新依赖、不改 cpui。
  - 性能/降级：`examples/perf.rs` 增编辑页基准（200KB 标 `wysiwyg_200k`、1MB 标 `wysiwyg_1m`）；≥512KB
    降级（`layout_estimate.rs` 估算占位，视口 ± 一屏/光标块真实排版，滚入重排）；`xtask samples` 增 1MB
    `large.md`，`selfcheck --perf` 增 1MB 降级步骤。实测 release：200KB open 149.6ms、稳态 p95 1.16ms、
    滚动 2.24ms、输入 9.52ms（预算 16.7ms PASS）；1MB open 2.18s、稳态 7.41ms、滚动 14.64ms（heavy PASS）、
    输入 45.8ms（记边界）。
  - 无障碍：canvas `MultilineTextInput` role/label/value（value 用已同步投影；≥256KB 取 64KB 前缀摘要）；
    链接/语言/图片/公式面板 `text_input` 补 `aria_label`。
  - 测试/文档：新增 `richtext::tests_w5` 4 测（表格网格/对齐/列命中、图片位图帧缓冲像素+面板名称、1MB
    降级估算/滚入重排、canvas role/label）；阶段报告 `docs/design/specs/phase-10/report.md`（A1~A10 逐条
    证据与缺口）；设计稿 §6/§8/§11、roadmap、architecture/02 同步。
  - 未达/顺延（记 backlog）：编辑页查找/替换（A6）、列表续行/缩进/引用续段/块类型转换/空选区 pending
    marks（A5）、行内公式“光标进入”形态（现胶囊+右键 TeX 面板，A7 口径偏差）；1MB 打开/输入优化。
- **Phase-10 W4 表格、复杂块与图片（2026-12-19，通过）**：
  - `aimio-richtext`：新增 `table.rs`（行列增删/列对齐 `TableEdit`，表头与末列保护）与 `source.rs`
    （源码框替换、代码块语言、行内图片 alt/url、行内公式 TeX 编辑）；`validate_pos` 接受源码框位置；
    façade 扩对应 5 方法；新增 `tests/w4.rs` 5 测。
  - `crates/aimio-app/src/richtext/`：表格单元格直接编辑 + 网格绘制/等高布局 + Tab/Shift+Tab 与
    Enter 下行（末行插新行）+ 右键行列/对齐；代码块词法高亮与语言标题、右键语言面板；公式/HTML 源码框
    可编辑并保留画布内公式/Mermaid 矢量预览与 HTML 纯文本预览；行内公式/图片以胶囊显示并经右键面板编辑
    alt/url 与 TeX；硬换行对象正确分行；`layout_inline.rs`/`menu.rs`/`preview.rs` 拆分守 600 行；
    `panes.rs` 解锁编辑页显示目录层并按模型标题定位/跟踪。
  - 测试：`richtext::tests_w4` 6 测 Harness（表格/代码/Math·HTML 源码框/行内对象/图片公式面板/目录）；
    `cargo test --workspace` 全绿；fmt/clippy/test/selfcheck --shots/check-size/check-secrets 通过。
  - 边界/顺延：编辑页图片为 alt 胶囊（真实位图绘制未入画布，锁住阅读页仍用现有预览）；HTML 预览为同
    解析口径纯文本；表格对齐当前仅模型/导出（视觉左对齐）；编辑页目录跟随光标标题。
  - 设计稿 §11 回填 W4 记录；roadmap Phase-10 推进到 W5；crate README/architecture/02 同步。
- **Phase-10 W3 结构编辑与格式命令（2026-12-19，通过）**：
  - `aimio-richtext`：`split_block` 支持段落/标题段尾与空段落回车新建空段落、空文档建两个空段占位；
    新增 `paste`（单换行转硬换行 `Break`、空行分段、代码块保留换行、标题多行/嵌套多段拒绝）与
    `set_link`；`RichEditor::delete_backward/delete_forward` 顶层跨块合并/删除；`sync.rs` 支持顶层
    空段占位（不序列化、空 source 锚点、首次输入插入投影）与顶层插入/删除，列表编辑保留块后换行；
    `semantic_hash` 忽略空段；fuzz 扩到 12 类操作。
  - `crates/aimio-app/src/richtext/`：新增 `command.rs`（格式快捷键分流、链接 URL 面板、右键菜单
    撤销/重做/剪切/复制/粘贴/全选 + 五格式/链接，剪贴板开启菜单时读一次缓存）；任务框点击（`Marker::Task`
    带列表项 id，一步撤销）；粘贴走 `editor.paste`；拖选视口上下边缘自动滚动；快捷键新增
    `Italic`(Ctrl+I)/`Strikethrough`(Ctrl+Shift+D)/`Highlight`(Ctrl+Shift+H) 并补 i18n 文案。
  - 测试：`aimio-richtext` 新增 `tests/structure.rs` 6 测；`aimio-app` 新增 `richtext::tests_w3`
    8 测 Harness；`cargo test --workspace` 全绿（aimio-app 370 lib + 全部集成）；门禁全绿。
  - 边界/顺延：列表续行/缩进/退出、引用续段、块类型转换、空选区 pending marks、模型查找替换/全部替换
    仍顺延；空段仅编辑期占位（不写投影）；复杂块仍只读（W4）。
  - 设计稿 §11 回填 W3 记录；roadmap Phase-10 状态推进到 W4；crate README 更新；P-049（cpui 剪贴板
    只在菜单打开帧读取缓存，避免并行 Harness 堆损坏）、P-050（列表块 source 范围含块后换行）。
- **Phase-10 W2 锁/编辑两态与首屏编辑（2026-12-19，通过）**：
  - 顶栏布局三分段替换为锁按钮（Lock/Unlock + tooltip/aria/键盘）：默认锁住阅读页（可翻译、任务勾选
    只读）；点击解锁进入所见即所得编辑页；源码/分栏下显示 Unlock，点击回预览并锁住；「更多」菜单新增
    源码/分栏/阅读页或编辑页布局入口（当前项点亮 + 快捷键）。翻译互斥：翻译中禁解锁并提示；解锁编辑页
    禁用翻译按钮/菜单项/快捷键/重试并关闭译文视图，锁回恢复；切文档/清文档回锁住。
  - 新增 `crates/aimio-app/src/richtext/` 组（Phase-10 W2；登记 02-app-modules / AGENTS / crate 地图；
    根 `Cargo.toml` 与 `aimio-app` 接入 `aimio-richtext`）：正文列宽/边距复用阅读几何；自绘基础块
    （段落/标题/列表 bullet·编号·任务框/引用/callout 头/代码卡/分隔线；表格等复杂块只读源码文本）、
    行内 marks、选区/光标/IME 预编辑与 `ime_caret`；点击/拖选/双击选词/三击选块/方向键/Home/End、
    输入/退格删除/IME 提交独立撤销步/连续打字合并/撤销重做/复制剪切（单行粘贴经 IME pasted）、Enter
    代码换行或段中拆分、滚动跟随光标；编辑经 `RichEditor` 投影写回 `App.editor` 刷新 dirty，保存写盘、
    外部改写检测后重导入清历史。
  - 测试：`richtext::tests` 5 个 Harness 行为/几何测试；原任务勾选测试更新为锁住阅读页忽略点击；
    `cargo test -p aimio-app` 362 lib + 全部集成测试通过；离屏 shot 自查亮/暗编辑页与更多菜单（未入库）。
  - 设计稿 §3/§11 回填 W2 记录；roadmap Phase-10 推进到 W3 待实施；沉淀 P-048（单测 Harness 需装
    keymap、`app.message` 被 toast 每帧消费）。
- **Phase-10 W0 spike 通过（2026-12-19）**：
  - 新增零 UI 逻辑 crate `crates/aimio-richtext`（`model`/`import`/`export` 原型；仅依赖 `aimio-md`）：
    块树 + 扁平 `RichText`/`Marks` runs + `BlockId` + 行内 `U+FFFC` 对象；导入复用 `aimio-md` AST，
    未编辑顶层块原字节保留，编辑/拆分块规范化序列化经源区间补丁写回，其余字节不变。语料 16 组
    「导入→不编辑→导出」字节一致 + 逐块重导入语义一致 + 编辑/拆分/表格/CRLF/拒绝非法编辑共 10 测。
  - 新增 cpui 可编辑块原型 `crates/aimio-app/examples/wysiwyg_lab/`（不改 cpui、不引新依赖）：段落/
    标题/代码/表格 canvas 富文本折行、命中/光标/选区、跨块拖选+自动滚动、双击/三击、IME 预编辑+提交、
    滚动跟随；`--check` 10 项全过；200KB release 基准 200,060 bytes/1,670 blocks，首帧全量排版≈25ms，
    稳态滚动 p95 0.46ms、单字输入 p95 0.56ms（预算 16.7ms）。
  - 设计稿 §11 回填 W0 结论与模型微调（`InlineObject::ImageRef`）；同步 architecture/overview、
    02-app-modules、standards/01 crate 表、根 AGENTS 仓库地图、crate README；沉淀 P-047。
- **Phase-10 W1 模型/编解码/事务/撤销/不变量（2026-12-19，通过）**：
  - `crates/aimio-richtext` 补齐 W1：`text.rs`（`RichText` 编辑辅助）、`edit.rs`（纯函数
    `insert_text`/`delete_selection`/`split_block`/`toggle_format`/`toggle_task` + `EditPlan`/
    `SourcePatch`/`EditError`）、`mutation.rs`（选区删除/插入/剪枝/任务项降级）、`sync.rs`（顶层块
    diff → 源区间补丁 → `source` 投影与 `origin_hash` 同步）、`history.rs`（快照历史 `History`
    100 步/256MB + `RichEditor` façade，连续 Typing/Deleting 合并、IME 独立一步、undo/redo 同步恢复
    模型/投影/选区）、`invariants.rs`（`check_invariants`）。`PlacePath::{Text,Cell,Child}` +
    `DocSelection` + 位置导航；导入补 HTML 格式标签配对（`<strong>`/`<em>`/`<del>`/`<mark>` 等）与
    对象 marks 清洗、表格列归一化；序列化补字符引用空白（`&#32;`/`&#9;`）、栈式 marks wrapper 与
    边界不往返时自动 HTML 标签回退。
  - 测试：`tests/roundtrip.rs` 10 测、`tests/edit.rs` 14 测、`tests/fuzz.rs` 4 测（4 种子文档 × 90 步
    随机编辑；每步不变量 + 导出→重导入语义哈希一致 + 单步 undo→redo 与全部 undo→redo 精确还原）。
  - 快照历史实测（release，200,170 bytes/1,640 块）：≈0.99 ms/步、90 步历史 ≈34.9 MB，定稿整文档
    快照方案（不为块补丁逆操作加复杂度）。
  - 设计稿 §3/§4.1/§4.2/§4.3/§11 回填 W1 结论；roadmap Phase-10 状态推进到 W2 待实施；crate README
    更新。
- **所见即所得编辑器规划与设计定稿（2026-12-18，Phase-10）**：
  - 调研 [research/24](docs/design/research/24-wysiwyg-editor-references.md)（Winc / plinth / ArcMD 只读调研）、
    方案合同 [plans/phase-10-wysiwyg-editor.md](docs/design/plans/phase-10-wysiwyg-editor.md)、设计稿
    [specs/phase-10/00-wysiwyg-editor.md](docs/design/specs/phase-10/00-wysiwyg-editor.md)、
    [ADR-0013](docs/design/adr/ADR-0013-rich-document-model-wysiwyg.md)；尚未写实现代码。
  - 方向（所有者两轮 grilling 确认）：走 ArcMD 式富文档模型（新零 UI `aimio-richtext` + `aimio-app`
    新 `richtext/` 排版编辑层；Markdown 未改顶层块原字节保留、`App.editor` 留作文件投影），否决
    reveal（光标显源标记）；一把锁分阅读（默认锁住、可翻译）/编辑（解锁进所见即所得、禁翻译）两态，
    顶栏布局分段改锁按钮，源码/分栏移入更多菜单（Phase-9 源码编辑器保留）；首期核心正文块 + 代码/
    表格直接编辑，公式/Mermaid/HTML/frontmatter 切源码框保留预览；W0 先过往返保真与原型 spike 门。
  - 里程碑 W0 往返 spike → W1 模型与编解码 → W2 锁/两态与首屏编辑 → W3 结构/格式/查找 →
    W4 表格/复杂块 → W5 视觉/性能/验收。
  - 补充参考 quiet-md（Rust + GPUI，MIT，只学思路/不搬代码）：其零 GPUI 核心 `fdl_core` 为富文档模型 +
    Markdown 原字节保留写法；设计稿已对齐其扁平 `RichText`/`Runs`/`Marks` + U+FFFC 行内对象做法，
    并纳入随机编辑不变量 fuzz 测试思路（GPUI 渲染层不可搬，cpui 侧排版仍自研）。
- **cpui 官方优先对齐迁移（W2 + W3 部分，2026-12-18，Q-161，分支 `test/cpui-0.4-upgrade`，待验收）**：
  - 文件对话框对齐 Winc/plinth：`aimio-app` 仅在 Windows 目标新增 `rfd 0.15.4`（MIT，`default-features = false`；
    ADR-0012、standards/02 附录 A、THIRD-PARTY-NOTICES 已登记，Cargo.lock 新增 rfd 及平台锁定项），新增
    `shell/dialogs.rs`：UI 线程构造带 parent/本地化标题/Markdown 过滤器的 `rfd::FileDialog`，后台
    `std::thread` 弹窗 + `mpsc` + `ui.waker()` 回传结果，同一时刻只允许一个对话框；`workspace/document.rs`、
    `files/save.rs`、`translate/translate_export.rs`、`shell/shortcuts.rs`、`workspace/sidebar/tree.rs` 改走
    `app.dialogs`，`shell/prompts.rs::collect_results` 每帧收割并保持动作路由；`boot::offscreen` 启用 mock，
    测试经 `Offscreen::dialog_request` / `choose_file_dialog` 注入；新增 `shell/dialogs.rs` 已登记
    `docs/architecture/02-app-modules.md`。
  - 快照补丁从 20 文件收敛到 10 文件（+311/−32）：删除 `Slider::label`（改用 `.aria_label`）、
    `TextInput::focus_ring(false)`（设置页 8 处调用移除，恢复官方焦点环）、`DropdownMenu::width`（应用调用点
    用 fixed-width 子容器保持菜单宽度与样式）、`text.rs` / `tabs.rs` / `collapsible.rs` / `breadcrumb.rs` /
    `tree.rs` / `table.rs` 未用样式补丁、`platform/windows/file_dialog.rs` 的 `IFileDialog` 文件夹补丁
    （恢复上游含 `selected()` 修复的原样）以及 `cpui-icons` More 点补丁（应用已统一自绘）。
  - 保留并待所有者取舍的 10 文件补丁：RichText 逐 run 样式（3 文件）、Button 覆写与图标档、Menu/Sidebar/
    Segmented 视觉、小图标笔画上限、`Style::item`、`open_context_menu_at`；详情与上游候选见
    `third_party/cpui/AIMIO-MD-SNAPSHOT.md`。
  - 验收（2026-12-18）：所有者实机走查通过（“没发现有什么太大的变化”）；按规则重建安装版
    `dist/aimio-md-0.1.0-setup.exe`（6,859,353 字节，0.1.0 未升）；未推送、未合并 main。
- **Q-161 继续自研收敛（2026-12-18 追加，方向：cpui 作 UI 核心，非常规/难定制控件应用层自研）**：
  - 设置页左导航不再用官方 `ui.sidebar_item`：新增 `ui/components.rs::settings_nav_row`（canvas + Painter
    自绘、复用侧栏导航 token；`.focusable().keys(&[Enter, Space])` + `Role::Link` + `aria_label` +
    焦点环 + `my(1)` 行高 28）；`settings/mod.rs` 的 8 项导航改调它；删除快照 `ui/sidebar.rs` 补丁
    （恢复上游原样）。新增 `sidebar_standard::settings_nav_rows_activate_by_keyboard` 键盘激活测试，
    原像素标准测试通过。
  - **P1（NavRow 统一 + 应用层 Segmented，2026-12-18，分支 `test/cpui-0.4-upgrade`）**：
    - `ui/components.rs::nav_action_row` 与 `settings_nav_row` 合并为 `nav_row(ui, icon, label, selected)`，
      覆盖设置页左导航 8 项、设置页返回 `back_entry` 与文档侧栏底部设置入口 `render_footer`；统一 `Role::Link`、
      `aria_label`、Enter/Space/点击与焦点环；`sidebar_standard`、`display_filter`、`layout` 的查找改用 `Role::Link`，
      几何断言保持整行 28 高（设置页 252 宽、主侧栏内容 251 宽）。
    - 新增应用层 `crates/aimio-app/src/ui/segmented.rs`：自绘 track + items（token 取 `SEGMENT_INSET`、字号/圆角/间距），
      支持点击、左右/Home/End 移动并跳过禁用项、Tab 只停在选中项、Enter/Space 选中、aria `RadioGroup`/`RadioButton`
      与 `aria_label`、icon-only/tooltip、`w_fill` 等分；替换全部 10 处 `ui.segmented`（顶栏布局、设置主题/侧栏布局/
      默认布局/正文宽度/代理模式/默认译文视图/并发/翻译引擎、更多菜单正文宽度）；各设置项与顶栏布局组均补 `aria_label`。
    - `third_party/cpui/.../ui/segmented.rs` 恢复上游 0.4.0 原样；快照补丁 **9 → 8 文件（+299/−26）**，
      `ui/sidebar.rs` 保持上游原样。新增 `ui::segmented` 两条 Harness 单测（role/键盘/禁用跳过/点击）；
      fmt/clippy/test/selfcheck --shots/check-size/check-secrets 通过，9 张离屏图已重出。未推送、未合并 main、未升级版本。
  - **P2（按钮与图标，2026-12-18，分支 `test/cpui-0.4-upgrade`，待所有者验收）**：
    - 常规文字按钮改回官方 `ui.button(...)` 默认外观（接受官方 hover/文字色/图标默认）；`preview/code.rs`
      的 6 个 Button 覆写调用（`text_color`/`fills`/`corner_radius`/`pad_x`/`control_height`/`font_size`）移除。
    - 新增 `crates/aimio-app/src/ui/icons.rs`：`icons::paint` 基于 `cpui_icons::IconName::shapes()` +
      `placement()` 构造单条 Path 用 `Painter::stroke_path` 圆头圆角描边（物理像素对齐、≤20px 笔画封顶 1.25）；
      `icons::icon` 占位控件替换应用全部 21 处 `ui.icon`；`nav_row`/`segmented`/侧栏树行/首页行内自绘图标同步切换。
      W0 对照：16px 下与补丁版官方图标仅 4~7 像素（抗锯齿/交点）差异。
    - 新增 `crates/aimio-app/src/ui/buttons.rs`：自研 canvas 按钮族 `icon_button`（24×24）/ `toolbar_button`
      （32×32，含 More 三点）/ `sidebar_toggle_button`（32×32）/ `pill_button`（代码块标题栏胶囊，自绘底色/
      图标/文字）；统一 `Role::Button`、tooltip 作 aria 名称与提示、Tab 聚焦、Enter/Space 激活、焦点环、
      圆形 hover/pressed 气泡；`ui/components.rs` 保留原入口 re-export。
    - `third_party/cpui/.../ui/button.rs`、`ui/icon.rs` 恢复上游 0.4.0 原样：快照补丁 **8 → 6 文件（+200/−10）**；
      官方控件内部图标回到官方默认线宽（18px 外框 1.5，菜单待 P3 自研回 1.25）。
    - 测试：`ui::icons` 3 条 + `ui::buttons` 1 条 Harness 单测；全量测试/selfcheck --shots（9 图）通过；
      另出代码块胶囊 hover 与顶栏 More hover 图目测（`tmp/shots/code-pill*.png`、`topbar-hover.png`）。
    - 伴随修复：源码编辑器光标/IME 绘制与闪烁（`paint_caret` 改以 `Painter::ime()` 聚焦为准，闪烁重绘移到
      `handle_input` 之后；新增 `focused_editor_draws_and_blinks_the_caret` 像素回归；提交 `95393fc`）。
  - **P3（应用层菜单系统，2026-12-18，分支 `test/cpui-0.4-upgrade`，待所有者验收）**：
    - 新增 `crates/aimio-app/src/ui/menu_system.rs`（`MenuSystem` 挂 `App::menu`，同一时刻只开一个菜单；
      `MenuBuilder`/`Item` 声明条目与自定义段；`dropdown`/`context`/`MenuSystem::open_at`；面板用公开 `Ui::overlay`
      + `Place` 定位 + 全屏透明遮罩接外部点击；Esc/外部点击关闭并归还焦点）与 `ui/menu_row.rs`（自绘菜单行：
      18px 图标盒、`icons::paint` 1.25 笔画、`nav_fill` 高亮、快捷键/勾选/危险/禁用），测试在
      `ui/menu_system_tests.rs`（指针选中、禁用不触发、Home/End/Enter、Esc、外部点击不穿透、焦点归还、`Role::Menu`）。
    - 全量迁移至自研菜单：顶栏「更多」（自定义页宽分段 + 216 固定宽）、顶栏宫格/新建菜单、侧栏行右键菜单、宫格卡片
      右键/「⋯」菜单（`open_at`）、编辑器右键菜单、设置服务商菜单、`icon_select`/`provider_select` 下拉；删除
      `workspace/sidebar_row.rs`；应用层不再调用官方 `menu_item`/`dropdown_menu`/`context_menu`/`menu_separator`/
      `close_popover`/`open_context_menu_at`。
    - `third_party/cpui/.../ui/menu.rs`、`style.rs`、`ui/popup.rs` 恢复上游 0.4.0 原样：快照补丁 **6 → 3 文件
      （+141/−4）**（只剩 P4 待删的 `rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs`）；菜单图标回到 1.25 笔画。
    - 验收：fmt/clippy/test --workspace（单测 328）/selfcheck --shots（9 图）/check-size/check-secrets 通过；另出
      `tmp/shots/more-menu.png` 目测面板/分段头部正常。未推送、未合并 main、未升版本。
    - 已知 flake：`translation_refills_translated_text` 偶发 5s 超时（本轮一次失败后单跑通过）。
  - **P4（自研行内富文本，2026-12-18，分支 `test/cpui-0.4-upgrade`，待所有者验收）**：
    - 新增 `crates/aimio-app/src/preview/inline_text/`：`mod.rs`（`InlineUi`/`InlineRun` 构建器、`InlineParagraph` 放置；
      `w_fill`/`w`/`line_height`/`text_size`/`text_color`/`text_align`/`truncate`/`selectable`/`clicked_key`）、
      `layout.rs`（run 样式解析、片段/链接几何、`hit` 字节映射、双向行 clusters 重排）、`wrap.rs`（`icu_segmenter`
      UAX#14 折行 + 全角标点夹挤 + 行首禁则 + 字素拆分 + 硬换行 + 截断省略号，与 cpui 同口径）、`paint.rs`（背景/边框/
      选区/字形/删除线/省略号/链接悬停下划线）、`state.rs`（全局单例选区：拖选/双击选词/三击或 Ctrl+A 全选/Ctrl+C 复制）、
      `tests.rs`（9 条单元 + Harness 测试：中英折行不超宽、CJK 禁则、截断省略号、上下标偏移、命中映射、双向混合行、
      链接点击/Tab+Enter/Space、拖选+复制、双击/全选+剪贴板）。
    - 替换 5 文件 9 处 `ui.rich_text`（`md_view.rs` 2、`table.rs` 1、`html/mod.rs` 4、`code.rs` 1、`footnote.rs` 1）；
      `md_inline.rs`/`html::inline_runs`/`html::push_piece`/`code::push_line_runs` 改用 `InlineUi`/`InlineRun`；
      `aimio-app` 直接依赖 `icu_segmenter` 2（`compiled_data`）与 `unicode-segmentation` 1（与 cpui 同版本同特性，
      Cargo.lock 无新增包；登记 `standards/02` 附录 A）。
    - `third_party/cpui/.../rich.rs`、`ui/rich_text.rs`、`ui/rich_text/tests.rs` 恢复上游 0.4.0 原样：快照补丁
      **3 → 0 源码文件**（与上游 0.4.0 一致，后续升级 = 替换快照 + 跑门禁）。
    - 验收：fmt/clippy --workspace/test --workspace/selfcheck --shots/check-size/check-secrets 通过；
      `document`/`preview` 图目测：kbd 边框圆角、行内 code 胶囊、H₂O 下标、x² 上标、链接与表格正常（旧图对照显示
      旧补丁版未正确呈现上标与 kbd 边框）；`gallery` 图因 `xtask samples` 重写样本顺序而变化，新图缩略卡正常。
    - 已知边界：双向混合行用段落基础字体 clusters 近似跨字体宽度；跨行链接仅首片段可键盘聚焦；链接中键未启用。
  - **P5（编辑器共享编辑命令与右键菜单，2026-12-18，分支 `test/cpui-0.4-upgrade`，待所有者验收）**：
    - 新增 `crates/aimio-app/src/editor/commands.rs`：`EditorCommand`（Cut/Copy/Paste/SelectAll/Undo/Redo/Bold/Code/
      Link/Translate）集中 `available` 门控（运行中/只读、选区、撤销/重做栈、翻译 inflight）与 `App::run_editor_command`
      执行（`ui.copy_text`/`ui.clipboard_text()`/IME 粘贴文本、`editor_replace`、选区恢复、dirty、翻译后台任务）；
      `EditorState::can_undo/can_redo`；键盘 `Key::Undo/Redo/Copy/Cut/SelectAll`、IME 粘贴与右键菜单共用这一实现；
      全局快捷键包装保留聚焦门控并委托共享底层。
    - 编辑器右键菜单补全：撤销/重做、剪切/复制/粘贴/全选、加粗/行内代码/插入链接、翻译选区；菜单项由 `available`
      驱动禁用态；去掉 P3 过渡的 `source_editor.focused = true`（菜单关闭由菜单系统归还焦点）；新增 i18n 文案
      `menu-undo`/`menu-redo`/`menu-cut`/`menu-copy`/`menu-paste`（zh-CN + en-US）。
    - 修复：编辑器鼠标按下开始选区改为要求 `canvas.pressed()`（画布自身命中），否则点击覆盖画布上的菜单项会把选区
      折叠成光标。
    - 测试：`editor::commands` 3 条单测（可用性/只读/运行中、包裹与选区恢复、粘贴换行）；新增 `tests/editor_menu.rs`
      3 条 Harness 测试（菜单条目/禁用态/复制/剪切/撤销/重做/全选/焦点归还、菜单加粗/代码/链接、键盘 Ctrl+C/X/Z/Y
      同路径）；全量测试、selfcheck --shots、check-size/check-secrets 通过。离屏 Harness 的 `ui.clipboard_text()` 读系统
      剪贴板，菜单粘贴的跨帧读取不做 Harness 断言（`paste_text` 单测；剪贴板输出由 Copy/Cut 覆盖）。
- **cpui 官方优先对齐调研与 Q-161 设计（2026-12-18，无应用行为改动）**：
  - 更正“模型配置面板受 cpui 512 限制”的旧结论：当时只核对了 `Ui::dialog`；官方 0.4.0 另有可设尺寸的
    `Sheet` / `Drawer` / `FloatingPanel` / overlay / 自定义组件；Winc 设置独立窗口默认 800×560（最小 660×480），
    plinth 设置居中卡片 720×520（可改独立窗口，最小 620×410），均自绘布局且配置子页在卡片内切换。
  - 文件对话框对齐 Winc/plinth：两者均应用层直调 `rfd`（Windows `IFileOpenDialog/IFileSaveDialog` COM，
    含选文件夹），不走 cpui 内置 `FileDialog`；方案改应用层 `rfd` + 测试缝，删除 cpui `IFileDialog` 补丁。
  - 本地补丁按 A（官方已有用错）/B（官方机制可做，改应用代码）/C（官方真缺）重新归因；Q-161 分 W1~W5：
    模型面板 `Sheet` 960 两栏 → `rfd` → 官方用法替换与删未用样式补丁 → 应用自定义组件 → 保留最小 C 类并提上游。
  - 文档：[research/22](docs/design/research/22-cpui-official-alignment.md)、
    [Q-161 方案](docs/design/plans/q-161-cpui-official-alignment.md)；`settings-models.md` §5 已加更正注。
  - 所有者裁决（2026-12-18）：模型配置/添加模型商面板已精修、**暂不重构替换**（方案留档顺延，后期需要再单独立项）；
    这两个案例只作“限制不一定是框架的”方法示例。W2~W5（`rfd` 文件对话框等）保留为待指定候选，不自动开工。
  - 所有者立规（2026-12-18）：每轮实现功能前先精读相关官方文档、研究透彻再动手；每轮设计前还要主动查
    Winc / plinth 同类实现（先例与样板，不等所有者提醒；Winc GPL 只读思路禁抄代码，plinth Apache 可参考保留声明）；
    已写入根 `AGENTS.md`、`crates/aimio-app/AGENTS.md`、CONTEXT 与 P-043，官方文档索引链接加入根 AGENTS 文档索引。
- **cpui 0.4.0 升级验证（2026-12-18，Q-160，分支 `test/cpui-0.4-upgrade`，待所有者验收）**：
  - crates.io `cpui` 四件套发布 0.4.0（2026-12-17T15:40:11Z）；直接切 crates.io 0.4.0 仍有 22 个编译错误
    （缺本仓 `focus_ring(false)` / `open_context_menu_at` / `DropdownMenu::width` / 行内 run 样式等本地补丁）。
  - 以 0.4.0 为基线合并本地 9 个未推送提交与未提交补丁（共 20 文件，+435/−99），按 ADR-0007 固定快照到
    `third_party/cpui/`（四个 crate；来源/补丁清单见 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`）；
    `Cargo.toml` 切 `third_party/cpui` 并 `exclude` 该目录；`THIRD-PARTY-NOTICES.md` 与 standards/02 附录 A 已登记。
  - 升级收益：中文标点避头尾/可忽略字符/IME 候选窗与焦点修复；Windows 不变帧跳过、局部重绘合并、空闲缓冲释放；
    新增 `description_list`、`profile_frames`、`inspect_focus`、`track_pointer`、滑杆/开关热区等候选能力。
  - 验证：`cargo fmt --all -- --check`、`clippy --workspace --all-targets --locked -- -D warnings`、
    `cargo test --workspace --locked`、`cargo xtask selfcheck --shots`（含 check-size/check-secrets 与 9 张离屏图）
    全部通过；9 张离屏图目测无明显回归。已知既有 flake `translation_refills_translated_text` 首轮超时、复跑通过。
    cpui 快照内 `cpui` 单测 184/185 通过（剪贴板测试受本机 `OpenClipboard` 占用失败，模块未改动）；
    `cpui-render` 单测因快照未复制上游 `assets/fonts` 未跑。未升版本、未构建安装版、未合并 main。
    详见 [research/21](docs/design/research/21-cpui-0.4-upgrade-evaluation.md)。
- **模型目录懒加载 + 宫格缩略图按目录按需加载（2026-12-18，Q-158，已所有者实机验收）**：
  - 所有者实机验收通过（内存占用已减少很多）；验收后按规则重建安装版 `dist/aimio-md-0.1.0-setup.exe`（6,685,452 字节，0.1.0 未升）。
  - 模型目录：启动不再读 `models-dev.json`（原常驻约 9 MB / 解析峰值约 31 MB）；进入设置→模型页才在
    后台读本地缓存，切到其它设置分区或离开设置页即释放；离屏自检不读真实用户缓存。
  - 缩略图只属当前激活宫格目录：进入目录首帧先显示固定矢量骨架占位，后台按「当前目录根文档（当前排序）
    → 文件夹卡前纸」顺序解析（单篇 64 KiB 前缀，≤128 篇/12 MiB 预算），就绪后 180ms 交叉淡入
    （`reduce_motion` 直接显示）；不再预取其它目录/工作区；切目录或离开宫格立即清空文档缓存与
    CodeSession/Math/Mermaid/Remote/ImageCache 并取消在途任务；删除旧的 TTL/续命/递归工作区预取逻辑。
  - 文件夹卡纸源：只取该文件夹**直接子项当前排序第一份 `.md`** 作为唯一前纸（不再递归、不按 mtime 另排），
    叠层数 = 直接 `.md` 数（≤3）；第二/三层为纯装饰白卡/假横线（草图种子=卡片路径哈希），删除
    `folder_docs`/递归 walk 缓存。
  - 转场离屏快照 target 转场后空闲 2 s 释放（约 3.9 MB 主区像素 + 离屏 FontSystem/字形缓存），连续导航
    期间仍复用。
  - 内存压力测试工具 `examples/mem_probe.rs`（离屏 Harness，按场景独立子进程测私有提交/工作集）：
    release 实测空页 6.93 MB、Aimio-MD 根目录宫格 14.89 MB（较优化前同款离屏对照 36.0–36.8 MB 约 −21 MB），
    10 次进出子目录累积 0.66 MB（限值 2.5，PASS）；`cargo xtask selfcheck --shots --perf` 全通过
    （宫格 p95 12.5 ms < 16.7）。详见 [Q-158 方案](docs/design/plans/q-158-gallery-thumb-on-demand.md) §6。
- **自研源码编辑器（2026-12-18，Phase-9，已所有者实机验收）**：
  - 所有者实机验收通过；验收后按规则重建安装版 `dist/aimio-md-0.1.0-setup.exe`（6,685,585 字节，0.1.0，
    默认不升版本号；`cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss`）。
  - 文档源码页由 cpui `textarea` 换成 `aimio-app/src/editor/` 内自研轻量 Markdown 源码编辑器（基于
    cpui 公开 `canvas`/`Painter`/IME/`ui.scroll` API，不改 cpui、不新依赖、无配置字段）：行号（逻辑行、
    续行留空）→ 等宽栅格 + 页边距 + 滚动条贴 pane 边 + 当前行淡底/行号加深。
  - Markdown 语法着色：复用现有词法器（`preview::highlight` 新增逐行 `highlight_line`），含围栏内
    嵌套语言高亮；颜色走 `document_theme` 的 `SyntaxColors::of` 亮暗随主题；按行哈希头尾对齐增量
    重算，>512KiB 文档关闭着色降级。
  - 编辑：默认软折行；Tab/Shift+Tab 4 空格缩进/反缩进（多行选区整体、选区保持、只读不拦截焦点）；
    自研撤销/重做（连续打字与退格合并、粘贴/命令独立步、全部替换与缩进一组一步、上限 100 步、切文档
    清空）；选区命令/选区翻译/右键菜单四项改接自有选区与模型；查找匹配（全部淡底 + 当前实色）改由
    编辑器绘制，全部替换一步撤销；输入的 dirty 统一按 `editor != saved_text` 刷新，返回真源仍
    `App.editor`；中文输入法、剪贴板、双击选词/拖拽选区、滚轮/滚动条/分栏同步保持。
  - 离线自检：新增纯源码离屏页 `editor`（亮暗冒烟 + selfcheck 截图）；`tests/editor_proto.rs` 6 条
    cpui API 原型验证、`tests/source_editor.rs` 6 条行为测试 + 模型 13 / 排版 7 / 着色 6 / 视图几何 1
    单测；`cargo xtask selfcheck --shots` 与 `--perf` 全通过；性能实测（release）：205KB 输入 p95
    3.08ms / 滚动 0.54ms，1.27MB 输入 p95 9.54ms / 滚动 0.60ms（<16.7ms 预算）。
  - 文档：设计稿 [specs/phase-9/00](docs/design/specs/phase-9/00-source-editor.md) 含 W0 结论与实施
    记录；[阶段报告](docs/design/specs/phase-9/report.md)；[ADR-0011](docs/design/adr/ADR-0011-self-built-source-editor.md)；
    `architecture/02-app-modules.md` 同步；pitfalls P-038/P-039。
- **源码编辑器规划与设计定稿（2026-12-18，Phase-9）**：
  - 方案合同 [plans/phase-9-source-editor.md](docs/design/plans/phase-9-source-editor.md)、设计稿
    [specs/phase-9/00-source-editor.md](docs/design/specs/phase-9/00-source-editor.md)、
    [ADR-0011](docs/design/adr/ADR-0011-self-built-source-editor.md)；尚未写实现代码。
  - 方向（所有者 grilling 两轮确认）：文档源码页 cpui `textarea` 替换为 `aimio-app` 内自研轻量
    Markdown 源码编辑器（cpui 公开 `canvas`/`Painter`/IME API，不改 cpui、不新依赖）；行号 +
    Markdown 语法着色（复用现有词法器，代码块嵌套语言高亮）+ 滚动条贴页边 + 当前行/行号高亮 +
    Tab/Shift+Tab 4 空格缩进；默认软折行（行号只标逻辑行）；`String` + 行索引模型，≤200KB 流畅、
    1MB+ 降级；查找替换/选区命令/选区翻译/只读冻结/保存/分栏同步全部保持；列表续行、自动配对、
    查找增强、软折行开关顺延 backlog。
  - 里程碑 W0 原型（验证 cpui 公开 API 缺口）→ W1 模型/排版/着色 → W2 视图接线 → W3 视觉精修 →
    W4 性能与验收。
- **设置「显示」分区与按功能类的显示格式筛选（2026-12-18，Q-156，已所有者实机验收）**：
  - 所有者实机验收通过；验收后主动构建安装版 `dist/aimio-md-0.1.0-setup.exe`（0.1.0，默认不升版本号；
    `cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss`）。
  - 备注：格式只有一个时直接勾选可接受，未来多格式后应改为按钮 + 弹窗面板
    按「文档类 / 图片类 / 代码类」三类列表勾选（已记 backlog，Q-156 方案 §6）。
  - 设置页新增独立「显示」分区（导航置于外观之后，图标 `Eye`），按功能类分卡片；本轮「资料库」卡：
    多选 `.md 文档（含 .markdown）`（默认勾选，选项来自 `ContentFormat::AVAILABLE`），下方说明目录规则与
    新建/当前目录例外；全不选时卡内提示。
  - 配置新增 `display.library.formats`（`aimio-config::{ContentFormat, SectionDisplay, DisplaySettings}`）：
    缺字段默认 `[md]`、未知格式逐项跳过、空数组保持全不选、非数组回默认，**不升 `FORMAT_VERSION`**。
  - 显示过滤统一作用于资料库文件树与宫格（含文件夹卡项数/纸源、快照、缩略预取）：文件只留所选格式，
    目录递归剪枝，不含匹配文档的目录隐藏；本次会话新建目录与当前目录（含祖先链）例外；全不选时
    侧栏与宫格显示引导并可一键进设置「显示」分区（已打开文档不受影响）。可见树缓存在扫描落地、
    设置变更、新建目录、当前定位变化时重算；设置变更同时提升 `scan_epoch` 重建宫格卡/纸源/预取缓存。
  - 未来格式开放后加入 `ContentFormat::AVAILABLE` 即自动出现选项；未来分组各加同款卡片；只读/读写
    选择与权限门禁按裁决留到知识库阶段（方案 §6）。
  - 测试：config 默认/宽容/往返；`workspace::filter` 纯函数与可见树例外；行为测试覆盖设置勾选、
    树/宫格过滤、空态引导往返；`smoke_pages` 新增 `settings/display`、`settings/display+formats-empty`、
    `gallery+formats-empty`；亮暗 shot 自查。方案 [Q-156](docs/design/plans/q-156-section-display-filter.md)。
- **首个可安装版本、`.md` 文件关联与外部打开语义（2026-12-18，Q-155，已所有者实机验收）**：
  - 所有者实机验收：安装、`.md` 关联、外部打开收起侧栏全部通过。
  - 图标用 `briefs/aimio-logo-ink.svg` 的图标图形（去掉下方 `Aimio` 英文）生成
    `crates/aimio-app/assets/brand/aimio-md.{svg,png,ico}`；exe 资源嵌入 `.ico`，cpui 设置
    `Options::icon` 与 `Options::app_id("Aimio-MD")`（参考 cpui 分发文档）。
  - Inno Setup 6 安装脚本 `installer/aimio-md.iss`（附中文语言文件）：安装到
    `{autopf}\Aimio-MD`，开始菜单 + 可选桌面快捷方式，附带许可声明；注册 `.md` ProgID /
    `OpenWithProgids` / `Applications\aimio-md.exe` / `Capabilities`，卸载清理；
    `ChangesAssociations=yes` 刷新资源管理器，不静默抢占系统默认。
  - 外部单文档打开（双击 / 文件关联 / 命令行 / 已运行实例命名管道转交）才按设置收起侧栏且
    不加入资料库（只记 `recent`）；单实例新增命名管道把第二实例的路径交给已运行实例。
- **内存占用优化：图片按显示尺寸解码与缓存释放（2026-12-17，Q-154，已所有者实机验收）**：
  - 所有者实机验收：目测内存减半以上、卡顿基本消失（同 `cpui上游` 场景）。
  - 根因（[research/19](docs/design/research/19-memory-image-audit-2026-12-17.md)）：130 MB 主要来自
    原始分辨率 RGBA 常驻缓存（cpui README 两张 2080×3000 PNG = 49.9 MB/份，正文与缩略图两套 `ImageCache`
    各一份 ≈100 MB），本地图片还在 UI 线程同步解码（宫格首帧 +223 ms），并非矢量缩略图（仅 +2.4 MB）。
  - 本地位图改为后台线程按显示尺寸解码（面积均值缩小、保留原图尺寸供布局/lightbox；8M 像素兜底，
    并发上限 2），未就绪先显示加载占位，完成 `waker` 唤醒；`ImageCache` 按 `(来源, 目标像素宽)` 分键、
    预算 16 MiB/16 条（单张超限独占一条）；GIF 帧按同比例缩；远程图预算 64→16 MiB 并按显示尺寸解码。
  - lightbox 打开缩小图时后台补解码长边 ≤2560 高清（关闭即释放）；SVG 矢量链路与宫格矢量缩略图不变。
  - 实测离屏探针（同 `cpui上游`）：宫格根 76→34 MB、README 预览 71→25 MB、
    宫格带图 66→23 MB；宫格带图首帧 373→151 ms（与纯文本持平）。新增解码缩放 / 缓存键与预算 /
    GIF 缩放测试；见 [Q-154 方案](docs/design/plans/q-154-image-memory.md)。
- **每包 README 补齐收口（2026-12-17，Q-153 治理小件）**：补 `crates/aimio-app/README.md`
  （crate 说明书：用途 / 用法 / 领域分区 / 依赖边界，与 AGENTS.md 的协作纪律互补）与顶层
  `aimio-md/README.md`（入口薄壳说明：薄壳职责、build.rs 版本资源、构建命令）；
  backlog「每包 README 补齐」条目完成移出。
- **Mermaid 流程图连线正交圆角化（2026-12-17，Q-151，已所有者实机验收）**：
  - 公共绘制层新增 `DrawItem::Polyline`（圆角折线 + 虚线样式，`paint.rs` 用二次曲线倒圆角、
    `layout.rs` 纳入包围盒/平移）；`DiagramSpec` 新增 `edge_corner_radius`（8）、
    `flow_rank_gap_v/h`（46/52），均随字号与缩略缩放。
  - 原 `mermaid/flow.rs` 拆为 `mermaid/flow/`（`mod.rs` 入口组装、`graph.rs` 图模型/分层/通道、
    `graph_algo.rs` 回边/rank/barycenter/PAV/多级虚节点拉直/子图框打包让位、`node.rs` 节点形状、
    `route.rs` 端口与路由）：DFS 标回边 + DAG 最长路径 rank、跨层虚节点与标签 dummy、barycenter
    层序、层间距预留标签/子图标题、PAV 交叉轴定位、子图框与跨层非成员分离；按形状边界分配分散
    端口；六类正交圆角路径（直连/相邻层两折/多级过虚节点/回边外侧走廊/自环方括号回环/平行边
    按标签宽度错开 bow），标签落在选定线段锚点带页面底色，箭头沿首末段方向，Solid/Dotted/Thick/
    Hidden 与全部线头保留。
  - 测试：`flow/tests.rs` + `flow/route_tests.rs` 共 11 条几何/属性测试（正交性与圆角/箭头方向、
    四方向、形状端口边界、长边避让、回边走廊、自环、平行标签不重叠、线型线头、子图让位、
    确定性与 20 节点规模、缩略缩放）；亮/暗与 TD/LR/RL/BT 离屏 shot 自查通过；
    sequence/class/state/er/pie 连线样式不变。
- **Mermaid 流程图连线正交圆角化设计定稿（2026-12-17，Q-151，设计定稿）**：
  - 按所有者要求立完整 Q 任务，设计规划与交接文档 [Q-151 方案](docs/design/plans/q-151-mermaid-flow-routing.md)：
    目标几何规格（canonical 主/交叉轴、四种方向、虚节点与层序、通道与标签/子图预留、PAV 交叉轴、
    端口分配与形状边界、6 类路由 + 平行边、圆角路径绘制）、文件拆分（`mermaid/flow/` 四模块）、
    四刀实施切片与单测/视觉验收清单。本轮只做设计与交接，未改代码；sequence/class/state/er/pie
    连线样式不变；图片覆盖精修另行单独开版。
- **页面切换转场覆盖主页/资料库、侧栏点击与面包屑回退（2026-12-17，Q-146，已所有者实机验收）**：
  - 复用宫格转场骨架（`gallery/transition.rs`），快照来源扩为 `SnapshotView`（主页最近打开 ≤8 条 /
    资料库概览 / 宫格）；主页、资料库概览、侧栏工作区/目录/文件/主页最近打开、文档面包屑目录段
    均登记 press 意图并导航后起表；`enter_home`/`enter_library_overview` 不再取消在途转场。
  - 策略：可快照旧表面 → `Target::Live`（旧画面位图按 Switch 280ms 淡出覆盖实时新页）；文档正文
    不做离屏快照，离开文档 → 新可快照表面走 `Target::Snapshot`（旧为空，新画面位图 Switch/Exit
    进场），文档 → 文档走 `Target::Live` + `live_content_opacity` 实时内容淡入；`reduce_motion` 直切，
    未保存确认挂起时直切，设置页仍整页直切。
  - 状态机补健壮性：旧画面捕获失败仍 arm（old=None）、新画面捕获失败降 Live、Snapshot 视图键失配
    取消；`render_over` 放宽到非设置页并仅在 Snapshot 时绘主区底色；顶栏固定容器包裹 `render_over`
    避免条件层改变父级隐式 ID 计数导致侧栏折叠状态重置（P-032）。
  - 测试：`layout.rs` 增 5 条转场集成用例、`transition_tests.rs` 增实时淡入单测；侧栏树单测拆到
    `tree_tests.rs` 保 600 行上限；见 [Q-146 方案](docs/design/plans/q-146-page-transitions.md)。
- **宫格缩略图按需预取与缓存释放（2026-12-17，Q-145，已所有者实机验收）**：
  - 新增 `gallery/thumb/prefetch.rs`：启动主页、资料库未展开时不预取；展开资料库后按状态边沿
    在后台预热各已添加工作区第一层（根目录 Markdown + 根目录文件夹卡前纸文档）；点击工作区后
    后台预取该工作区文档（第一层优先，其余递归补齐，单次上限 128 篇）。后台沿用
    `std::thread` + `mpsc` + `ui.waker()`，流式批回传，代次取消旧任务、已缓存路径跳过。
  - `ThumbStore` 缓存生命周期收紧：条数上限 256→128、字节预算 12 MiB、文档空闲 TTL 5 min、
    全局空闲 10 min 后重置代码/公式/Mermaid/图片辅助缓存；帧内节流淘汰并按到期点预约唤醒，
    释放后不自动重扫（重新展开资料库/点击工作区/扫描代次变化才再预热）。
  - 单测覆盖首页与折叠态零预取、展开资料库预热第一层、点击工作区递归预热、TTL 与字节预算淘汰、
    辅助缓存释放；见 [Q-145 方案](docs/design/plans/q-145-gallery-thumb-prefetch.md)。
- **AI 自测体系（2026-12-17，Q-144）**：
  - `standards/07` 增补 §6 AI 自测义务（按改动类型的最小测试义务、能自测/交实机边界）与 §7 UI 测试配方；
    根 `AGENTS.md` 干活流程挂接该义务。
  - 新增 `crates/aimio-app/tests/common/mod.rs` 测试工具箱（临时夹具、统一 `open`、后台等待、i18n 文案、
    像素探针、离屏页清单）与 `tests/smoke_pages.rs`（17 个离屏页 × 亮/暗首帧可渲染冒烟）。
  - 新增 `tests/input_and_dialogs.rs`：全局快捷键（Ctrl+] 侧栏开关）、输入法组合 `compose` + 中文提交、
    文件对话框打桩打开第二篇文档；离屏 Harness 补装默认快捷键表（`aimio_app::default_keymap`）。
  - `examples/perf.rs` / `perf_gallery.rs` 改为 p95 ≤ 16.7ms 预算并超预算非零退出；新增
    `cargo xtask selfcheck [--perf] [--shots]` 一键自检（五连门禁 + 可选性能场景/标准页自检图），
    补 `.cargo/config.toml` 的 xtask 别名。
- **Phase-8 首切片：分组侧栏 + 右栏强绑定 + 主页简单页（2026-12-17，核心切片已所有者实机验收；布局/页面 UI 精修待所有者后续安排）**：
  - 侧栏改为顶级分组「主页」「资料库」，自研树行替换 cpui `ui.tree`（`workspace/sidebar/`：`model.rs` 可见行
    扁平化、`tree.rs` `ui.list` 虚拟列表 + `canvas` 自绘行与命中/右键菜单、`paint.rs` 截断文本与折叠箭头）；
    资料库可折叠（箭头只折叠不改表面，头部悬停 `+`/空态行可添加文件夹），一级文件夹 = 一个资料库，
    现有手风琴/扫描/右键菜单/`sync_to` 同步语义保持；新增工作区自动展开资料库分组。
  - 分组↔右栏绑定：`App.active_section` / `library_overview` / `library_expanded` / `settings_return` /
    `ActiveSurface`；点击主页 → 主页简单页（欢迎区 + 最近打开，最多 8 条、过滤不存在路径、点击切回资料库
    文档并打开、空态提示），点击资料库头 → 资料库概览占位（不统计/不采集），点击资料库条目/目录/文档 →
    资料库现有宫格/文档内容；顶栏标题/动作组、左上「添加文件夹」、更多菜单按表面显隐；设置页返回保留
    进入前主视图与分组表面；离开内容层取消旧宫格转场（`transition::cancel_all`）。
  - 中英 `.ftl` 新增分组/主页/概览文案；离屏 `shot` 新增 `home` / `library-overview` 页；新增侧栏行模型单测
    与 4 个行为测试（主页简单页/空态、资料库概览往返、资料库条目切回内容、箭头只折叠不切表面）。
  - 2026-12-17 所有者裁决：资料库只读模式/权限门禁与导出译文限制本轮暂不生效，延后至知识库阶段；
    主页按简单版先行，收藏后续细调；§2.6/§6.4 设计保留。**同日所有者实机确认功能方向通过；
    布局与页面 UI 仍待精修，由所有者后续安排（pages.md 侧栏/主页/概览保持 L1，不代判 L2）。** 剩余待补：
    布局/视觉精修（含侧栏展开动画、键盘/焦点细节按精修安排取舍）、50k 性能实测与阶段报告。
    见 [ADR-0010](docs/design/adr/ADR-0010-sidebar-sections-and-custom-tree.md)。

### Fixed

- **全仓健康审计 25 修复（2026-12-19，Q-164，审计 25 全部 15 项，已所有者验收）**：
  - 所有者实机验收通过；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,075,598 字节，0.1.0 未升）。
  - 编辑页门控与会话：`is_editing_page()` 要求文档内容表面可见，非编辑页帧尾清富编辑器焦点（主页/设置/宫格快捷键不再改隐藏文档或开链接面板）；解锁编辑态（含临时在设置页）丢弃在途选区译文，不再绕过富会话写投影/清历史。
  - 富文档模型：按文档序通用跨叶删除（列表项/引用段落/嵌套叶/跨顶层块；首末块为列表或代码的 Ctrl+A 删除与输入、跨叶合并、prune 空段与空容器）；纯文本 GFM 自动链接最小转义（`http(s):`/`www.`/`@`）保证导出重导入语义一致；表格单元格拒绝多行粘贴；Image/HTML/Raw 序列化裁掉块尾 EOL（源字符串内部保留）不再累积块间空行；段落边界换行对象归一化。
  - 嵌套块：`DisplayBlock` 携带目标块自身 id，源码框输入/代码语言/表格行列与对齐按自身 id 定位；选区/表格布局 `metrics`/`tables`/命中/导航改按表格自身 id，同引用多张表格互不覆盖。
  - 剪贴板：选区文本按模型序列化行内对象（`$tex$`/`![alt](url)`/脚注/原始 HTML/换行），叶块间以空行分隔；多段复制粘贴恢复为独立段落。
  - 编辑页性能与图片：行内 span 测量/命中/绘制改二分局部扫描，绘制按可见行裁剪；等宽 span 折行整段快测，代码高亮复用缓存；`prepare_images` 仅加载视口 ± 一屏并清离屏状态；`ImageCache` 同帧不逐出活动条目、帧首统一收割/trim、Pending 不淘汰；长图片题注按列宽折行计入块高。
  - 其它：移除工作区使在途扫描作废，落地按当前工作区过滤；README 状态更新为 Phase-10 验收 + 0.1.0 安装版；Lean 清理（复用 `with_editor`、删未用 `top` 参数/`_fonts`/冗余 match，`paint_slice` 移入 `paint_code`）；新增 7 个 Harness 回归、richtext 跨叶/嵌套/自动链接/表格粘贴/尾随换行用例、缓存与扫描单测及 `perf` 大代码块场景（85KB：稳态 p95 0.40ms/输入 p95 10.28ms PASS）。

- **全仓健康审计 23 修复（2026-12-18，Q-163，审计 23 全部 13 项，已所有者验收）**：
  - 所有者实机验收通过；验收后重建安装版 `dist/aimio-md-0.1.0-setup.exe`（6,891,966 字节，0.1.0 未升）。
  - 图片缓存：`ImageCache` 按渲染 pass 区分活动集与陈旧条目（一帧 >16 张本地图不再 LRU 淘汰瀑布、每帧全部重解码）；远程图 `oversized` 改按 URL 独立归属并设 64 MiB 总预算 LRU（同屏多张超预算图不再互相覆盖；补跨帧不重读盘回归测试）。
  - 文件与扫描：Windows 路径大小写写法不同也按分量忽略，改名/移动/删除后当前文档、工作区、recent、缓存文件正确跟随或清除；扫描递归加 64 层深度上限并置 `truncated`；配置路径规范化改为纯字符串（首帧不再 `canonicalize` 映射网络盘/UNC）；宫格任务预算改固定最坏估算，UI 线程不再逐文件 `metadata`。
  - 渲染与交互：Mermaid flowchart 补 `MAX_NODES=300` 节点上限；行内富文本 Ctrl+A 无既有选区时也能全选、重复段落选区高亮按 canvas 身份隔离；远程图片 `?query` / `#fragment` 重定向正确解析；编辑器撤销/重做置 `follow` 让菜单路径也滚入光标。
  - Lean：删除未使用的菜单勾选列与只写不读的 `RemoteImages::deferred`（约 −35 行），并拆出 `remote_tests.rs`；新增/更新回归测试覆盖以上路径。

### Changed

- **highlight 语言表死代码核对删除（2026-12-17，Q-153，审计 13 Lean 顺延项收口）**：
  - 逐特性核对 16 张语言表与词法器引用后净删约 1000 行（−1013/+36），摘除
    `#![allow(dead_code)]`（clippy -D warnings 验证无 dead_code 残留）。
  - 整文件死链 `lexer/log.rs`（450 行：唯一出口 `log_line` 挂在无语言表启用的 `log_lines`
    分支上）；`diff_line` 及 `LongString`/`LongComment`/`Percent` 三个 `LineState` 变体连同
    compact 编码段（入口全死）；strings.rs 的 `percent_opening/close`、`long_opening/close`
    四函数；`symbol`；`concat_keywords`/`BRACKETS`/`MERMAID`/`languages()`。
  - 恒死字段（无语言表赋值、读点分支恒假）：`diff_lines`/`log_lines`/`line_start_comments`/
    `long_brackets`/`line_string`/`percent_literals`/`backslash_commands`/`colon_symbols`；
    无读者字段（表有赋值但词法器不读、模块外零引用）：`file_names`/`name_prefixes`/
    `interpreters`/`surround`/`name_chars`/`name_sigils`/`name_suffixes`/`indent_after`/
    `tag_indent`/`indent_unit`；死枚举变体：`Variables::{Make,Dollar,InStrings,Ruby,Batch}`、
    `Heredocs::{Compact,Php}`、`RawStrings::Swift`、`Markup::Xml` 及对应 match 臂；
    `variable()` 的 `in_string` 参数随死臂删除。
  - 有意保留：`TokenKind::{Inserted,Deleted,Warning}`（词法子集不产出，但 `document_theme`
    配色映射按全枚举穷尽匹配需要，与 `Text` 同款注释）；审计 13 点名的 `is_word`/`is_name`
    双实现随 `log.rs` 删除自然合一（保留 `is_name`）。
  - 验证：workspace 37 target 测试全绿（高亮相关断言不变）、clippy -D warnings 通过；
    `resolve_fence("mermaid")` 行为不变（`MERMAID` 本就不在 `ALL` 表）。
- **脚注引用与定义行精修（2026-12-17，Q-150，已所有者实机验收）**：
  - 正文脚注引用不再使用 Unicode 上标字符（字体自带字形仅约 6px、几乎不可见），改为普通数字
    0.72em + 基线上移 0.35em（`TextRun::font_scale` / `baseline_shift`），沿用链接色与点击跳转。
  - 脚注定义行按 ArcMD 口径重排：左侧 36z 标记列在同一行显示 `编号 ↩…`（12z、链接色，每个引用
    仍各一个可点击 `↩` 回链），正文从其右侧起排；修复原先编号与回链另起一行、编号被行垂直居中
    错位到正文中间的问题。`w4_content` 脚注往返点击测试同步（引用名由 `¹` 改为 `1`）。
  - spec phase-6 §2.3 / 04-w4-details、visual-baseline 同步。
- **任务列表复选框样式精修（2026-12-17，Q-149，已所有者实机验收）**：
  - 任务框改为 ArcMD 口径 16z 方框、圆角 4z；未完成用 `Path::rounded_rect` + `stroke_path` 画
    1z `task_border` 居中细描边（替代「外层填色 + 内层背景覆盖」的 14z 方案，修复亚像素/圆角
    导致两边粗两边细）；已完成填 `link` 浅蓝实心底 + 白色圆头对勾（Path 描边；实心块用较轻的
    品牌蓝，避免与序号文字相比过饱和），完成文本仍
    `task_done` 灰 + 删除线。
  - 框左缘对齐标记列左缘（x=0，16z 框 + 8z 间距至正文），与无序/有序列表正文左对齐；spec
    phase-6 §2.4 / visual-baseline 同步。
- **高亮内嵌加粗与粗体字面清晰度（2026-12-17，Q-148，已所有者实机验收）**：
  - 修复 `==**高亮里的 加粗**==` 等内容不被识别：`aimio-md` `split_highlights` 改为容器级扫描，
    `==` 标记可跨兄弟行内节点，高亮子节点保留加粗/斜体/行内代码/链接等原节点；未配对的 `==`、
    转义、空内容、跨行仍保持普通文本，原文偏移切片不变。
  - 文档粗体字重 600→700（`TYPOGRAPHY.bold_weight`；callout 标题同用该值）：cpui 在请求 600 时
    系统字体无 600 档，会退回合成描边（边缘发虚）；700 命中真实 Bold 字面（Segoe UI Bold /
    Microsoft YaHei Bold），视觉更硬实、与 ArcMD 一致。spec phase-6 §2.3 / visual-baseline 同步。
- **Markdown 列表标记细节精修（2026-12-17，Q-147，已所有者实机验收）**：
  - 无序列表标记由 13px 文本 `•` 改为自绘图形（ArcMD `paintMarker` 口径）：顶层实心圆、
    二级空心圆、三级实心方块循环，直径 5.5z / 方块 5z、描边 max(1,z)，`marker` 蓝。
  - 有序列表标记字号 13z→16z（与正文同字号、等宽数字），按层级循环十进制、小写字母
    （a/b/…/z/aa）、小写罗马数字（i/ii/iv…）；右对齐于 24z 标记列、右距 6z，超长序号向左
    溢出而正文列保持固定。
  - 列表文本缩进改为标记列宽 24z（嵌套每级 +24z，按 `ReadingStyle.list_depth` 传递层级而不是
    累加容器深度）；修复含嵌套子列表的列表项标记被 `ui.row()` 默认垂直居中错位的问题（行改为
    首行顶对齐）；任务框同样对齐 24z 标记列。
  - 排版规格新增 `ListSpec` 标记几何字段（`dot_size` / `square_size` / `marker_offset` /
    `marker_right`，随阅读偏好与缩略缩放）；新增 `tests/list_markers.rs`（嵌套缩进/层级样式/
    首行对齐/实心空心像素/长序号右对齐）与 `ordered_label`、规格单测；phase-6 §2.4 同步。
- **宫格缩略图按需预取与缓存释放（2026-12-17，Q-145，已所有者实机验收）**：
  - 新增 `gallery/thumb/prefetch.rs`：启动/主页与资料库未展开时不扫描、不缓存缩略图；展开资料库后
    按状态边沿后台预热各已添加工作区第一层（根目录 Markdown 文档 + 根目录各文件夹卡前纸文档）；
    点击某个工作区后后台预取该工作区文档（第一层优先，其余递归补齐，单次上限 128 篇）。
    后台沿用 `std::thread` + `mpsc` + `ui.waker()`，流式批回传，代次取消旧任务，已缓存路径跳过。
  - `ThumbStore` 生命周期收紧：`MAX_DOCS` 256→128、估算字节上限 12 MiB、文档空闲 TTL 5 min；
    文档缓存清空且全局空闲 10 min 后重置代码高亮/公式/Mermaid/本地与远程图片辅助缓存；帧内节流
    淘汰并按到期点预约唤醒，释放后不自动重扫（重新展开资料库/点击工作区/扫描代次变化才再预热）。
  - 单测覆盖首页与折叠态零预取、展开资料库预热第一层、点击工作区递归预热、TTL 与字节预算淘汰、
    辅助缓存释放；见 [Q-145 方案](docs/design/plans/q-145-gallery-thumb-prefetch.md)。
- **设置页「启动时打开」改为分组选项（2026-12-17，已所有者实机验收）**：
  - `aimio-config::Startup` 改为 `Home`（默认）/ `Library`；旧配置 `last_document` / `last_workspace` / `empty`
    反序列化时统一迁移到主页，写盘字面量为 `"home"` / `"library"`。
  - 启动策略：`Home` 停主页，`Library` 选中并显示资料库概览；两者目录树都保持一级分组折叠态。
  - 通用设置页该行为带图标下拉（`components::icon_select`）：主页 `IconName::Home`、资料库
    `IconName::ShoppingBag`（同侧栏分组头），当前项行尾打勾；新增分组时在选项表补一行即可。
  - 离屏自检新增 `fresh-library`；`layout` 新增资料库启动态与设置下拉选项 / 切换断言；配置单测覆盖旧字面量迁移。
- **主页/资料库导航与启动状态修订（2026-12-17，已所有者实机验收）**：
  - 新启动默认停在主页，目录树全部折叠到一级分组（`active_section=Home`、`library_expanded=false`、
    `expanded` 空）；`Startup::LastWorkspace` 启动不再自动展开首个工作区（命令行路径/主动添加仍展开）；
    离屏自检新增 `fresh` 页模拟该启动态。
  - 资料库分组头点击状态机：当前不在资料库概览时第一次点击 = 选中资料库并切右栏到概览、不改展开状态；
    已在概览时再点击切换展开/折叠。修复主页/资料库互切时主页高亮残留、右栏不跟随的问题。
  - 资料库行尾 `+` 改为常显独立 `icon_button`（圆形悬停气泡 + 「添加文件夹」tooltip/快捷键），
    点击打开添加文件夹对话框且不触发整行点击；选中资料库概览时顶栏移除添加文件夹图标（内容页保留）。
  - `tests/layout.rs` 新增 `fresh_start_shows_home_and_collapses_the_tree`、
    `library_row_plus_opens_add_folder_dialog_without_toggling_the_row`。
- **侧栏目录树细化（2026-12-17，已所有者实机验收；按所有者澄清修订映射）**：
  - 一级 = 顶部「资料库」分组：图标换 `IconName::ShoppingBag`，三角与图标合并为同一槽位（常态图标、
    悬停三角、展开三角转 90° 朝下）；点击整行折叠 / 再点展开（原点击中部进资料库概览移除，概览入口暂未绑定）。
  - 二级 = 资料库条目（添加的工作区文件夹）：行为同效、常态 `Folder` 图标、点击展开/折叠；一级与二级不缩进、
    左对齐（图标槽左缘都 x=22）；三级起每级缩进 16（图标槽左缘 x=38/54/70…）。文件夹（资料库条目与目录）
    展开后图标切为 `FolderOpen` 打开状态、折叠回 `Folder`（`paint_row` 单测锁定）。
  - 二级及更深目录展开时，其下方画 1px 发丝竖线贯穿子项行；竖线改为淡蓝 `accent` 低透明（亮 0.24 / 暗
    0.34）、槽中线左偏 1px，画在悬停/选中高亮之后，父行线从高亮盒下边起（不顶到图标下方，留出空白），
    高亮行上不断线（2026-12-17 二三轮微调）；折叠/展开动画（`ui.local` Presence +
    分组 Presence，0.2s EaseOut，尊重 `reduce_motion`；`ui.list` estimated 行高按祖先展开进度压缩子行高度 +
    外层 `overflow_hidden` 裁剪），三角旋转与展开进度同步。
  - 新增 `tests/sidebar_tree.rs`（动画中行高、一/二级对齐与三级缩进、发丝竖线、折叠后移除）与 model 单测；
    `layout` 的资料库头测试改为整行折叠/展开并保留条目进宫格。
- **侧栏首轮 UI 精修：统一到设置页左导航标准（2026-12-17，已所有者实机验收）**：
  - 主侧栏树行（分组 / 资料库条目 / 目录树）、底部「设置」入口与设置页左下「返回」统一按设置页左导航
    （cpui `sidebar_item`）口径：高亮左右各 14、内高 28（上下各 1）、圆角 4、内边距 8；图标槽 15（字号+2）、
    与文字间隔 8（图标左缘 x=22、文字左缘 x=45）；悬停底色 = 前景 0.036、选中 = 前景 0.072（亮暗一致）；
    图标默认浅灰、悬停 / 选中到前景；主侧栏不另预留滚动条槽（右侧 14 留白即槽），高亮不再被槽挤窄。
  - 统一标准集中在 `ui/tokens.rs`（`NAV_*` / `nav_fill` / `nav_icon_slot`）与 `components::nav_action_row`；
    新增 `tests/sidebar_standard.rs` 亮暗双主题校验文字左缘、选中 / 悬停高亮范围与颜色一致；文档口径同步
    `typography.md` / `icon-system.md` / `pages.md`。
  - 图标统一归为三大块（顶栏 / 侧栏 / 菜单面板，见 `icon-system.md` §3.1）：菜单面板（右键菜单、
    卡片三点菜单、顶栏「更多」）图标外框 18、描边 1.25，颜色由原来的常亮前景改为默认浅灰
    （`muted_foreground`）、悬停 / 聚焦 / 子菜单展开 / 选中到 `foreground`（危险项保持 `danger`；
    子菜单箭头同规则；「更多」里当前译文视图项的 Check 图标用 `icon_lit` 常亮；本地 cpui `ui/menu.rs` 补丁）。
  - 导航图标外框由 15 放大到 18（`字号 + 5`，cpui 24 网格字形可见墨迹约 13.5px；描边按
    cpui 本地 `icon.rs` 补丁封顶 1.25px，对齐 Winc / Plinth 的线条粗细，不再随放大变粗；自绘侧栏开关
    同步 1.25px），
    对齐 Winc / Plinth 导航图标观感（可见 12~15px）；主侧栏树行、底部设置 / 返回与设置页左导航（cpui 本地
    `sidebar_item` 补丁）同步放大，图标与文字间隔由 8 收紧到 4，文字左缘到 x=44；窗口左上
    `toolbar_button`（侧栏开关 / 添加文件夹等）与自绘侧栏开关同步提到 18 外框，避免顶栏图标比侧栏导航小一圈。
- **审计 16 全部 20 项修复（2026-12-16，`docs/design/research/16-ponytail-audit-2026-12-16.md`）**：
  验证上轮 20 项修复中 19 项落地后，本轮修复 Must×3（缩略远程图会话内存无界→64MB 字节预算+oversized 槽；
  转场接棒 intent 被帧首 poll 丢弃→接棒槽，真实鼠标下方向/锚点不再播错；「导出到」可覆盖原文→拒绝目标
  为当前文档）、Should×13（mermaid 长标签折行 O(n²)→O(n)、math 长段落 O(n²)→段落缓存、worker panic
  兜底保批次、面包屑每帧 canonicalize→缓存、缩略单块行数预算、行内 HTML 入 HtmlCache、SSRF 校验可
  测试化+补保留段、图片缓存挂 App/ThumbStore 不再随转场/列变打空、代理 host 字符白名单、远程图下载
  在飞上限 4、每帧 stat→每秒节流+快照只克隆首屏、layout 转场断言单帧化、lexer 交替 mark/无收尾行级
  负缓存）与 Nice×4（SVG polyline 预算前置/CSS 规则上限/类成员上限、SSE 错误样本截断、清扫下探一层+
  重命名不双扩展、跨 crate 去重：apply_proxy 单一真源、CancelToken 下沉 config、read_json_limited 合并、
  folder_docs walk 合一、remove_workspace 清译文缓存）；另修备忘（DNS rebinding 记录、下载资产名拒绝
  路径分隔、http_agent 状态码分支可达、microsoft 按 escape 后长度分批、node_has_image 亮暗双条目、
  aria 样本截断、缓存键 String→u64）。新增回归测试 16 个；workspace 测试 / fmt / clippy -D warnings /
  check-size / check-secrets 全通过。

- **Phase-7 宫格卡片矢量缩略图（2026-12-16，W0~W3 实现，已所有者实机验收）**：文档卡标题下与
  文件夹前纸 `file_stem` 下原位显示正文页首一屏的等比例矢量微缩——复用 `render_document` 与
  `Typography::scaled`（字号/间距/页框同缩），换行与排版和正文同源；跟随当前字号/行高/列宽/亮暗
  主题；不产生位图快照。缩略静态只读：链接/选区/任务框/公式与 Mermaid 画布不注册命中、代码/表格
  隐藏悬停控件、GIF 停首帧、远程图仅用缓存不联网、frontmatter 仅摘要；空/不可读文档显示固定
  样式占位卡；转场快照同口径缩略；旧文件头文本缩略链路全部移除。实测 1400×900 多卡稳态 p50
  2.6ms / p95 2.9ms；见 ADR-0009 与 `docs/design/specs/phase-7/report.md`。
- **Phase-7 实机反馈修正（2026-12-16）**：缩略改为专用 `render_thumbnail`（不再用
  `BlockWindow` 回填高度——`overflow_hidden` 内响应矩形恒 0 曾导致整篇长文档逐帧重排，
  12 篇 205KB 文档 112ms/帧 → 3.1ms/帧），只读解析前 64KiB 前缀、缓存 LRU 128；缩略跳过文首
  一级标题（卡片已用文件名作标题，避免两层重复）；转场快照复用实时缩略状态并只渲染视口内行。
  实机二次反馈修正：修复按住/多 pass 下转场旧画面被重复离屏捕获（`armed_identity` 识别同一意图）；
  目录导航改只旧画面淡出、新宫格页实时渲染（不再捕获第二张快照，消除切换时卡片内容闪一下）；
  离屏 target 线程内复用并改用 `document_fonts()`，进入目录点击帧从 ~123~131ms 降至首次 ~47ms（含长文档）/热后 ~14ms；
  缩略内 HTML `width="N%"` 图片不再叠加字号缩放（修复 cpui README 49% 双截图显示过小）。
  2026-12-16 所有者实机复验通过。
- **缩略图运行时模块与修复（2026-12-16，待所有者复验）**：`gallery/thumb/` 独立承载缩略缩放
  （`ThumbScale`）、状态/会话缓存（`ThumbStore`，`Rc<RefCell>` 与转场快照共享，LRU 256、跨目录/
  页面常驻；`folder_docs` 不再按目录栈裁剪）与首屏渲染（只调用正文渲染能力）；删除
  `gallery/thumbnail.rs`/`preview/md_thumb.rs`。修复列表圆点/序号缩放（`Typography.list.marker_size`）、
  缩略图片区点击穿透（`CardHit.clicked/pressed` 合并容器响应，右键菜单目标保持稳定画布 id）。
  单测覆盖缩放 token、缓存常驻/淘汰、缩略图片区点击打开文档；详见
  [Phase-7.1 方案](docs/design/plans/phase-7.1-thumb-runtime.md)。
- **宫格卡片字体统一（2026-12-16）**：文件夹卡名（15px）与文件夹卡内前纸文档名（12px）去掉加粗，
  改为与单文档卡标题相同的系统 UI 字体和常规 400 字重；同步 gallery-cards §2.4/§4/§11 与
  typography §2（取消卡片内 Bold 例外）。2026-12-16 所有者实机目测通过。
- **全仓审计 15 修复（2026-12-16）**：按 `docs/design/research/15-ponytail-audit-2026-12-16.md`
  修复全部 20 项——HTML 实体解码 Unicode 边界、快捷键录制规范化解析、文件对话框结果每帧回收、
  任务勾选等解析完成并按最早标记回写、HTML/SVG 嵌套深度与路径点数预算、表格/代码块/提示块/HTML
  派生数据缓存与虚拟表离屏高度、翻译作用域切换取消在途批次、阅读滑杆防抖落盘且 provider 仅相关配置
  变化时重建、移动文档同步图片根、网络响应限额与 SSE 完整性校验、取消翻译立即解冻 UI、图片缓存
  LRU 与超大图单独缓存、远程图片拒绝内网地址并保护在途临时文件、非法代理不再静默直连、版式时序
  测试轮询稳定、Markdown 扩展名统一、另存为改写扩展名防覆盖、更新下载临时文件/校验摘要/匹配版本并
  隐藏未接线开关、免费源引用链接保留标识符、引用链接与配色残留清理。
- **Phase-6 W3~W5（2026-12-16）**：W3 阅读交互——任务列表自绘可点击方框（`☐`↔`☑` 等长回写原文、
  编辑器同步标脏、保存才写盘）、表格悬停右上「复制表格」TSV（1500ms 成功态）、`#slug` 标题锚点
  跳转与相对 `.md#anchor` 文档链接（GitHub slug 去重）、GIF 多帧合成与可见播放/不可见暂停/
  `reduce_motion` 停首帧（缓存计入全帧）；修复位图圆角容器缺显式宽高被裁切（P-027）。W4 细节与
  提示块——GitHub Callout 五调（NOTE/TIP/IMPORTANT/WARNING/CAUTION，ArcMD 色板+默认/自定义标题+
  子块）；脚注定义多段/列表完整块级渲染与多次引用逐个 `↩` 回链；HTML `align` 跨 Markdown 顶层块
  传播（闭合边界）、HTML `<table>` 解析为表格复用自研布局、`<kbd>` ArcMD 键帽与 `<sub>/<sup>`
  0.72em 基线偏移；Callout/脚注/HTML 文案中英齐备；表格单元格行内公式混排与超大表行虚拟化；
  含行内公式段落自绘选区与 Ctrl+C 复制原文（保留 `$...$`）。W5 子集扩展——SVG 补齐 `A` 圆弧、
  CSS 类/`#id`、`<use>/<symbol>`、线性/径向渐变、`<marker>` 箭头；Mermaid 新增 classDiagram /
  stateDiagram-v2 / erDiagram（自研解析布局绘制 + 300 节点/500 连线上限与回退）；LaTeX 对照 plinth
  上游补齐约 200 符号与文本/重音/结构命令及 `smallmatrix` 等环境（保留子集外回退）；样本补齐
  多段脚注/HTML 表格/新图类型。W2~W5 所有者实机验收通过（Phase-6 A1~A8 全部通过）。实施稿见
  `docs/design/specs/phase-6/02~05-*.md`，报告见 `docs/design/specs/phase-6/report.md`。
- **Phase-6 W0~W2（2026-12-16）**：阅读区排版基准切 ArcMD 纸面（`visual-baseline.md` 改写；
  `Typography::from_reading` + `ReadingStyle` 比例化贯穿原文/分栏/译文/窗口估算；配置 v7 增字号
  12–28、行距 1.2–2.2、窄档 680，译文预览 `translate_view` 同源接线）；W1 按 ArcMD 精修标题 400/
  粗体 600/链接 Accent/行内码 0.875em/高亮圆角 2/引用 Caption/已完成任务删除线/分隔线 25/页尾 140/
  图片圆角阴影题注/表格派生色与表头 500（保留智能列宽、语法高亮、Mermaid 配色、高亮底色）/公式
  19.36 与行内 1.1em/ArcMD 代码卡（卡头+分隔线+pill+行号 38）；W2 设置 › 外观 › 文档新增正文字号与
  行距滑杆和四档正文宽度，实时生效并落盘，「更多」菜单页宽同步四档，原文/译文/对照同步重排；
  cpui 本地补丁（rich run 级字号比例/基线偏移/圆角/pad/边框、Button pill 覆写、Slider accessible
  name，见 ADR-0007）；离屏 `+translation`/`+both` 修正为在文档就绪后真正进入译文/对照视图并新增
  `+reading-large`。W1 已通过所有者实机目测；W2 已通过所有者实机验收（2026-12-16）。实施稿见 `docs/design/specs/phase-6/`。
- **界面文字档位与图标规则（2026-12-16）**：界面文字统一为四档（大标题 20 / 次标题 17 /
  正文·小标题 13 / 说明 11），颜色两档（`foreground` 标题与正文同档、`muted_foreground`
  说明）；cpui 控件默认文字色统一取正文档（本地补丁）。图标统一默认浅灰、悬停/选中加深，
  覆盖 icon-only 按钮、自绘侧栏开关与三点菜单、设置页导航、文件树、侧栏「设置」与
  「返回」入口。所有者确认通过。
- **Phase-5 i18n 与主题（2026-12-16）**：界面文案改为自建 `aimio-i18n` crate
  （Fluent catalog，格式对齐 Winc/plinth）：`locales/{zh-CN,en-US}/<区域>.ftl`，
  `t!` 无参返回 `&'static str`、带参返回 `String`，动态 id 用 `tr`；
  `Locale` / `LocaleChoice`（auto / 固定语言）驱动切换，cpui 框架文案经
  `Options::locale` / `ui.set_locale` 桥接；配置 `language` 默认 `auto`，
  旧 `zh-CN` / `en-US` 原样读入。文案 id 统一为 `<区域>-kebab`，区域文件按
  common/menu/workspace/editor/preview/settings/commands/errors 划分；
  启用 Fluent 平台分支与复数选择。`aimio-translate` 仍不产出界面文案
  （结构化错误、视图 token、免费源品牌名）。主题改为 cpui 官方两套亮/暗 +
  `Appearance`；`config.theme` 增加「跟随系统」（新用户/缺字段默认），设置页三档，
  `reduce_motion` 同时作用于两套；阅读区明暗统一取 `ui.theme().is_dark()`。
  决策见 ADR-0008；报告见 `docs/design/specs/phase-5/report.md`。
- **Phase-4 W1~W5（2026-12-16，所有者实机验收通过；滚轮滑行手感登记 backlog）**：阅读区滚动容器铺满 pane、正文内部限宽，
  滚动条贴页面/栏边且两侧空白可滚轮；译文视图改为块窗口化并复用原文块间距，表格不再被裁；
  目录 320ms 平滑跳转（可打断、减少动效直达）、原文/译文目录跟随与当前项入视口；
  分栏滚动同步接 `scroll_metrics` 同帧双向跟随。源码页按 cpui TextInput 能力保留 24px 内缩，
  登记 backlog。报告见 `docs/design/specs/phase-4/report.md`。
- **Phase-3 阶段收尾（2026-12-15）**：W5 所有者实机目测验收通过（`table_border` 亮 `#c7ccd4` /
  暗 `#4b5563` 定稿），Phase-3 验收 A1~A9 全部通过，阶段进度报告定稿
  `docs/design/specs/phase-3/report.md`；`docs/architecture/overview.md` 补 Phase-3 渲染能力
  增强差异说明；沉淀 P-021（父容器边框会被子视图背景覆盖）。
- **路线图看板整理与防流水账规则（2026-12-15）**：`docs/design/roadmap/00-roadmap.md` 已完成项
  压缩为一行结论；backlog 按「未实现 / 部分实现 / 顺延·阻塞 / 不做」分类排查并补齐 W3~W5 已知
  限制；规则写入 roadmap 顶部、standards/06 §4、standards/08 §6 与 AGENTS.md（看板只记要实现
  什么 + 完成情况/去向，过程细节归 CHANGELOG / 设计稿 / CONTEXT / git）。
- **`scripts/check-secrets` 排除 `target/` 构建产物**：不再扫描 cargo 产出的 JSON（此前会扫到
  800+ 个 fingerprint 文件并可能卡住），扫描范围回到仓库文本文件。
- **`scripts/check-size` 账本检查路径修正**：改查 `docs/design/adr/ADR-*.md` 与
  `docs/design/research/*.md`（原写 `docs/adr`、`docs/research` 导致账本统计恒为 0、超长不拦截）。

### Fixed

- **顶栏/视图模式冻结口径与源码·分栏顶栏发丝线（2026-12-18，本地 `main`，待所有者验收）**：
  - 逻辑冲突核对：正文页宽四档只在预览布局生效（分栏右栏与源码编辑器不读 `body_width`），「更多」菜单改为
    分栏/源码下淡显冻结（标题 + 四段禁用，仍显示当前档）；源码布局无译文区，顶栏翻译按钮与失败重试按钮
    淡显冻结（翻译运行中保留「取消翻译」入口），`Ctrl+T` / 译文·对照快捷键与菜单项一致不生效；同时发现
    查找/替换快捷键（`Ctrl+F` / `Ctrl+H`）在预览/宫格/主页/设置下会打开不可见的隐藏查找条，已按「编辑器
    可见」门控。
  - 源码与分栏页在顶栏与页面之间增加 1px 发丝分隔线（主题 `border`，为后续顶栏工具按钮预留分界）；预览页不加。
  - 测试：`shell/more_menu` 分栏/源码冻结回归与预览切换回归；`translate/translate_group` 源码按钮/快捷键冻结
    与预览可点；`ui/buttons` 禁用工具条按钮；`tests/title_bar_actions` 三布局分隔线像素探针；
    `tests/source_editor` 预览下查找快捷键无效。
  - 验收（2026-12-18）：所有者实机验收通过；验收后按规则重建安装版 `dist/aimio-md-0.1.0-setup.exe`
    （6,888,835 字节，0.1.0 未升）。
- **长文档 / 长表格滚动跳页、滚到底回弹闪烁（2026-12-18，分支 `main`）**：行内富文本段落折行用
  `ui.available_width()`，cpui 在窗口化新声明容器的首 pass 会把可用宽回退成窗口宽，随后几 pass 才收敛到阅读列宽；
  表格列宽/单元格、长代码行与段落高度随之逐 pass 变化，而窗口化高度表把上一帧的中间高度当实测回填，文档总高与
  声明窗口来回摆（上滚瞬间跳到不相邻段落；部分文档到底像弹簧一样回弹闪烁；源码页不经阅读渲染所以没有）。
  修复：`ReadingStyle` 增加稳定的 `content_width`（阅读列宽；引用 / 列表 / callout / 脚注按缩进递减，缩略图用
  缩略内容宽），表格列宽与单元格、Markdown 段落/标题、HTML 段落/标题/表格、代码块折行行宽全部显式使用它；
  窗口化滚动不再依赖首 pass 的窗口宽回退。新增 `workspace/panes_tests.rs` 两条回归（长表格文档快速到底后上滚
  可见内容位移连续；长段落 + 长代码文档到底继续滚 offset 不回弹、上滚连续），9 张自检截图与修复前逐字节一致。
  - 验收（2026-12-18）：所有者实机验收通过；验收后按规则重建安装版 `dist/aimio-md-0.1.0-setup.exe`
    （6,887,093 字节，0.1.0 未升）；已在本地 `main`（未推送）。
- **顶栏「更多」菜单里文档页宽四档点击不切换（2026-12-18，分支 `main`）**：P3 迁移到 `m.custom(...)` 时闭包
  用 `move` 捕获了 `BodyWidth` 的副本，分段点击只改闭包内副本、外层 `width` 永远等于旧配置。修复：
  `shell/more_menu.rs` 闭包改为借用外层 `width`；新增单测点击窄/全宽/较宽/标准四档并断言 `config.body_width`
  依次更新。
  - 验收（2026-12-18）：所有者实机验收通过（含在按规则重建的 `dist/aimio-md-0.1.0-setup.exe` 中）。
- **宫格卡片缩略图 — 点文字区域打不开文档（2026-12-18，Q-161 P4 回归，分支 `test/cpui-0.4-upgrade`）**：P4 自研行内
  富文本把段落换成自绘画布，纯展示段落（缩略图等未调用 `selectable()` 的 `InlineParagraph`）的正文画布仍注册为
  可命中 widget，盖住卡片命中层，点缩略文字不触发打开（要连点 3~4 下落到空隙才开）。修复：不可选段落正文画布
  改为 `pointer_events_none()`（passive）且不建链接热点，与 cpui `rich_text` 不可选时不注册 widget 同口径；
  可选正文的拖选/链接交互不变。新增 `tests/gallery_card_click.rs` 回归（缩略图就绪后点正文文字中心即打开文档）。
  - 验收（2026-12-18）：所有者实机验收通过（缩略图点击已恢复）；验收后按规则重建安装版
    `dist/aimio-md-0.1.0-setup.exe`（6,887,691 字节，0.1.0 未升）；未推送、未合并 main。

- **源码编辑器光标消失 / 无法闪烁（2026-12-18，Q-161 伴随修复）**：审计 20·8 在 `paint_caret` 里加的
  `state.focused` 判断读到的是每帧开头被重置的上一帧状态（绘制早于 `handle_input`），0.4 升级后光标竖条
  与 `Painter::ime_caret` 永不绘制，输入法候选窗失去定位；半周期重绘也在 `handle_input` 前读取旧 `focused`
  而从不调度。修复：光标与 IME 仅以本帧 `Painter::ime()`（画布聚焦才返回 `Some`）为准；闪烁重绘移到
  `handle_input` 更新聚焦态之后；新增 `source_editor::focused_editor_draws_and_blinks_the_caret` 像素回归
  （聚焦必绘光标、半周期后熄灭）。

- **修复审计 20 全部发现（2026-12-18，Q-159，已所有者实机验收）**：见
  [research/20](docs/design/research/20-ponytail-audit-2026-12-18.md)。
  - 所有者实机验收通过；验收后按规则重建安装版 `dist/aimio-md-0.1.0-setup.exe`
    （6,685,047 字节；0.1.0 未升；`cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss`）。
  - 解析器：`from_mdast` 在深度上限处用显式工作栈迭代丢弃剩余 mdast 子树，补上 20k 层 blockquote 在
    2MiB 栈线程上的栈溢出崩溃（审计 20·1；回归测试加强到 20k 层）；
  - 源码编辑器：编辑清空 layout 时保留 `follow`，排版下一帧重建后再把光标滚入视口（底行输入/长行折行
    不再盲打，20·2）；每帧开始清 `focused`，写命令（加粗/代码/链接/选区翻译/查找替换）统一要求本帧
    可见焦点且不在翻译只读冻结期，选区翻译在只读期丢弃（20·3）；失焦不画光标/IME 预编辑（20·8），
    清理 `word_right` 死代码与旧注释（20·10）；
  - 远程图片：`ReadyEntry`/`oversized` 记录解码目标宽度 `px`，显示变宽时从磁盘缓存重解码升级
    （切分栏→预览/拉宽窗口不再糊，20·4），并修正同 URL 重解码的字节账与旧 oversized 槽清理；
  - 宫格：mtime 校验改为后台线程（每秒节流，UI 只收割过期标记并只删仍匹配旧 modified 的条目，网络盘
    不再卡 UI，20·5）；删除 `built_at` 每帧续命导致永远不触发的定时重建/退避/后台线程与 App 两字段
    （卡片改为按目录/scan_epoch/语言缓存同步重建，20·7），空目录提前返回前保存卡片缓存；
  - 单实例：管道收到空连接/空消息只忽略并继续监听，修复一次坏连接后所有外部文件转交失效（20·6）；
  - 测试：修 `a_dead_probe_thread_releases_the_catalog_loading` 断言字段（20·9）；新增解析 20k 层、
    编辑器隐藏视口/只读/滚动跟随、远程图宽度升级、单实例空连接存活、空宫格缓存、stale 标记等回归测试。
- **顶栏左上移除重复的「添加文件夹」按钮（2026-12-18，Q-157，已所有者实机验收）**：
  - 所有者实机验收通过；验收后按新规则主动重建安装版 `dist/aimio-md-0.1.0-setup.exe`（版本 0.1.0 未升）。
  - 文档阅读页与宫格在侧栏展开/收起时顶栏左上仍显示添加文件夹图标（入口已移到侧栏「资料库」分组行尾
    `+`）；移除顶栏添加文件夹按钮与 `shows_add` 判定，左上只留侧栏开关，侧栏收起时面包屑左边距从 80
    收回 52；新测 `tests/title_bar_actions.rs` 锁定文档页展开/收起侧栏都只剩侧栏开关；快捷键
    Ctrl+Shift+O（`add_folder`）保留。
- **「打开文档时收起侧栏」仅外部单文档生效（2026-12-18，Q-155）**：移除 `App::switch_to`
  无条件收起侧栏（根因：应用内侧栏/宫格/最近打开/文件对话框打开文档也被收起）；
  新增 `App::open_external_file` 只用于启动/外部转交路径，设置说明文案同步为「从外部打开
  单个文档（双击或文件关联）时自动收起侧栏」。
- **审计 18 全部 20 项修复（2026-12-17，Q-152，已所有者实机验收）**：
  发现清单见 [research/18](docs/design/research/18-ponytail-audit-2026-12-17.md)；新增回归测试 12 条。
  - **进程崩溃面**：`aimio-md` 解析器 `from_mdast` 加树深上限（256），超深子树折叠为保留原文
    range 的 `Other` 叶子——1500 层 blockquote（4KB 文件）曾让 2MiB 后台扫描线程直接
    `STATUS_STACK_OVERFLOW` 杀死整个进程（栈溢出不是 panic，catch_unwind 拦不住）；2MiB 小栈
    线程守护测试固化原始崩溃条件。
  - **数据保护**：删除确认框对 dirty 的当前文档追加「未保存改动将一并丢失」警示（纯函数谓词 +
    单测）；保存前比对载入 mtime，外部编辑器的改动不再被 Ctrl+S 无警告覆盖（`loaded_mtime`
    基线随载入/保存/另存刷新 + 测试）；选区翻译落地改整快照比对，等长编辑不再让译文插错位置
    （+ 等长守护测试）。
  - **翻译链路**：SSE 见 `finish_reason` 即收尾（不关流的网关不再挂 120 秒后丢完整译文，
    `WouldBlock` 假网关测试）；「清除译文缓存」两分支都删文档目录的 legacy 缓存（旧译文不再
    复活）；Google 免费源逐条失败错误带段内进度（`segment k/N`）；微软源按 escape 膨胀上界
    收紧 `MAX_TEXT_BYTES` 1600→900（密集 `<`/`&` 单条不再整批 400 + 预算测试）；LLM 源 64KiB
    送译预检（超上下文段落给可诊断原因）。
  - **配置与升级遗留**：偏好类枚举（Theme/Layout/Translation/Width/Startup/Engine/OutlineSide/
    ProviderKind/Protocol）宽容反序列化 + `rail_opacity`/`reading_font_size` u8 溢出收敛
    （手改一个值不再整份配置报废换默认，+ 注入测试）；`config.json.bad` 提示补恢复指引；
    version 非数字报错文案不再误报「读到 0」；远程图片坏缓存解码失败即删（下次渲染自动重下）。
  - **探测与检测**：models.dev 目录更新走独立 `catalog_rx` 通道（与「测试连接」互不覆盖，
    catalog 不再静默失败）；SOCKS5 端口探测校验认证方法字节（要求认证的 `[05,0xFF]` 不再判
    可用 + mock 测试）；读取失败的文档再次点击可重载（`Failed` 不再被相同路径短路）。
  - **性能与冻结**：宫格重建连续无变化时刷新间隔 1s→2s→…→16s 退避（网络盘不再每秒一轮全量
    walk；注：审计 20·7 复核发现该退避因 `built_at` 每帧被刷新实际从未触发，Q-159 已删除整套
    定时/退避后台重建、改为按扫描代次同步派生）；首帧路径规范化对 UNC 条目跳过 `canonicalize`
    （断网启动不再数秒白屏）。
  - **Lean 与备忘**：删除 `footnote_definition`/`find_footnote`、`Config::add_workspace`/
    `remove_workspace`、`EchoProvider::default`、`TranslationCache::len`、`default_download_dir`
    死代码；`status_error`/`error_reason` 双实现合一（free 版超集）；配置迁移函数改
    `..Self::default()` 免三处手写；`is_installer_for` 接 `INSTALLER_ASSET_SUFFIX` 常量；
    更新资产 URL 强制 https；`vendor_models` 改 host 边界匹配（`xopenai.com` 不再误配
    `openai.com` + 边界测试）；设置页 API key 提示注明明文存储；关窗缓存落盘失败用系统消息框
    告知（不再静默吞掉）；`node.rs` 4 处「math 不可达」失真注释修正；setext 图片标题大纲文本
    取 alt（+ 测试）；`prune` 非 LRU 已知取舍写进文档注释。
- **窗口壳拖动与阅读滚动位置修复（2026-12-17，已所有者实机验收）**：
  - 侧栏顶部顶栏空白区补 `.drag_window()`（`workspace/sidebar/mod.rs::render_header`）：所有页面
    的侧栏顶栏区域现在都能按住拖动窗口、双击最大化/还原；右栏顶栏保持原行为。
  - `shell/title_bar.rs::root` 侧栏占位列与浮层改为始终声明的稳定容器（隐藏时占位宽 0，浮层内容
    条件移入容器内部），避免收起动画结束移除条件子节点导致主区整个子树隐式 ID 前移、cpui 滚动
    状态等一并重置：拉窄窗口触发侧栏自动收起后阅读位置保持在原处，不再跳回文档顶部。
  - 文档切换（`switch_to` / `clear_document`）置 `preview_scroll_reset`，阅读区首帧显式
    `set_scroll_offset(0)`；新打开文档不再沿用上一文档/宫格的旧滚动偏移（不再落到中段或底部）。
    新增 `tests/window_chrome.rs` 与 `workspace/scroll_persist_tests.rs` 共 3 条回归测试。
- **W3 验收反馈修正（2026-12-15，所有者实机复测通过）**：
  - **Mermaid 显示不完整/目录跳转偏位**：`BlockWindow` 增窗口区间稳定性判断（cpui 响应矩形
    滞后一帧，窗口变化帧不再回填测量，防高度表被旧节点污染，P-018）；目录跳转改为「估计
    跳转 → 请求偏移提前写入下一帧计划 → 等窗口稳定 → 按实际渲染位置对齐到正文顶」循环
    （上限 24 帧），修复点击「序列图」落到流程图区域；Mermaid 估高改按源码行数、空壳 HTML
    块估 24。时序图补底部参与者框（生命线止于框顶）。
  - **ArcMD README 远程图片不下载**：根因是图片多为 HTML `<img>`/`<picture>` 与
    `[![…](…)](…)` 而非独立 Markdown 图片。先行落地 W4 HTML 图片部分（`preview/html/`）：
    手写 HTML 扫描器（注释/脚本/样式丢弃、未知标签保文字、实体解码）；白名单块级/行内渲染
    （`div/p/details/summary/h1-h6/span/a/br/hr/kbd/code/sub/sup` + `img`/`picture` 暗色源）；
    `img` 支持 `width` px/`%`/内联 style；HTML 图片不显示 alt 题注（占位仍显示）；连续图片用
    `ui.flow()` 流式换行居中（`md_image::ImageOptions.compact`）；段落混排内联 `<img>`
    （`html::render_paragraph`）与 Markdown `[![alt](url)](href)` 渲染。首页/中段 HTML 图片块
    不再回退源码卡片。
  - **SVG 徽章兼容**：`linearGradient`/`radialGradient` 收集首个 stop 颜色（保留 opacity）用于
    `fill/stroke="url(#id)"`，未定义引用当透明；`<image>` 嵌入位图跳过（不加载）而非整图
    失败；shields/trendshift/hellogithub/awesomemygo 远程徽章实测下载缓存并正常显示。
    `<use>`/`<foreignObject>`/`A` 圆弧等仍回退占位（ArcMD 本地大 SVG 含圆弧/CSS 类继续占位）。
  - 测试新增：HTML 解析 3 + 渲染 2、SVG 渐变/`<image>` 跳过、时序图底部框、集成 5 例（含
    HTML 块/内联/链接包图与目录跳转完整显示）；shot `w3-fix-light/dark.png`、
    `w3-html-remote.png`。

### Added

- **表格自研布局 + 图片 lightbox(W5,Phase-3,2026-12-15;所有者实机目测验收通过)**:
  - 表格（`preview/table.rs`，取代 cpui table；参考 Trove 方向并在验收前按所有者反馈调整）：
    每列按最长单元格字符数计算内容量权重（`1 + 5*len/最长`，最长列约 6 份、短列约 1 份）；
    **≤5 列**按文档页宽铺满（权重分宽），**>5 列**每列保持最小可读宽 144（9em × 正文 16）并
    包进 `ui.scroll().flex_row()` 横向滚动容器（不压缩、不裁切）；每行单元格之间加 1px 列竖线，
    表头行 `code_bg` 底色 + 顶部圆角，表头下与行间 1px 横线，外框 `rounded(8)` 边线以绝对定位
    覆盖层画在表头底色之上；新增表格专用边线色 `DocumentColors.table_border`（亮 `#c7ccd4` /
    暗 `#4b5563`，保证表头边线清晰可见，已随验收定稿）；单元格行内富文本
    （`md_inline::render_cell_runs`：粗/斜/删/内联码/链接/高亮/脚注，表头整格加粗）、GFM 对齐
    （Start/Center/End）、单元格链接点击复用 `click_link`；`TableSpec` 新增
    `radius/border/min_col_width/max_auto_columns`。
  - 图片 lightbox（`preview/lightbox.rs` + `App.lightbox`）：`md_image::draw_content` 位图 /
    SVG 的 response `clicked()` 打开（本地/data/SVG/GIF/远程 Ready 同路由，HTML `<img>` 也可
    点）；根层全窗遮罩 `#000000` α0.78，1x 等比适配视口（只缩小不放大、四周留白 48）居中；
    右上 36×36 圆形关闭按钮 / 点遮罩 / Esc 关闭；底部居中控制条 `−` / 百分比 / `+` / `1x`：
    按钮步进 0.25、滚轮指数缩放、clamp 1x~3x、`1x`/回到 1 时重置 pan；放大后拖动平移并按
    可视溢出收界；打开时跳过全局动作快捷键（模态），`switch_to`/`clear_document` 关闭；
    i18n 新增 `LightboxClose/ZoomIn/ZoomOut/ZoomReset`。
  - 测试：lib 147 例（`table` 权重/5 列铺满/6 列横滚 5 例、`lightbox` zoom/pan/fit 3、
    `TableSpec`/`table_border` 断言）、集成 `tests/w5_table_lightbox.rs` 2 例（富文本单元格/
    链接角色/GFM 对齐墨迹/表头底色与 `table_border` 边线像素/宽表横向滚动；lightbox 打开/
    遮罩/1x 居中/按钮 ±25%/滚轮到 300%/拖动平移 (+48,+36)/Esc/遮罩/关闭按钮）；shot
    `tmp/shots/w5-table-{light,dark}.png`、`w5-lightbox.png`；perf preview steady p50 1.3 /
    p95 1.4 / max 1.6ms PASS（open 12.8ms）。

- **HTML 余项 + 脚注/引用解析 + `==高亮==`(W4,Phase-3,2026-12-15;所有者实机目测验收通过)**:
  - HTML 白名单余项（`preview/html/`）：块模型带对齐（`Block::Rich/Heading`），`align` 属性/
    `style="text-align:…"`/`<center>` 在 HTML 节点内继承与覆盖，`rich_text` 撑满宽后对齐；
    `h1-h6` 按 `TYPOGRAPHY.heading` 字号/行高；`details/summary` 展开；图片显式对齐才改
    （默认居中保留 W3 行为）；`width` 仅接受有限正数（0/负/NaN/∞ 忽略，px≤4096，%≤100%），
    `height` 忽略保持等比。
  - 脚注（`preview/footnote.rs`）：`FootnoteIndex` 按正文首次引用编号（未引用定义续号；无 `[^`
    零扫描）；正文 `[^x]` 渲染为上标编号链接，定义行「编号 + 正文 + `↩` 回链」；`LinkClick`
    枚举取代字符串链接槽，`md_view` 把脚注点击解析为目标顶层块，`panes.rs` 复用目录跳转
    对齐循环实现双向滚动定位。
  - 引用式链接/图片（`preview/md_inline.rs` + `md_view.rs` + `html/`）：`LinkReference` 与
    `ImageReference` 按 `Document::link_definition` 渲染为链接/图片（独立段落或链接包图按块级
    图片 + alt 题注），未定义保持原文；`Definition` 块不显示、不占高（`md_window` 估高 1）。
  - `==高亮==`：`DocumentColors.highlight_bg` 亮 `#fff3a3` / 暗 `#5c4a1a`（所有者目测定稿），
    `md_inline` 加 run 底色（inline code 保留自身底）；`math/inline.rs` 自绘段落同步支持
    （高亮底色矩形 + 引用式链接/图片/脚注）；`md_view` 拆 `md_extra.rs`（frontmatter/表格/
    链接打开）、`math/inline_tests.rs`（守单文件 ≤600 行）。
  - 测试：lib 139 例（新增 footnote 2 / html align·heading·width 4 / md_window 1 / 主题高亮
    token 断言）、集成 `tests/w4_content.rs` 3 例（高亮底色像素 + 脚注双向跳转、引用链接/
    图片与 Definition 隐藏、HTML 对齐/标题/details/图片宽度边界）、`aimio-translate` 回归 1 例
    （引用/脚注/高亮不改变块切分与缓存键）；shot `tmp/shots/w4-{light,dark}.png`；perf preview
    steady p50 1.2 / p95 1.7 / max 1.8ms PASS。

- **图表与图片(W3,Phase-3,2026-12-15;所有者实机目测验收通过;含上方验收反馈修正)**:
  - Mermaid 自研高频子集（`preview/mermaid/`）：flowchart（形状/连线/标签/subgraph/四方向/自环）、
    `sequenceDiagram`（参与者/消息/激活/注释/loop-alt 框/autonumber）、`pie`（showData 图例）;
    解析适配 plinth-markdown（Apache-2.0 声明保留，裁剪到三图子集），布局参考 plinth-typeset
    `diagram` 自研并直接画在 cpui `canvas`；按（源码+亮暗+可用宽度+页面底色）缓存 LRU 64，
    失败也缓存；不支持图类型/解析失败/连线>500/超长(>64KB) 显示本地化错误原因 + 源码卡片。
  - 本地 SVG 基础子集（`preview/md_image/svg/`，`roxmltree`）：rect/circle/ellipse/line/
    polyline/polygon/path（M/L/H/V/C/S/Q/T/Z，不支持 A 圆弧）/text/tspan 与 g/a 分组,
    fill/stroke/描边宽/透明度/内联 style/继承、translate/scale/rotate/matrix；外链/脚本/CSS
    忽略不执行；`<image>/<use>/<foreignObject>`、渐变 url()、坏 XML、超限复合成占位提示
    （图标 + alt(url) + 本地化原因）;本地文件与 data URL（base64/URL 编码）均支持。
  - GIF 首帧（`gif` 0.14）：本地/data URL 按魔数识别解码首帧 → `Bitmap::from_rgba`，
    尺寸/RGBA 64MB 上限；不播放动画。
  - 远程图片（`aimio-update::remote_image` + `preview/md_image/remote.rs`）：仅 http(s)，
    20s/5 重定向/20MB 上限/可选代理；磁盘缓存 `<cache>/remote-images/<sha256(url)>.img`
    原子写、30 天未用清理、200MB LRU、残片清理、命中刷新 mtime；`aimio-app` 只在可见块触发
    后台线程下载（`mpsc` + `ui.waker()`），会话去重失败不重试，占位显示加载中/失败原因；
    alt 题注沿用；`gif`/`roxmltree` 从 `[dev-dependencies]` 移入 `[dependencies]`。
  - 主题/i18n/窗口化：`DocumentColors` 增 `is_dark` 与 `DiagramColors`（亮/暗两套），
    `TYPOGRAPHY.diagram` 为图表尺寸单一真源；i18n 增 `MermaidUnsupportedDiagram`/
    `MermaidParseFailed`/`MermaidTooManyEdges`/`ImageLoading`/`ImageLoadFailed`/
    `SvgUnsupported`；`md_window::estimate` 对 mermaid 块给估算高度。
  - 测试：Mermaid 5 例 + SVG 5 例 + 图片解码 4 例 + `aimio-update` 远程图片 5 例（本地 mock
    server：非 http(s)/成功缓存/超限/非 2xx/重定向/清理）+ 布局测试 `tests/diagrams_images.rs`
    3 例；离屏 shot `tmp/shots/w3-mermaid-{light,dark}.png` / `w3-images.png`；perf preview
    steady p50 1.2 / p95 1.3 / max 1.5ms PASS。远程图片真实网络与代理链路经实机验证（ArcMD
    README 远程徽章实测下载缓存并显示）。

- **公式渲染(W2,Phase-3,2026-12-15;所有者实机目测验收通过)**:
  - 自研 TeX 子集解析与盒子布局(适配 plinth `plinth-markdown` math 解析器与 `plinth-typeset`
    盒子布局,Apache-2.0 声明随文件保留在 `preview/math/{tex,layout}/`;剥离宏表/编辑器实时预览/
    plinth-render,度量改走 cpui `FontSystem`,绘制项为文字/矩形/线段);未知命令、未配对、超深
    嵌套(>100 层)、超长(>16KB)整条回退而非局部报错。
  - 随包 20 个 KaTeX 字体(SIL OFL 1.1)注册为 8 个固定顺序的 `FontKind::Custom(0..7)` 栈
    (`preview/fonts.rs`):main/italic/bold/bold_italic/double_struck/script/fraktur/typewriter;
    `\mathbb/\mathcal/\mathscr/\mathfrak/\mathtt/\mathbf/\boldsymbol` 保留原字母由对应
    KaTeX 字体出字形;`\text/\mathsf` 走系统 UI 字体(中文正常)。
  - 块级公式居中绘制到 cpui `canvas`(display 18px、上下留白 12px),失败回退纯源码卡片;
    行内公式不撑行高:含 `InlineMath` 的段落/标题改由 `preview/math/inline.rs` 自绘混排
    (按可用宽度贪心折行、公式基线对齐正文、保留链接点击「翻译此段」),失败回退原文切片;
    不含公式段落仍走 `rich_text` 零回归。
  - 布局缓存 `MathCache`(源码+显示模式+字号+颜色,上限 128 条 LRU,失败结果也缓存)挂
    `App::math_cache` 经 `CodeCtx` 透传;`TYPOGRAPHY` 新增 `MathSpec`(display 18 / inline 16 /
    pad_y 12);`md_window::estimate` 的 Math 块估算改按 `MathSpec`。
  - 测试:解析单测 6 例、布局/缓存单测 6 例、行内混排单测 4 例、字体栈单测 + 主题单测 +
    布局测试 `tests/math_block.rs` 3 例;离屏 shot `tmp/shots/w2-math-{light,dark,fallback}.png`;
    perf preview steady p50 1.2 / p95 1.8 / max 1.9ms PASS(Qs: 长文档无公式;公式缓存单测覆盖)。
  - 已知限制:含行内公式的段落不支持文本选中/复制(自绘 canvas,记 backlog);行内高公式
    (分式/矩阵)按自然尺寸绘制、行高保持 26px,允许相邻行视觉贴近。

- **代码块自研词法高亮与增强(W1,Phase-3,2026-12-15)**:从 plinth-syntax(Apache-2.0)裁剪适配
  按行状态机词法扫描到 `preview/highlight/`(16 种语言:原版 8 种 markdown/javascript/typescript/
  python/rust/bash/sequel/json + go/c/cpp/java/shell/toml/yaml/html/css;剥离 plinth-core/ropey,
  无新增 crate,未知语言回退纯文本),token 偏移转行内字节偏移并按内容哈希缓存(64 条 LRU);
  `preview/document_theme.rs` 新增亮/暗 21 项 `SyntaxColors` 并挂入 `DocumentColors`;
  `preview/code.rs` 加代码块标题栏(语言标签/折行↔横滚切换/悬停复制,复制纯代码成功后 1.2s
  变勾)、≥2 行行号(不进复制)、默认软折行 + 横滚容器;折行与复制反馈按块记在会话级
  `App::code_session`(不改配置 schema);`aimio-i18n` 加 `CodeCopy/CodeCopied/CodeScroll/CodeWrap`;
  `math/mermaid/html` 回退保持纯源码卡片;新增单测 7 例 + 主题单测 + 布局测试
  `tests/code_block.rs` 4 例;perf preview steady p50 1.2ms PASS;2026-12-15 所有者实机目测验收通过
  （高亮配色与标题栏定稿）。

- **动效标准库组件化(W1,Phase-2,2026-12-15)**:`ui/motion/` 拆成 `mod`(时长规格表 + 预设)/
  `spring`/`presence`,宫格弹簧常数与 `CardSpring` 归 `gallery/motion.rs`;侧栏、目录面板、设置导航
  改用 `Presence` 出现/消失状态机(自管帧时钟,支持中途反向);设置·外观新增「减少动效」开关
  (`reduce_motion`,缺字段默认关),开启后 cpui 时长类动画、宫格弹簧、`Presence` 与宫格转场全部
  直接到终态(Windows 系统「减少动画」偏好读取留 backlog)。

- **宫格无限画布式布局过渡(W3,Phase-2,2026-12-15)**:窗口拉伸 / 列数断点时槽位按 `(col,row)`
  存活,共用一份网格卡宽弹簧(`k=300` / `c=40` 略过阻尼 / 滞后带 24px):既有槽位整体回缩或放大,
  新槽位从右侧滑入,不再需要的槽位向右侧滑出;卡片内容固定字号按当前槽位矩形直接重排,排序 / 增删
  在同一列数内瞬时替换(不按卡片 id 飞行);仅文件夹卡 ↔ 文档卡切换做 0.18s 交叉淡化(旧卡按自身
  卡型静态覆盖淡出);`reduce_motion` 下直接到终态。落位:`ui/motion/layout.rs`(`LayoutSpec` /
  `hysteresis_cols` / `Slide`)、`gallery/layout.rs`(槽位状态机 / 可见行窗口化)、`gallery/mod.rs`
  绝对定位槽位渲染;新增单测 4 例与离屏集成测试 `gallery_resize_across_columns_reflows_and_returns`。
  2026-12-15 所有者实机验收通过（手感很好）。

- **宫格卡片精修**([gallery-cards](docs/design/ui/gallery-cards.md) 定稿,Q-085~Q-089,
  2026-12-13;主参考 plinth,差异裁决见其 §11 决策表):
  - 网格:列/行距 24(文件夹层)/16(纯文档层)、文件夹行高 ×1/0.94、文档卡行内底对齐、
    边距长在行上、进目录滚动归零。
  - 文件夹卡像素级重绘:tab 凸台 + 背板垂直渐变、白口袋(左肩 49%h/右肩 54%h、双层
    渐变、1px 描边、顶部 1.5px 高光、软阴影)、名称 15 Bold/计数 12 muted。
  - 文档堆叠:0/1/2/3+ 份文档对应 0/1/2/3 层纸(0.8w×0.64h、圆角 10),rest/hover
    姿态(中层 +2.5°/后层 −3°,悬停散开),背层手绘草图条(路径哈希种子),前层 = 最新
    修改文档(mtime 递归收集,缓存于扫描代次)。
  - 悬停动效:`motion::Spring` 物理积分(半隐式欧拉 4 子步;盖 260/17、纸 320/16·230/14·
    170/12、dip 520/15——阻尼 c 经 2026-12-14 所有者手感校准,plinth 原值与裁决见
    gallery-cards §5.1),按下 dip 回弹冲量;+/⋯ 悬停按钮(28×28 圆 14、+ 左 ⋯ 右、
    reveal 跟 flap、图标 0.7→1×、命中阈值 0.2;「+」= 新建文档、「⋯」= 同右键菜单,
    程序化打开)。
  - 进出转场重构(替代 Q-078 的「快照淡出」方案):按下文件夹卡/面包屑即登记意图,
    帧首离屏渲染宫格页为位图(窄状态克隆 + 与真实页同一 render_grid 管线);导航后
    双位图合成——旧画面围绕锚点缩放淡出(Enter 1.14/Exit 0.88)、新画面临界阻尼曲线
    (ω=7.5)缩放淡入,Enter 360ms/Exit 340ms;快速连点时新画面接棒为旧画面;
    快照不可得自动降级单向进场、再降级硬切,不阻塞导航。
  - 修窄窗宫格溢出:网格体宽改「窗口宽 − 侧栏」口径(scroll 声明期 available_width
    回退成窗口全宽,把卡片挤出主区)。

### Fixed

- **全仓审计 13 修复批次**(2026-12-15,Q-118~Q-121,发现清单见
  [research/13](docs/design/research/13-ponytail-audit-2026-12-15.md),上轮 20 项复核 20/20 已修):
  - 转场与动效(Q-118):Snapshot 转场收尾帧补 `request_repaint` 并释放快照位图
    (动画结束不再白屏挂到下一次输入、不再驻留 ~40MB);快速连点接棒转场改取
    **新导航**的方向/锚点/目标(返回不再以「进入」的视觉播放,gallery-cards §7.1
    规格补明确);视图切走(转场中打开文档)终止 Snapshot 型在途转场(Live 淡出
    不受影响);宫格槽位按 (row,col) 稳定声明排序(滚动窗口移动不再重建全部
    卡片弹簧状态)。
  - 缓存纪律(Q-119):引用式链接定义解析落地时建索引、查找 O(1);整篇脚注索引
    解析落地构建一次(Rc 共享,不再每帧全树重建);远程图片会话位图切文档清空;
    本地图片读入 64MB 上限(与远程 20MB 闸门同口径);代码块派生量(行宽/行号
    宽)随块缓存、块会话键与高亮缓存键共用一次内容哈希;两处缓存超限改 LRU
    逐出(>256 块/64 块文档不再整表重置),块键去掉起始偏移(编辑上方文本不再
    使键集体失配)。
  - 高亮词法(Q-120):markdown 围栏**内嵌**语言的跨行状态完整存活(此前 heredoc /
    yaml 块标量等被压缩编码压平,内嵌代码块着色全错且与顶层不一致);Rust 原始
    字符串 `#` 数参数化(`r###"…"###` 不再提前闭合);强调匹配加 (mark,len) 负
    缓存(病态无收尾行从 O(n²) 降到 O(n),合法输入语义不变)。
  - 性能与精简(Q-121):宫格 1s 周期刷新移出渲染帧(过期卡片续用 + 后台线程重建
    + 帧首落地,大目录不再每秒一次帧尖刺;预览缓存 `Arc<Mutex>` 共享,新拆
    `gallery/rebuild.rs`);删除死代码 `scan_line`;语言表语义死变体(约数百行)
    需逐特性核对 16 语言表,登记 backlog 不盲删。

- **审计 10 遗留债务批次(W4,Phase-2,2026-12-15,Q-115~Q-117)**:
  - i18n app 侧归一:界面语言下拉走 `LanguageZhCn` / `LanguageEnUs`;模型商编辑对话框标题与
    添加服务预设名改走 `Provider*` 4 key;预设条目直接携带 `ProviderKind`(不再从显示名反推种类);
    删除死 key `ThemeLight` / `ThemeDark`。
  - 删除 `aimio-md` 未接线的 `node_at` / `block_at`(`pub(crate)`、仅测试使用),保留字节偏移切片测试。
  - 免费源(Google / Microsoft)非 2xx 改为读限量响应体提取原因(JSON `error` / `message` 或
    纯文本首行,HTML 跳过、160 字截断),不再只报状态码。

- **全仓审计 10 修复批次**(2026-12-15,Q-109~Q-114,发现清单见
  [research/10](docs/design/research/10-ponytail-audit-2026-12-15.md)):
  - 后台落地:选区翻译随切文档丢弃并带内容快照校验(不再跨文档插译文);
    翻译主控线程 panic 时按断开收尾(不再永久「翻译中」);探测线程死亡释放
    编辑对话框与「更新目录」的在途状态;查找改非重叠匹配(全部替换不再错位改文)。
  - 数据完整性:配置 `version` 类型写坏走 `.json.bad` 备份拒绝加载(不再静默迁移
    丢全部服务商与 key);rename/move 当前文档后译文缓存文件跟走并在迁移前强制落盘
    (缓存不再分裂产生幻影);顺带修 `map_path` 尾分隔符导致缓存哈希分叉;清缓存保留回退作用域。
  - 翻译库:缓存裁剪保护经回退作用域命中的在用条目;损坏/版本不符的缓存文件隔离为
    `.json.bad` 不再被覆盖;免费源切分统一按字节(中文长段不再被拦腰硬切);
    流式错误事件与 4xx 响应体透出服务商原因(不再报「协议错误」);流式累积 1MB 上限。
  - 代理与下载:本地端口探测只认代理的 CONNECT 响应(200/403/405/502),普通 HTTP 服务
    不再误判;代理地址输入 0.3s 防抖落盘;下载超限直接报错不降级进度。
  - 性能:目录面板译文标题一次算好不再每帧重复解析;宫格路径比较去掉每条目
    canonicalize;状态栏字数挂内容变更点;宫格预览缓存按目录链回收;设置服务商页免每帧深拷贝。
  - 精简:i18n 死文案 407→337;`node_at`/`block_at` 与免费源内部类型收缩出公开 API;
    缓存路径 Windows 大小写归一;recent 按归一键去重;`rail_opacity` 读盘收敛;
    `fill` 占位符不可被实参注入;启动清扫崩溃残留临时文件;快捷键录制冲突拒绝并提示;
    `aimio-config` 拆出 `paths` / `preset`、`free/markup` 拆出 `inline`(行数门禁回归)。

- 文件操作对话框(2026-12-14,Q-104):重命名 / 移动到 / 删除的「取消」与点遮罩都能退出,
  不再只能点确认;未保存确认点遮罩不再误执行挂起的切换。根因是 `dialog_dismissed` 只在
  dialog 声明当帧有效(cpui 每帧清空),原代码在声明前问、下一帧又重开(P-012)。移动到面板
  的目录改为普通按钮(菜单项在 dialog 内不响应点击),去掉高度为 0 的 scroll;删除从
  alert 改为普通 dialog(alert 按设计不响应遮罩点击)。菜单与右键面板里的「在宫格中打开」
  整项移除(宫格从侧栏树与面包屑进入),布局测试同时锁住取消 / 遮罩 / 移动成功。
- 全仓审计 08 三条必修(2026-12-14,Q-090~Q-092):
  - **设置改翻译配置立即生效**:provider 之前只在启动时构建,换引擎 / 模型 / key / 免费源
    要重启才生效;配置写回时重建 provider 与缓存作用域,作用域变化才重建译文行。
  - **链接打开不再经 shell**(Windows):`cmd /c start` 会把 URL 里的 `&` 当命令分隔符,
    恶意 Markdown 链接可执行任意命令;改用 `rundll32 url.dll,FileProtocolHandler`,
    仅允许 http / https / mailto。
  - **查找替换命中随内容重算**:替换或切换文档后旧字节范围失效,不再按旧偏移改错文本;
    切换 / 清空文档时清空命中。新增替换后再替换、切内容重算两例单测。
- 审计 08 第二批(2026-12-14,Q-093):
  - **另存为跟随新路径**:缓存文件、图片相对路径基准、最近访问与侧栏选中一并切到新文档,
    当前译文立即写入新文档缓存,不再留在旧文件下。
  - **编辑服务商不再自动改名**:唯一名生成排除自身,保存后名字保持原样;只有与别的实例
    重名时才追加「 2」。两例单测。
- 审计 08 收尾批次(2026-12-14,Q-094~Q-097、Q-099):
  - **单实例保护**:Windows 命名互斥,第二实例提示后退出,避免两进程互相覆盖配置与译文缓存。
  - **工作区扫描截断判定**:按「实际跳过了条目」置截断标记,恰好用满上限不再误报,也不会
    超出上限多收一条。
  - **关窗覆盖挂起切换**:未保存确认框因切换文档挂起时,点窗口 X 改为走关窗落点,不再静默失效。
- 宫格实机验收修复批次(2026-12-14,所有者真机逐项反馈驱动):
  - **悬停三症状**(粘滞 / 偶发不触发 / 指针停在 +/⋯ 上纸张无限弹跳)= 卡内悬停按钮
    抢框架 hot 的互斥反馈循环:卡按 `Response::hovered()` 判定 → 按钮抢走 hot → 卡收回
    → 按钮消失 → 指针落回卡 → 再开。改几何悬停判定(plinth library.rs 口径:`ui.pointer()`
    × 卡矩形,与按钮不互斥)+ 弹簧同帧 advance(目标取本帧悬停,变化帧即动即 repaint)。
  - **转场无动画三断点**:①离屏快照整张白(离屏 Context 首帧 relayout 多 pass,快照
    App take 式读槽让最后一 pass 拿空 → 改 clone 读槽);②progress 用 `Instant::now()`
    被捕获/渲染真实耗时顶过 1(动画整段跳过 → 改帧时钟 `ui.elapsed()`);③armed 被逐帧
    作废(布局 pass 间亚像素漂移,press 的 same 判定含锚点 → 去 anchor 只看方向+栈顶)。
    绘制改 `custom_area` + `App::paint` 直通渲染器(`ui.image` 元素路径在真实 App 转场帧
    不渲染,机制未定位,已绕开;层声明放 root 直接子)。
  - **转场蓝色快门闪光** = `App::paint` 遗留诊断蓝块(位图半透明时透出)+ 转场期间主区
    无背景(位图淡出露出窗口清屏白);删蓝块、`render_over` 先铺主题背景层。返回转场
    锚点从主区中心改为目标目录中对应文件夹卡(plinth Exit 口径)。
  - **弹簧回落无弹跳** = 提取姿态时 clamp 削平欠阻尼过冲(plinth 的 paper/lift/lean 不
    clamp);改姿态原始值不 clamp、仅 alpha 消费处各自 clamp。
- 全仓健康审计([research/07](docs/design/research/07-ponytail-audit-2026-12-13.md))修复批次
  (2026-12-13,Q-079~Q-084):
  - **清除译文缓存失效**(必修):清理只遍历 `cache/` 根,删不到 Q-076 后真实所在的
    `cache/translation/` 子目录——改为递归清理,根下散落的历史 `*.json` 一并兼容清理,
    `models-dev.json` 保留;测试改用真实布局(测试绿、功能坏的盲区由此暴露)。
  - **翻译完成回填局部化**:每段完成从全文档重建改为只重渲染命中块(长文档 O(段数×全文档)
    → 常数次),取消段恢复「未译」态;`render_blocks_for_key` 的 partial 参数改 `Option`
    (完成按缓存渲染、流式按 partial 渲染);mock 闭环离屏验证(截图 tmp/shots)。
  - **工作区扫描上限**:单工作区 5 万条目封顶,超限停止递归并在工作区根行标「(已截断)」,
    防误把整盘当工作区时内存无界。
  - **models.dev 目录流式限量读**:响应超 8MB 立即中断,不再先整读进内存再判上限。
  - **write_atomic 归一**:aimio-translate 删除自持拷贝,改用 aimio-config 的原子写
    (新增内部依赖 aimio-translate → aimio-config,无外部新包;两份已分叉的拷贝并一)。
  - **Q-076 迁移注释失真**:核实本机无中间形态缓存后删「启动迁移」假注释,裁决不做迁移
    (决策日志 2026-12-13)。

### Changed

- **第二场景前置(W2,Phase-2,2026-12-15)**:宫格卡片悬停按钮参数化(`CardButtons { new, more }`,
  空集不画按钮、卡片本体仍可点击);页面转场骨架与快照来源解耦——骨架只认「视图键 + 主区矩形 +
  快照渲染函数」(`ViewKey` + `ViewSource`),宫格快照来源移入 `gallery/snapshot.rs`;
  Enter/Exit/Switch 时长、快速连点接棒与快照降级路径行为不变。

- 快捷键提示铺开(2026-12-14,Q-107):有快捷键的功能项在菜单 / 右键面板的行右侧淡色显示
  当前键位(cpui `MenuItem::shortcut`,随设置页录制覆盖);对应按钮的悬停气泡拼成
  「标签 (Ctrl+S)」。覆盖:更多菜单(译文/对照/打开/保存/另存为)、侧栏与宫格菜单(新建文档)、
  编辑器右键(加粗/行内代码/插入链接/翻译选区)、侧栏开关/添加文件夹/宫格 +/布局分段/翻译开关
  的 tooltip。「更多」菜单拆到 `shell/more_menu.rs`(title_bar 超 600 行)。
  译文 / 对照用前置 ✓ 图标表示当前视图,不再用行尾勾选(勾选占 10px,会把快捷键右缘顶偏);
  侧栏开关用透明 1×1 位图占住 `icon_only` 方形盒——空文本 ghost 按钮宽度不足 32,
  外层圆角裁剪会把悬停气泡右侧切平。
- 「更多」菜单的页宽入口(2026-12-14,Q-106):取消「页面设置 → 标准/较宽/全宽」二级面板,
  改成一级菜单顶部「文档页宽」(AngleBrackets 图标)+ 三档分段选择(与设置 › 文档 › 正文宽度
  同一份配置);标题行的内边距/间距与菜单项一致,图标与「译文」图标同一竖线;分段占满整行,
  底色左缘贴图标左缘、右缘留同一边距、三段等分;切档立即生效并落盘,菜单保持打开可连续切换;
  布局测试断言标题、三档与左右边距。
- 弹出面板对齐(2026-12-14,Q-105):顶栏「更多」菜单不再一律左对齐——面板按触发器在窗口
  的横向位置自动选对齐(左 1/3 向右伸 / 中间居中 / 右 1/3 向左伸),右侧按钮的菜单右缘贴
  按钮右缘,不再被窗口右缘钳住;宫格页与阅读页同时生效,布局测试锁菜单右缘位置。
- aimio-app 目录分区(2026-12-14,Q-100):54 个平铺的 `.rs` 按产品领域分成 9 组 + 入口层
  (`shell` / `ui` / `workspace` / `preview` / `editor` / `translate` / `settings` / `files` /
  `gallery`);组根统一 `mod.rs`,组内模块 `pub(crate) mod`,跨组引用 `crate::<组>::<模块>`。
  纯移动与路径改写,零行为变化;门禁全绿。设计与替换接缝见
  [02-app-modules](docs/architecture/02-app-modules.md),动效标准库见
  [03-motion-library](docs/architecture/03-motion-library.md)。
- 宫格卡片细节修复(2026-12-14,Q-101):文档卡去掉元素矩形阴影(四角方角影子),改为圆角纸形
  柔和阴影;悬停上浮 4px + 高阻尼弹簧(doc flap 300/24,过冲 ≈4.6%);悬停按钮 28→20,
  文档卡右上、文件夹卡右下,圆心对齐圆角;文档卡取消 + 只留 ⋯;按钮阴影收紧到 3/1/0.22;
  ⋯ 三个点改为按按钮尺寸自绘(官方图标在 11px 下点半径不足 1px,几乎看不见);
  顶栏/服务卡的「更多」同一处理(组件层 24/32 两档)。
- 文档卡进入阅读页转场(2026-12-14,Q-101):按下登记 Enter 意图,旧宫格快照放大淡出,
  阅读页由真实元素树渲染后自然显露;没有返回动效;未保存确认挂起时硬切。
- 空态顶栏收敛(2026-12-14,Q-103):尚未打开文档时,布局分段 / 翻译组 / 更多整组隐藏,
  顶栏右侧只留窗口控制(左侧仍是侧栏开关 + 添加文件夹);布局测试锁住「空态点原更多位置
  不弹菜单」与窗控仍在。
- 设置页侧栏折叠动效 + 左上动作归一(2026-12-14,Q-102):设置页导航与文档侧栏共用一条
  fold 口径(宽度随进度伸缩);侧栏开关固定在窗口左上(与收起后同位置、不随开合移动),
  改为自绘「圆角框 + 竖线 + 方向三角」(展开 ◀ / 收起 ▶,框与竖线固定,切换零位移;
  图标按 15px 图标档绘制,不按 32 按钮盒画满);
  设置页返回文档、文档/宫格的添加文件夹紧随其后,宫格收起时隐藏添加;收起时动作组与
  面包屑之间加发丝竖线;`icon_button` / `toolbar_button` 悬停底色裁成圆形气泡;
  侧栏底部设置入口留 12 底部呼吸,图标中心与左上开关同一竖线;设置页返回改到左下角,
  与设置入口同位置/同图标尺寸/同整行悬停高亮。
- 动效标准库设计定稿(2026-12-14):已实现动效按「驱动原语 / 预设 / 场景」梳理,可被多场景
  调用的一律归一;确认第二场景为项目仓库管理(宫格文件夹卡 → 仓库简介 / Git / 代码),
  卡片完整动效与 Enter/Exit 转场复用同一组件;补齐网格重排(2×2↔3×3)的布局过渡设计,
  先独立原型后归一。实现排期见 backlog。
- 审计 08 性能批次(2026-12-14,Q-094~Q-096、Q-099):
  - **译文缓存 2s 节流**:窗口化翻译不再每 8 段重写整份缓存;停止、末批、切文档、
    关窗、导出仍立即落盘。
  - **解析 / 扫描单在途**:防抖编辑与连续文件操作不再叠加后台线程;在途期间只记
    pending,落地后按最新内容补跑一次。
  - **宫格首帧以外只取直接条目**:`GalleryEntry` 不再深拷贝整棵子树;卡片按目录 / 扫描
    代次 / 语言缓存 1s;滚动时只声明可见行,空行占位保持滚动高度。
  - **图片解码缓存双上限**:32 条 / 64MB,按条目淘汰,文档目录变化时清空,
    内存不再只增不减。
  - **译文行解析缓存**:可见行解析结果随 `translation_rows` 缓存,内容变化才重新解析。
- 宫格卡片弹簧阻尼手感校准(2026-12-14 所有者定稿,a6accb7):flap/papers 的 c 由 plinth
  原值 21/21/18/15.5 调低到 17/16/14/12(k 与收敛判定不动),欠阻尼回落过冲从 ≈7~10%
  加大到 ≈15~21%,纸张收回「沉过头再弹回」肉眼可辨;规格先行改 gallery-cards §5.1 +
  §11 决策行,守门测试锁「回落过冲 < -0.15」。
- 侧栏树用 cpui 原生 tree(2026-12-13):单击行选中并展开 / 再点收起(不靠双击),目录
  同步宫格、文件打开文档;右键是全量菜单。原生树只构建视口附近的行,悬停与点击由组件
  处理——自绘版的捕捉不到、悬停卡顿与三角消失一并去掉;左右各留 8px 页边(给滚动条让位),行高亮不贴
  侧栏边。
- 工作区手风琴(2026-12-13):点一个工作区根,其它工作区的展开项一起收起;切到别的工作区
  时总是展开它,再点当前根才收起。各工作区独立滚动容器记入 backlog(顺延)。
- 侧栏与宫格联动(2026-12-13):宫格下钻、卡片点击与面包屑回退都会让树展开到当前
  目录并高亮该行(面包屑回退时逐级收叠);树上点目录宫格更新到该目录。宫格栈与树
  统一去掉 Windows `\\?\` 前缀,修掉两者路径写法不同导致回退不收叠。
- 状态栏常驻(2026-12-13):底部状态栏条改为永久显示、不可关闭,去掉底色与发丝线(与阅读区
  同色);字数/行数内容默认隐藏,设置项改为「显示状态栏内容」。目录面板仍让到状态栏上方 4px。
- 源码区(2026-12-13):分栏左栏与源码页的编辑器去掉原生圆角边框和聚焦蓝环(`unframed`),
  左右页边 24px,上下与预览页对齐(上 5 / 下 12)。
- 图标 `More`(2026-12-13):三点半径 0.01 → 1.5(cpui `ca4adc6`),15px 下不再细到看不见;
  顶栏「更多」、行尾「…」、菜单触发全部随之清晰。
- 顶栏按钮加大(2026-12-13):文档 / 宫格 / 设置顶栏与侧栏头部的图标按钮从 24×24 提到
  32×32(`components::toolbar_button`,medium 档,图标 15),布局分段同步 medium 与相邻按钮
  等高;列表行尾、面板头部等密集处仍是 24。窗口控制 44×48 不变。
- 列表行高亮(2026-12-13):去掉行的常驻底色(之前菜单与设置导航未悬停也有 1.8% 灰,悬停再
  叠一层);高亮只在悬停/选中出现。行高亮统一为「行高 − 2、上下各 1」,相邻高亮间隔 2px:
  侧栏文件树、工作区行、设置页导航、下拉菜单、combobox 选项同一基准(`Style::item`)。
  顶部「更多」、宫格目录、侧栏行尾「…」、供应商「…」菜单改用 `dropdown_menu`,与右键
  菜单同一套 `menu_panel`(之前用 popover,容器 8px 间距把菜单行距撑到 33+)。
- 界面字体标准(2026-12-13):字号基准 13(plinth 口径,原 Windows 14)、界面只用 400 字重
  (去掉全部 `font_medium`);默认浅灰 `muted_foreground`,悬停/选中加深到 `foreground`
  (与图标同一套)。cpui 的 Text 默认色、ghost/outline/secondary 按钮文字、菜单与侧栏项
  同步(cpui `5fcb2b6`);输入内容与页面标题保持前景。规范见 `docs/design/ui/typography.md`。
- 目录悬浮卡片(2026-12-13):与平铺同一坐标,上/左/右各 4px;悬浮底色 95% 不透明(原版
  `popover.opacity(0.95)`);条目多时最高撑到底——状态栏开时底边在状态栏上方 4px,关时距
  窗口底 4px;高度按文档区(窗口减顶栏)计算,不再伸到窗口外。平铺底边与正文视口底对齐
  (状态栏顶),目录与正文在同一条线上。
- 阅读区状态栏(2026-12-13):底部 22 高细条,靠右显示字数与行数(非空白字符 / 行);
  设置 › 外观 › 文档 ›「显示状态栏」可开关,默认开。
- 正文边距统一(2026-12-13):单栏、分栏右栏、全宽都按父容器可用宽度留左右各 24px;此前
  分栏右栏直接铺满、全宽按整窗宽计算会溢出主区,把顶栏图标连同 Windows 三个窗口按钮挤出
  窗口。布局测试锁定「正文不越界 + 顶栏按钮不进窗口控制区」。
- 目录面板按钮定位(2026-12-13):触发按钮与面板头部按钮共用同一组坐标(面板内边距 10、
  头部按钮上下 8),平铺与悬浮、面板开合前后都不再移位;面板在文档区左/右/上边缘统一留
  4px,浮层只保留圆角、边框与阴影。目录切到右侧时头部两个按钮镜像靠右,收起按钮贴面板
  外侧。布局测试锁定「平铺/悬浮触发按钮同坐标 + 打开后收起按钮接在原位」。
- 顶栏面包屑(2026-12-13):改为完整路径一直显示到底,不再按窗口宽度砍层级;修复工作区根
  已规范化而文档路径没有,导致 `strip_prefix` 失败、打开正文后只剩工作区名(`P-003`)。
  面包屑左移到主区 10px,与阅读区目录按钮左对齐;当前文件不加粗、无背景高亮,默认浅灰,
  悬停/当前加深到前景;工作区根与各级目录可点回宫格。
- 图标标准(2026-12-13):内容图标固定 12/16/20 三档,图标按钮统一
  `components::icon_button`(ghost、24×24、small);顶栏、侧栏、设置页与浮层的图标按钮全部
  改走它,布局分段也取 small。图标默认浅灰、悬停加深(cpui `3c8d4cb` 同时改按钮图标、
  菜单图标与 ghost 底色);文件图标不再用 accent。窗口控制 44×48 / 图标 14 保留为系统例外。
  规格见 `docs/design/ui/icon-system.md`。
- 侧栏与设置导航的行高亮(2026-12-13):原来悬停/选中用 `secondary`/`muted` 叠在同样
  `muted` 的侧栏底板上,与背景几乎同色、看不出反馈。侧栏行、当前工作区行改用
  `tokens::row_fills`(前景色 4.5% / 7.2% 叠加,原版 `hover_fills` 口径);设置页导航的
  cpui `Style::item`、所有 ghost 按钮(添加文件夹 / 收起 / 设置 / 设置页返回)同改
  (cpui `4bf3da6`,升级需重放)。
- 侧栏拖宽(2026-12-13):改为与 cpui 分栏把手同一套交互——5px 热区 = 1px 发丝线 + 两侧各
  2px;悬停或拖动时线渐变到 accent 蓝,指针离开即退出,拖动全程保持;光标同时切横向缩放。
  拖动仍按指针 x 定宽、松手 350ms 落盘。旧的"上一帧悬停 + 自绘色"在拖动中会灭、移走后残留。
- 顶栏窗控贴右(2026-12-13):顶栏右侧 16px 内边距去掉,最小化/最大化/关闭连同左侧的功能图标
  一起右移,关闭按钮的悬停高亮右边缘与窗口右缘对齐;文档页与设置页共用同一布局。
- 翻译链路对照审计(2026-12-13):逐文件对照原版 `translate*.rs`,补齐以下几处接线——
  关窗前保存译文缓存与防抖中的配置(此前中途关窗会丢已译段);`poll_scroll_window` 只在
  可见窗口变化时重扫单元(原版同,长文档不再每帧 O(units));顶栏进度在无流式字符时
  用 done/total 文案;流式主角交接时重置 `stream_drawn`;切换/清空文档时清译文行与窗口标记。
  逐项对照表见 `research/06`;剩余未接线是「分屏滚动同步」(backlog)与译文的目录高亮。
- 译文滚动跟随翻译(2026-12-13):译文视图每帧把 `ui.list` 的可见行写入 `visible_blocks`
  (此前字段从未写入,窗口化翻译永远只取首屏 0..8 → 滚动不续译);400ms 节拍按最新窗口续译,
  滚到哪译到哪。失败段仍不自动重试(原决策),顶栏「重试失败段」从图标按钮改为文字按钮,
  失败后一眼可见;翻译中顶栏是停止按钮(原有)。
- 译文视图回到原版数据面(2026-12-13):按 `aimio_translate::render_blocks` 逐顶层块生成 Markdown
  (对照 = 原文 + 引用译文;仅译文 = 译文;未译 = 原文 + 「翻译此段」链接),每行由 `md_view`
  按 Markdown 渲染(标题/列表/代码/表格结构保留);流式用 `render_blocks_for_key` 只更新当前块
  (`stream_drawn` 节流)。进入译文视图先按当前缓存建行,不再白板等第一批;切换对照/仅译文与
  设置里的默认方式也会立即重建行。
- 清除译文缓存真正生效(2026-12-13):确认后清磁盘与内存缓存,并重建行——阅读区回到未译
  (此前缓存删了、旧行还留在视图里,看起来没清)。实测 `%APPDATA%\Aimio-MD\cache` 下译文缓存
  全部删除,保留 models-dev.json。
- 翻译回填修复(2026-12-13):提交译文只写缓存、没有重建行,译文视图一直停在「未译」;
  现在每批提交与结束时重建行。另修「翻译成功后阅读区白板」——译文视图自带 `ui.list` 滚动,
  之前被套在阅读区的 `ui.scroll` 里,列表视口高度为 0;现已单独占满阅读栏。新增布局测试
  `translation_refills_translated_text`(mock provider 走完整链路,断言译文行存在且高度 > 0)。
- 全局消息位置统一(2026-12-13):每帧 `set_toast_position(BottomCenter)`,所有 `App::message`
  固定中下;不自绘消息面板。
- 展开 / 收起动效统一(2026-12-13):新建 `motion.rs` 作为唯一入口,口径对齐 cpui 内建
  (`theme.motion × 5/3` ≈ 0.2s、默认 EaseOut):侧栏(占位宽度 + 面板滑出)、目录面板(宽度 +
  内容 70% 后显形)、文件树子树(高度)全部走 `motion::fold`;宫格悬停抬升走 `motion::hover`
  (0.12s)。对话框 / 菜单 / accordion 由 cpui 内建动画(含关闭淡出),应用层不重复实现。
  参数参考 Winc 的调参(160/200ms、内容 70% 后显形),代码自实现。
- 启动恢复修复(2026-12-13):此前无命令行参数时 `apply_startup` 直接返回,`config.startup`
  的「启动时打开」(上次文档 / 上次工作区)从未执行,且启动时的配置规范化每帧重复跑。
  现在用一次性标志,无参数时按配置恢复;已登记的工作区在启动时扫描一次(此前侧栏只有工作区名、
  内容树是空的);最近文档取第一条仍存在的(移动/删除后不再卡死)。
- 添加文件夹改用现代系统对话框(2026-12-13):cpui 的 `OpenFolder` 走 `SHBrowseForFolderW`
  (Win7 风格小面板),本机给 cpui 打补丁改用 `IFileDialog` + `FOS_PICKFOLDERS`,与「打开文件」
  同一套资源管理器界面(cpui `27dfec8`;补丁记录见 research/02 §5)。
- Phase-1 目录开合动画时长修复(2026-12-13):`ui.animate` 的时长按数值跨度缩放(0→1 耗时 =
  `theme.motion` 0.12s),此前把 0→240 的像素宽度直接喂给动画,时长被放大 240 倍(约 28 秒)。
  改为喂 0..1 进度再乘面板宽度,开合回到 ~0.12s。
- Phase-1 预览窗口化与帧耗基准(2026-12-13):10 万字文档从每帧 24.1ms(40 FPS)降到 1.2~1.3ms,
  打开帧 86.8→16.0ms。预览按「上一帧滚动偏移 ± 800px」只声明可见块,未声明块用高度占位;
  每块实测高度按文档缓存(编辑重解析保留前缀,换文档清空),目录标题与跳转用全量前缀和,
  跳转后按实测高度收敛。新增 `examples/perf.rs`(release 离屏基准,p50/p95 对 16.7ms 判定)
  与研究结论 `research/05`;布局测试锁定「首屏外不声明、滚到底后声明」。
- Phase-1 移除性能 HUD(2026-12-13):cpui 无 frame trace,HUD 只能测帧间隔而非绘制成本,
  属 GPUI 特有工具;按所有者判定不复刻。设置·关于恢复为版本 / 许可证 / 自动检查更新。
- Phase-1 侧栏折叠过渡(2026-12-13):子树展开 0→H、收起 H→0,高度按 `ui.animate` 插值并裁剪,
  收起过程中内容仍渲染到高度归零(原版 200ms 折叠口径)。
- Phase-1 预览图片与表格(2026-12-13):块级图片支持本地 png/jpeg/webp 与
  `data:image/{png,jpeg,webp};base64,...`(内置 base64 解码,帧间缓存);远程图、SVG 与解码失败
  仍按图标/链接占位(网络只在 translate/update;cpui 无矢量渲染)。表格列宽按各列最长内容
  字符数比例分配(收界 4..32),不再由表格组件默认均分。
- Phase-1 目录标题跟随译文(2026-12-13):译文模式下,已缓存译文的标题在目录里显示译文纯文本
  (取第一行、去 `#`、按行内 Markdown 去标记),未译的标题仍显示原文;原文模式不变。
- Phase-1 翻译选区(2026-12-13):编辑器右键菜单加「翻译选区」、快捷键 Ctrl+Shift+T(动作表
  19 项);选中文本直调 provider,译文以空行接在选区之后(原文保留),独立于全文批次、不写块缓存;
  后台线程 + mpsc + `ui.waker`,每帧收割;发起时记选区尾,文档改过则退到末尾。
- Phase-1 侧栏行交互按源码(2026-12-13):工作区根行与目录行整行点击进入该目录的宫格并切换
  展开状态(文件行仍打开文档);行尾「…」悬停/选中出现,点击展开与右键同一份菜单;工作区行
  另有「+」(只列新建文档/新建文件夹);修复行右键菜单逐项注册互相覆盖(只剩最后一项)的缺陷。
- Phase-1 文档目录面板(2026-12-13):阅读栏角上的开目录按钮 + 宽 240 的面板;页边停靠
  (单栏且页边放得下 `240+52`)或悬浮卡片(圆角/边框/阴影,高度按条目数收缩);左右两侧
  可切换并写 `config.outline_side`;开合是宽度 0↔240 的平滑过渡;条目按标题层级缩进、
  当前项高亮;点条目滚动到对应顶层块(按相对内容顶的 y 定位),滚动时当前项跟随;
  分栏时面板贴右栏左缘,源码布局不显示。`parse_units` 增 `outline_blocks`(标题 → 顶层块)。
- Phase-1 快捷键系统按源码补齐(2026-12-13):动作表扩到 18 项并分四组(应用与窗口 / 文档 /
  视图 / 翻译),默认键位与源码一致(新增打开/新建/另存为/打开设置/布局三档/翻译三档);
  快捷键页改为「搜索 + 分组 + 每行动作名/恢复默认/键位按钮」,点键位进入录制、下一组按键
  写入 `config.shortcuts` 并立即重建键位表,Escape 取消;录制期间不消费全局动作。
  补 find / replace 两项(cpui 文本域没有内置查找),翻译选区待选区翻译块。
- Phase-1 文档正文按源码口径补齐(2026-12-13):分栏初始 620(320..1000 可拖);编辑器与右栏
  都停在窗口上方 20 的留白;预览列左右 20、块尾 12;编辑器右键菜单给「加粗 / 行内代码 /
  插入链接」(复用选区命令);读取失败态补「编码提示」第二行。
- Phase-1 设置·通用/关于按源码归位(2026-12-13):通用页去掉「启动时检查更新」(源码在关于页),
  三行 = 语言 / 启动时打开 / 打开文档时收起侧栏,行间补分隔线;关于页改为版本 / 许可证 /
  启动时自动检查更新三行(更新检查按钮与 FPS HUD 待更新通道与 HUD 接入)。
- Phase-1 文档顶栏与「更多」菜单按源码重做(2026-12-13):翻译组补重试(有失败时)与翻译开关
  (进入译文 / 回原文 / 中断),更多菜单改为源码结构——页面设置(二级:标准/较宽/全宽,写同一份
  `body_width`)+ 译文/对照(勾选态,点已勾选回原文)+ 打开文件 / 保存(脏才可点)/另存为 /
  导出译文 / 导出到。添加文件夹与设置只在侧栏;宫格入口恢复为右键菜单「在宫格中打开」
  (工作区根与目录都有,原版口径)。新增 `save_as`(写新文件并切为当前文档)与
  `export_now` 复用;cpui 保存对话框承担另存为与导出到。
- Phase-1 设置·翻译页按源码重做(2026-12-13):引擎卡片改成源码分支结构——免费源分支
  (翻译源下拉 + 测试连接,发一句短翻译走通知行)、大模型分支(模型商 → 模型 → 测试连接
  `GET /models` → 关闭思考模式),没有可用基座时给空态与「去模型页」;全局组改为
  默认呈现方式 + 并发段数(1=串行)+ 清除译文缓存。原先堆在翻译页的 provider 列表与
  默认模型行删除(基座在模型页管理、默认模型随模型商与模型下拉选择)。
- Phase-1 设置·模型页与编辑对话框按源码落地(2026-12-13):模型页补 models.dev 目录卡片
  (启动只读缓存、手动更新、失败原因)、服务行菜单补「测试连接」;编辑对话框从 4 个输入框
  扩成源码全量——API key + 测试连接、高级设置折叠(名称/地址/环境变量名/协议,错误只在点过
  保存后显示)、「该服务的模型」(搜索/拉取/全选清空/勾选/手动添加)、「已添加模型」(展开参数:
  上下文与最大输出可改,推理与附件按目录只读/开关/移除)、取消与保存。保存校验名称唯一、
  http(s) 基址、key 或本地端点;失败展开高级设置不写盘。后台拉取/测试/目录更新走
  thread + mpsc + waker,每帧收割。cpui 对话框固定 512 宽,原版 960 左右两栏改上下两段。
- Phase-1 W6 宫格重做(2026-12-13):卡片改为 canvas 全自绘(布局给尺寸、内容自己画,几何随卡宽
  等比缩放)——文件夹 = 顶部标签 + 灰背板 + 朝右上错开的三张叠纸 + 底部名称/N 项;文档卡 =
  白纸 + 标题 + 正文缩略;缩略按 Markdown 块类型分层(标题加重、列表带点、引用竖线、代码带底,
  文件头 4KB、按 mtime 缓存)。几何按实物量值:卡片宽高比 1.2、页边 24、间距 20、宽屏 4 列
  (列数/卡宽自算,cpui grid 里的 aspect_ratio 在 wrap 单元内不生效)。悬停用 `ui.animate` 抬升
  2px:文件卡淡阴影 + accent 描边,文件夹卡纸张上浮放大、纸下投影、背板加深。暗色下纸比背板
  亮一档(否则纸陷进背板)。宫格面包屑并入顶栏(目录链,点上级回退),页内不再重复一行。
- Phase-1 W5 侧栏二次返工(2026-12-13):原版侧栏是**展开文件树**——弃用 cpui `tree`(图标颜色/
  尺寸/缩进/圆角都是内部常量,改不了),改为自绘递归列表:行高 30 / 高亮 28 / 圆角 9 /
  每级缩进 14 / 图标 18,文件图标主题蓝、目录图标灰;目录行点击展开/收起,打开文档时
  展开父链;滚动沿用外层 scroll。彩色图标能力来自 cpui 的 `ui.icon(...).text_color(...)`,
  只在 tree 组件内部被写死。
- Phase-1 W3/W5 按实物复核返工(2026-12-12,briefs/111):窗口壳改为**侧栏全高、顶栏只覆盖
  主区**(此前顶栏横跨全窗);顶栏动作收敛为 布局分段 + 主题 + 更多(…)+ 窗口控制,
  打开文件/文件夹、宫格、设置、翻译与导出收进「更多」菜单;侧栏恢复原版结构——顶部右侧
  两个图标(添加文件夹 / 收起)、当前工作区行(高亮胶囊 + ∨)+ 内容树(缩进一级)+ 其他
  工作区根行(点行切换),取消带边框下拉;空态还原为纯文本(无图标按钮)。research/03
  §2.1/§2.2 的旧描述与实物不符处已修正。
- Phase-1 W5 侧栏实现(2026-12-12):`active_workspace`、树 reveal、底部设置、纯色分层;
  shot `--workspace` 同步扫描。

### Added

- Phase-1 W4 预览渲染(2026-12-12):frontmatter 默认折叠为一行(首行摘要 + 展开/收起,`ui.local`
  帧间状态);分割线用文档色 1px `#1f232926`(暗色 `#3a3f45`);引用左线 `items_stretch` 撑满;
  块级图片按正文列宽等比收缩、水平居中、alt 作 12px 题注(mdast 图片在段落内,补独立图片识别);
  表格行高 36;行内码/小控件圆角 4。shot 修正 `--page preview` 被打开文档重置布局的 bug
  (预览页在 config.default_layout 指定)。
- Phase-1 W3 窗口壳与顶栏(2026-12-12):自绘标题栏唯一(系统装饰已关);窗口标题只显示文件名;
  面包屑左对齐(父级 muted / 当前 500)。顶栏最终形态见 Changed 的实物复核返工。
- Phase-1 W2 组件层(2026-12-12):`tokens.rs` 成为界面视觉唯一真源——间距刻度 4/8/12/16/24、
  设置导航宽、主题覆盖(次按钮底色、控件 8 / 小控件 6 / 卡片 12 圆角、行高 30);
  `components.rs` 提供分组卡片 Card、设置行 SettingRow、分组标题,已接入设置页全部六个分区
  (通用/外观/翻译/代理/快捷键/关于)与 provider 基座列表。按钮/开关/分段/对话框直接用 cpui 控件,
  Chip 组以 `segmented().small()`、导航胶囊以 `sidebar_item` 落地(不重复包装)。
- Phase-1 W1b 离屏自检工具(2026-12-12):`cargo run -p aimio-app --example shot -- --page
  settings --size 1400x900 --theme dark --out tmp/shots/settings.png`——cpui-test Harness 无窗口
  渲染任意页面为 PNG(empty/document/preview/settings/gallery,`--path` 指定文档或目录,
  `--tree` 打印可访问性元素树);cpui-test / cpui-render 只进 aimio-app dev-dependencies。
  AI 自检截图成为每页交付循环的前置(ADR-0002)。
- Phase-1 立项(2026-12-12):UI 精修重做合同定稿(plans/phase-1-ui-rebuild.md,W1 硬 bug →
  W1b 离屏自检工具 → W2 组件层 → W3~W9 逐页 → W10 收尾,目标 L2,验收 = 逐页对照
  briefs/111 所有者目测 + 逻辑链路零回归)。
- 离屏渲染能力确认(2026-12-12):rune(MIT)调研定调「不移植代码、参考工作流」;
  cpui 官方测试 crate cpui-test 提供无窗口渲染——ADR-0002 采用其做 AI 自检工具(shot)
  与宫格真快照管线,ADR-0001 的快照降级项升级;调研沉淀 research/04,
  research/02「无离屏渲染」结论已修正。

### Fixed

- 真实窗口启动 panic(2026-12-12):`InlineCode` 的默认键位写成 `mod-backquote`,cpui 键名表里
  没有该名(`Shortcut::parse` 只认命名键表与单字符),`Keymap::bind` 在 debug 构建直接
  `debug_assert` panic——表现为双击启动闪退。改为 `` mod-` ``;配置里的坏键位覆盖改为忽略
  (原版「坏键位不崩」口径),不再 debug 断言。离屏 shot 不解析 keymap,所以此前未暴露。
- Phase-1 W1 硬 bug(2026-12-12):双标题栏——`Options::integrated_title_bar` 仅 macOS 生效,
  Windows 改用 `decorations(false)` + 已就位的自绘顶栏/窗口按钮,系统标题栏消失;
  预览多行段落文字重叠——根因是段落容器 `.h(LINE_HEIGHT)` 定高,改由 `rich_text.line_height(26)`
  自动换行长高;窗口标题误用 `ui.title`(会画成页面顶部大标题)改 `ui.set_title`,且标题只显示
  文件名而非全路径。cpui 用法核实结论沉淀 research/02 §3 纪律 10/11。

- 治理对齐(2026-12-12):T2 治理体系装机——standards 00~10、.agents 交接中枢、ADR 制、
  Phase/Q 双轨看板、UI 视觉基准与页面清单、check-size/check-secrets 执行器;
  工作方式立规「先设计文档后代码」。UI 验收未过的差距审计沉淀 research/03。

- M3 翻译闭环:全文与窗口化翻译、N 路并发 + 按序回填、流式进度、中断与失败重试、
  块哈希缓存(作用域隔离)、免费源(Microsoft/Google)与 mock 演示引擎、导出 `.zh.md`。
- M4 渲染:Markdown 基础渲染(标题/段落/列表/引用/代码块/表格/本地图片/
  frontmatter)、逐段对照虚拟列表(翻译此段)、源码/分栏/单栏三布局、明暗文档主题。
- M5 设置页:通用/外观/翻译/代理/快捷键/关于;provider 基座管理与默认模型;
  语言与主题即时切换。
- M6 宫格:目录栈下钻 + 卡片网格 + 右键菜单同源;通知层 toast 化。

- M0 骨架:Rust workspace(eight members)、逻辑层五 crate 自 Aimio v0.1.4 迁入
  (aimio-md / aimio-translate / aimio-config / aimio-i18n / aimio-update)、xtask。
- 应用身份隔离:配置目录 `%APPDATA%\Aimio-MD`(XDG:`aimio-md`)、环境变量前缀
  `AIMIO_MD_*`、bin 产物 `aimio-md.exe`;与原 Aimio 可并存。
- UI 层 `crates/aimio-app`:cpui 0.3(CPU 渲染)窗口空壳——1400×900、自绘标题栏。
- 工程规范 `AGENTS.md`(分层红线 / 600 行上限 / 原子写 / 门禁 / 许可证边界)。
- `docs/`:文档地图、架构说明、路线图看板、ADR-0001(cpui 换栈决策)。
