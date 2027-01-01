# 工作上下文交接卡

- 更新：2027-01-01（会话主题：Phase-30 Markdown 笔记方言 M1/M2/M3 实现）

## 当前状态（对照 roadmap 看板）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.5（已发布，Release workflow 成功）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- 分支：当前 `phase-30-markdown-dialects`（自 `main` `8a8f921` 新开，已有 M1 `4ce37be`、M2 `5dd1af4`、M3 提交）；`main` 已含 Phase-29 + Q-252 + Phase-30 规划文档 + v0.1.5 发布提交 + CI 记录 `f5c6a43`。
- `main` CI：`53097830045` 首次 FAIL 于 `aimio-platform` 既有命名管道测试 `a_path_sent_over_the_pipe_reaches_the_listener_and_survives_empty_connections`（CI runner 上 `rx.recv_timeout(2s)` 超时，本地全量通过）；rerun success；最新 CI `53099813637` success。判定既有测试偶发超时（Flaky），已登记 backlog。
- 当前安装版（本地）：`dist/aimio-0.1.5-setup.exe` 8,850,397 B（2027-01-01 13:59:23，sha256 `c70bf18650c77d01a631aa1bcee9da36aecbc796b870510b8d8ac03704443553`）；`target/release/aimio.exe` 24,346,112 B（13:58:54）。GitHub Release v0.1.5 资产为 CI 构建：`aimio-0.1.5-setup.exe` 8,847,314 B（digest `sha256:ea9bdea042c4b1d8f28e1362e55418338f054f70cad46d4447fc5515d81f053b`）。

## 本轮完成了什么（2027-01-01）

1. **Phase-30 规划落盘（所有者三轮 grilling 定稿，确认）**：方案 `docs/design/plans/phase-30-markdown-dialects.md`、设计稿 `docs/design/specs/phase-30/00-markdown-dialects.md`（提交 `fdbd013`）；矩阵台账行、roadmap 已更新。范围：B4 WikiLink、B5 Obsidian 图片嵌入（仅图片含宽度）、B6 行内标签（仅样式）、B2 `[TOC]`（独占段落任意位置）、CJK 定界符 A3；不做 B3/B8/文档嵌入。
2. **v0.1.5 发布**：合并 `phase-29-unified-source-truth` 到 `main`（ff）；版本 0.1.4→0.1.5；本地门禁全绿（1578/0/1）；GitHub Release [Aimio v0.1.5](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.5) 已创建；main CI 记录 `f5c6a43`。
3. **Phase-30 M1 落地（提交 `4ce37be`）**：L1 行内笔记方言归一（`InlineNode::WikiLink{target,alias,anchor}`、`wiki_link_label`、`InlineSource::Text` 映射模型偏移；Obsidian 图片嵌入归一到 `Image` + `ImageSizing::Px`；行内标签 `TextStyle.tag` 样式位）；`[TOC]` 独占纯文本段落归一为 `BlockFamily::TableOfContents`/`LayoutFamily::TableOfContents`；`query::marker_reveal_ranges` 返回方言整段源区间；`tests/phase30_dialect.rs` 8 条。未改 parse `NodeKind`/document 模型。shortcut：转义 `\#` 在 RichText 文本已去反斜杠，L1 暂无法区分转义标签，M4 接源映射修正。
4. **Phase-30 M2 落地（提交 `5dd1af4`）**：`aimio-workspace::links` 新增 `WikiTarget { Anchor, Document, Missing }`、`resolve_wiki_link`、`resolve_wiki_image`（安全拒绝矩阵、canonicalize 前缀校验、词法规范化、精确→ASCII 忽略大小写、同目录优先→相对路径字典序）；`heading_slugs` 下沉 `aimio-markdown::parse::outline` + `TocEntry`/`toc_entries`；workspace 重导出保持 API；单测 +4。
5. **Phase-30 M3 落地（本轮，已提交）**：
   - `note_dialect.rs` 上移为 crate 顶层（semantic 与导出共用）；`document/toc.rs` 新增 `[TOC]` 识别/`doc_toc_entries`/`doc_toc_signature`；`semantic::fill_toc_entries` 在整篇投影与块级/窗口缓存路径填入条目。
   - `render/colors.rs` 新增 `tag`/`tag_bg`（标签前景/底色）与 `wiki_missing`（缺失态前景）；`inline_spans.rs` 接入；内部链接与 TOC 条目沿用 `colors.link`。
   - 缺失态契约：`typeset::UiState.wiki: HashMap<String, WikiLinkStatus>`（键 = `wiki_link_href` 编码 `[[target#anchor]]`；`WikiLinkStatus { Resolved, Missing }`，默认 `Resolved`）；`UiState::wiki_status`；`BlockCacheKey.wiki` + `EstimateKey.wiki` + `ui_signature` 含解析表签名（缺失态变化只失效受影响块）；WikiLink 经既有 `Item::Link`/`HitRegion::Link`（url=`[[target#anchor]]`）。
   - L3：`LayoutFamily::TableOfContents { entries }` 由 `layout_toc` 排大纲列表（缩进 `level - 1`、`Item::Text` + `Item::Link` url=`#slug`，无标题空块零高）；`BlockCacheKey.toc`/`EstimateKey.toc` 含大纲签名；`cache_estimate` 按条目数估高；M1 段落占位移除。嵌入图宽验证（120px→120×60）。
   - 标记显隐：`inline_markup` `RevealFlags.markup`/`RunState.markup` + `inline_flat.FlatInline.markup`（开/闭标记，含键去重）；Shown/reveal 时合成原语法 `[[target#anchor|`/`]]`，Hidden 只显别名/目标。
   - 导出：新增 `document/export_dialect.rs`（`export_text.rs` 调用），可读文本展开 WikiLink（显示文字）/嵌入（target）/`[TOC]`（按层级缩进条目）；HTML `<a class="wikilink" href="target.md#anchor">`、`<img src alt width>`、`<span class="tag">#tag</span>`、`<nav class="toc"><ul><li class="toc-depth-N"><a href="#slug">…</a></li></ul></nav>`；Markdown 往返保留原方言。
   - 测试：`phase30_dialect.rs` 新增 5 条（共 13 条）+ `m3_image_pipeline.rs` 嵌入图宽 1 条；全量工作区测试、fmt、clippy `-D warnings`、check-size、check-secrets、govern verify 通过。

