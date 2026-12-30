# 会话交接接口

- 更新：2026-12-30 · 会话主题：**Markdown 语法覆盖盘点（research 44）与 Q-240 立项，规划轮未改代码** · 分支 `main`
- 下一轮首项：**Q-240 语法覆盖修复批**（roadmap §1.1 已建行）：A1 行内公式 `$` 误吞中文正文、B1 可折叠 Callout `-`/`+`、B9 diff 语法高亮、C1 frontmatter 嵌套/列表展开失真、C2 行内 HTML `span style` 颜色；明细与修法方向见 [research/44](../docs/design/research/44-syntax-coverage-inventory.md)。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- Q-239（审计 43 修复）已封存；侧栏彩标微调已封存（详见上轮交接与 roadmap）。
- **语法覆盖盘点结论（research 44，2026-12-30）**：自测档 `briefs/testdata/markdown-full-self-test.md`（所有者本地输入区）约 60 语法点，已覆盖 ~45（CommonMark+GFM 主体/公式环境/Mermaid/图片 6+ 写法/锚点 slug 全过），缺口 15 点分级：A 行为错误 3（`$` 误吞、CJK 定界符两向）、B 语法缺失 9（可折叠 Callout、`[TOC]`、定义列表、WikiLink、嵌入、行内标签、原生上下标、Emoji 短码、diff 高亮）、C 显示质量 3（frontmatter 嵌套失真、span color、CLI export 简化）。
- **待所有者裁决**（backlog §3.1 已登记 ⏳）：笔记方言批（B2~B8 范围与深度）、CJK 标点定界符方言（是否偏离 CommonMark，裁决后先小实验跑等价矩阵）。

## 关键实现事实（下一轮排查/续作用）

- **判定口径（重要）**：CLI `aimio-core export --to html` 是**简化出口**——引用式链接 href 输出 `#ref-…` 占位、引用式图片字面、HTML 注释泄漏；判定语法覆盖一律以 `parse`/`document`/`layout`（看 `media_requests`）+ semantic 源码为准。引用式图片在真实管线是正确解析的（layout 产出 media_request），UI 不受 C3 影响。
- **Q-240 修法定位速查**：A1 修行内公式起止边界（semantic/inline 公式入口，开 `$` 后非空白/闭 `$` 前非空白）；B1 修 `document/callout.rs:46 parse_head`（只解析 `[!KIND] 标题`，不认 `-`/`+`，需扩 fold 属性+标题栏交互）；B9 修 `render/highlight/lexer/mod.rs:226`（diff_lines 分支未启用，语言表无 diff）；C1 修 `document/meta.rs:123 frontmatter_summary`（只取 title 行）与 `typeset/blocks.rs:236`（逐行 `split_once(':')`，列表项无 `:` 整行丢弃、嵌套缩进丢失）；C2 修 `semantic/html/`（无 color→样式令牌处理，`<mark>/<kbd>/<u>/<sup>/<sub>` 已 ✓）。
- **盘点方法（可复用）**：`aimio-core parse --input <md> --format json` 输出全 AST（块类型统计脚本思路见 git 历史；临时脚本未入库）；55 个最小片段逐点跑 parse+export 对照。代码块 parse 层类型名是 `code`、块公式是 `math`（非 code_block/math_block）；引用定义是 `definition`；callout 在 parse 层仍是 `blockquote`（semantic 层才归一）。
- TeX 环境已支持：aligned/cases/dcases/rcases/bmatrix/align/alignat/split/eqnarray/flalign（`tex/parser/command.rs:304-359`）；页内锚点走 GitHub slug（`workspace/links.rs follow_document_link → heading_slugs`）。
- 既有速查：`cargo test` temp PermissionDenied 时 TEMP/TMP 指仓库内 `target-scratch`；**不要**自动启动 Aimio GUI 或桌面 bat；Bash 工具 heredoc 反斜杠坑（写含 `\` 内容一律 Edit/Write 工具）。

## 自验（2026-12-30，盘点规划轮）

- **not run**：全量测试（未改代码，仅文档与 roadmap；临时片段实测在 research 44 记录）。
- 文档改动：新增 `docs/design/research/44-syntax-coverage-inventory.md`；roadmap §1.1 建 Q-240 行 + §3.1 登记 3 条 ⏳/未实现；CONTEXT 重写。
- `tmp/coverage/` 盘点临时脚本与片段已清理。

## 风险 / 待留意

- CJK 定界符（A2/A3）是规范 vs 中文体验的裁决项：若所有者选择做方言，必须先跑全量等价矩阵评估破坏面（1440 基线中归一等价测试密集），勿直接改。
- 上标 `^..^` 不支持与 `H~2~O` 按 GFM 单波浪删除线是同一族冲突（Pandoc 下标 vs GFM 删除线取哪边）——裁决笔记方言批时一并定。
- IPC overlapped 重写验收关注点、LayoutCache 失效接语言/主题切换点、本机完整性标签坑（`icacls` 排查）、发布链路代理 7897、cpui 快照补丁 13 文件（按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放）、安装版构建后清理 `target/`——均为长期有效注意事项。
