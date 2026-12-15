# 11-Markdown 渲染基线与升级参考

- 状态:定稿
- 日期:2026-12-15
- 关联:[ADR-0001](../adr/ADR-0001-cpui-replatform.md) · [ADR-0003](../adr/ADR-0003-markdown-rendering-upgrade.md) · [Phase-3 合同](../plans/phase-3-markdown-upgrade.md) · [02 cpui 能力](02-cpui-capability.md)

## 背景与问题

ADR-0001 把 KaTeX / Mermaid / HTML 白名单 / 远程图片 / tree-sitter 高亮列为已知降级,
留待「渲染升级阶段」。Phase-3 启动前需要查清三件事:

1. 原版 Aimio(v0.1.4)的 Markdown 能力基线到底做到什么程度(含文档与实现的漂移);
2. 参考项目 plinth(Apache-2.0)有哪些可复用、哪些不宜搬;
3. 本仓 `preview` 现状与 cpui 能力能否承接,新依赖的许可与体量如何。

## 方法与来源

- 只读源码调研:原版 Aimio 仓(路径见 `local/paths.md`)的应用层与 gpui-kit 0.13 依赖源码;
  plinth 仓(路径见 `local/paths.md`)的 markdown/typeset/syntax/richtext/preview 等 crate;
  本仓 `crates/aimio-md`、`crates/aimio-app/src/preview/`、`crates/aimio-app/Cargo.toml`、`crates/aimio-update/`;
  cpui 仓 `Bitmap` API 与 SVG 相关能力。
- 未运行原版/plinth 程序,未做视觉与性能实测;结论基于源码与 Cargo 清单核对。

## 事实与数据

### 本仓现状(`aimio-app/src/preview/`)

| 项 | 现状 |
|---|---|
| 解析 | `aimio-md` 用 markdown-rs 1.0.0 `ParseOptions::gfm()` + frontmatter;不构造 math 节点(Math/InlineMath 为预留) |
| 块级渲染 | 标题 / 段落 / 列表(任务)/ 引用 / 代码块(纯 mono) / 表格(纯文本单元格)/ 分隔线 / frontmatter 折叠 / 本地图片(png·jpeg·webp·data URL) |
| 行内渲染 | 粗 / 斜 / 删 / 行内码 / 链接;`LinkReference`、`ImageReference`、`FootnoteReference` 只显示原文,未解析 Definition |
| 缺口 | 代码高亮、公式、Mermaid、HTML 白名单、SVG/远程图片、GIF、脚注上标/回链、`==高亮==`、编辑器行号与高亮 |
| 性能基座 | `md_window.rs` 顶层块窗口化已验收(10 万字 24.1→1.3ms/帧,research/05);新增块需扩展高度估计 |

### 原版 Aimio 基线(gpui-kit 0.13)

| 能力 | 原版做法 | 备注 / 漂移 |
|---|---|---|
| 代码高亮 | tree-sitter 0.26/0.27 + markdown/javascript/typescript/python/rust/bash/sequel/json(8 语言,MIT);未知语言纯文本;右上语言标签 | 原版 phase-7 文字写的 syntect + 飞书高亮色已过时;实际用组件默认 HighlightTheme。无行号、无复制按钮、软折行无横滚 |
| 公式 | KaTeX 自绘:`katex-rs 0.3` → `quick-xml` 解析 DOM → 移植 quiet-md 的 katex.css 布局引擎(GPUI 文本/quad/SVG path)→ 随包 20 个 KaTeX 字体(MIT);块级/行内,失败回退源码/原文 | 字体许可原版文档写 OFL 1.1、仓内 LICENSE 写 MIT,需向上游核对 |
| Mermaid | vendored `pele-rs 0.6` 布局输出 SVG,13 类图(flowchart/sequence/class/state/er/gantt/pie/mindmap/journey/timeline/git/quadrantchart/xychart);GPUI 渲染 SVG;同步渲染 + thread_local 缓存 | 原版计划写的 resvg 0.45 栅格化未直接使用;cpui 无 SVG 渲染,需 resvg 栅格化 |
| HTML | 手写扫描器(注释丢弃、div/p/span/details/summary 透传 align、h1-h6、img/picture 暗色源、br/hr)+ gpui-kit 上游 html5ever 子集兜底(kbd、table、列表等) | 注释称「白名单外原样显示」,实际上游兜底会渲染更多;`<kbd>`/`<br>` 行内原版应用层未接管 |
| 脚注 | gpui-kit 0.13 已支持:上标 `#fn-N` 链接 + 文末编号定义 + `↩` 回链 + 点击滚动 | 原版 roadmap 仍挂 backlog(旧记录) |
| 图片 | 本地(GPUI image: png/jpeg/gif/webp/SVG 嗅探)+ 远程(`aimio_update::image_agent`,20s/5 重定向/20MB/代理;`cache/remote-images/<hash>.img` 原子写,30 天/200MB LRU,会话去重失败不重试);只缩小不放大;alt 题注 | 无点击放大/lightbox;`<a>` 包裹图片链接丢弃 |
| 其他 | `==高亮==` 不支持;嵌套有序列表第二层起字母编号(gpui 固定行为,已知差异);任务列表只读不回写;表格无横向滚动(自适应换行) | — |