## 下一步（按优先级）

1. （低优先）修 `aimio-platform` 命名管道测试在 CI runner 上偶发超时：加长/重试 `recv_timeout(2s)` 或先等监听就绪（已登记 backlog）。
2. **Phase-30 M4 App 交互与编辑同源**（分支 `phase-30-markdown-dialects`）：
   - App 在布局前用 `aimio-workspace::{resolve_wiki_link, resolve_wiki_image, WikiTarget}` 批量解析本文档全部 WikiLink 填入 `UiState.wiki`（键 `wiki_link_href`/`[[target#anchor]]`，`Missing` → `WikiLinkStatus::Missing`）；工作区文件表变化时重算（窗口键 `ui_signature` 已含解析表签名）。
   - 链接点击路由：`LinkClick::Link(url)` 中 `[[...]]` 前缀分流到工作区解析（`Document` → 打开文档并跳锚点；`Anchor` → 同文档滚动/`jump_geometry`；`Missing` → 不跳转、i18n「未找到」提示，不新建写盘）；编辑页沿用 Ctrl+单击、阅读页既有链接规则。
   - TOC 条目点击（`HitRegion::Link` url=`#slug`）走现有 anchor 跳转；验证编辑页/阅读页同源几何与双击源码卡。
   - 修复转义 `\#` 标签 shortcut（按源字节判定，M1 遗留）。
   - 补 i18n 文案键、Harness 测试、结构守卫（App 零业务逻辑）。
3. **Phase-30 M5 CJK A3**：小实验 + 修复 + 等价矩阵（1420 基线）全量回归，破坏面不可接受则回退并报所有者。
4. **Phase-30 M6**：全量门禁、阶段报告 `specs/phase-30/report.md`、所有者走查、安装版重建（0.1.5 不升）。
5. 每个里程碑后小步提交；验收走所有者实机走查。

## 未决问题

- 无（CJK A3 若小实验破坏等价矩阵不可接受 → 回退并报所有者，设计稿已定）。

## 关键提醒

- 调研 44 有两条过时：B7 上下标、A2 CJK 补充强调已由 Q-241 F1/F2 在 `parse/dialect.rs::split_dialect` 落地；本轮只余 A3。
- Phase-30 矩阵台账行在 `specs/phase-12/02-syntax-coverage-matrix.md`（M1/M2/M3 状态已同步；M4/M5 完成后再更新）。
- Phase-30 实现注记：方言识别在 L1（`note_dialect.rs`），未改 parse NodeKind / document 模型；行内标签用 `TextStyle.tag` 样式位（非独立节点）；`[TOC]` 识别为 `BlockFamily::TableOfContents`，M3 已换大纲列表块；缺失态契约 `UiState.wiki`（M3），App 注入在 M4；shortcut：转义 `\#` 标签 L1 暂无法区分（M4 修）。
- 测试基线：Phase-30 M1 后全量 1589/0/1，M2 后 1593/0/1，M3 后全量 **1601 passed / 0 failed / 1 ignored**（fmt、clippy `-D warnings`、check-size 通过含 1 项活文档软上限提醒、check-secrets、govern verify 全绿）。