### plinth 参考(Apache-2.0,可复制须留声明与 NOTICE)

| crate | 体量(.rs 行数) | 可借鉴点 | 不宜直接搬 |
|---|---|---|---|
| plinth-markdown | ~26.8k | 解析 + source map + 增量;公式/Mermaid 前端;HTML 子集;脚注回链 | 与现有 markdown-rs AST 不同源,替换成本大 |
| plinth-typeset | ~19.0k | 输出 Item/LaidBlock 模型、避头尾断行、标点挤压、内容哈希 Memo、分帧预算、大块原位修补 | 强耦合 plinth-render::Frame(harfrust/skrifa/zeno),换 cpui 要适配度量/绘制层 |
| plinth-syntax | ~8.1k | 手写静态规则高亮(68 语言、无外部语法文件)、行首状态缓存、`state_at` 分帧预算、语言检测 | 非语义级,视觉/配色需自定;若本轮采用 tree-sitter 则不引 |
| plinth-preview | ~19.9k | 图片 probe/缩放/多尺寸缓存、SVG 自实现解析(~4.5k 行)、表格横向 Scroller | SVG 解析器体量大;本轮用 resvg 覆盖 |
| plinth-richtext / editor | ~18.3k / ~29.6k | 增量重排、坐标↔原文映射思路 | 与 plinth-render 强耦合,不适合搬 |

- 公式/图表:plinth 为自实现(LaTeX 子集 ~2.3k 行 + 排版 ~1k;Mermaid 14 类图手写布局 ~5k 行),
  均需适配 cpui;类型/覆盖与原版基线不同。

### cpui 与许可事实

- cpui `Bitmap::from_rgba(w, h, rgba)` 可用(我们自己解码/栅格化后直接构造位图,无需 PNG 编码);
  cpui 无 SVG 渲染、无 Markdown 渲染,自带解码仅 png/jpeg/webp(features)。
- 本仓 `aimio-update` 依赖 `ureq`/`serde_json`/`sha2`,尚无图片下载模块;网络红线:只在 translate/update。
- 许可:tree-sitter 及 grammars(MIT)、katex-rs(MIT)、quick-xml(MIT)、pele-rs(MIT OR Apache-2.0 OR
  BSD-3-Clause OR 0BSD)、resvg(Apache-2.0 OR MIT)、gif(MIT/Apache-2.0)、KaTeX 字体(上游为 OFL 1.1,
  原版仓内 LICENSE 写 MIT,需核对并随资产保留正确声明)。Winc 为 GPL-3.0,只读学习不复制。

## 结论

1. 原版基线 = tree-sitter 8 语言高亮 + KaTeX 自绘 + pele-rs Mermaid + 手写/上游 HTML 子集 +
   远程图片缓存 + 脚注上标/回链;其文档存在 4 处漂移,方案以实现为准。
2. plinth 最有价值的是解析/排版输出模型与语言规则思路,但整搬需要替换度量/绘制层;
   保留现有 markdown-rs AST 与 `md_view` 的渐进路线风险更低。
3. 复刻公式/图表应复用原版自家实现与 vendored pele-rs;cpui 侧新增依赖集中为 tree-sitter 家族、
   katex-rs/quick-xml、resvg、gif,均宽松许可;KaTeX 字体许可需实施前核准。

## 对本项目的影响

- 支撑 [ADR-0003](../adr/ADR-0003-markdown-rendering-upgrade.md) 的路线决策与
  [Phase-3 合同](../plans/phase-3-markdown-upgrade.md) 的 W0~W5 范围。
- 新依赖先登记 `standards/02` 附录 A;公式/图表/远程图片需走后台线程与内容哈希缓存,
  保持 `research/05` 的帧预算与现有窗口化不回归。

## 更新记录

- 2026-12-15:初稿(原版基线 / plinth 参考 / 本仓现状 / cpui 与许可核对)
- 2026-12-15:路线修订:Phase-3 改走自研/适配(见 [ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md) 与 [research/12](12-ArcMD与cpui渲染适配评估.md));本文事实保留作基线记录
