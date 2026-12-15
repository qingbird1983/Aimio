# Phase 3:Markdown 能力升级

- 状态:定稿(2026-12-15 所有者确认)
- 日期:2026-12-15
- 关联:[00-roadmap.md](../roadmap/00-roadmap.md) §1 · [ADR-0001](../adr/ADR-0001-cpui-replatform.md) · [ADR-0003](../adr/ADR-0003-markdown-rendering-upgrade.md) · [research/11](../research/11-markdown-rendering-baseline.md) · [architecture/02-app-modules](../../architecture/02-app-modules.md) · [standards/02 附录 A](../standards/02-coding.md) · [standards/10](../standards/10-ui-delivery.md) · [phase-2 合同](phase-2-motion-kit.md)
- 何时读:接手 Phase-3 工作、开工任一工作单元前、改动 preview / aimio-md 渲染时

## 1. 目标

把预览的 Markdown 能力从基础版补齐到原版 Aimio v0.1.4 基线(代码高亮 / 公式 / Mermaid /
HTML 白名单 / 远程图片与 SVG·GIF / 脚注与引用解析),并加五项体验增强(代码块行号·复制·折行↔横滚、
表格宽表横滚、图片 lightbox、`==高亮==`),按「块分发器 + 环节模块」渐进拆分渲染层。

- 给谁用:阅读含代码、公式、图表、表格、HTML 片段与在线图片的 Markdown 文档的用户;
  需要维持渲染层可替换的开发者。
- 解决什么问题:当前预览只有基础块级渲染——代码块纯 mono 无高亮、公式与 Mermaid 退化为源码、
  HTML 按等宽原文显示、SVG / 远程图片只显示占位、`LinkReference` / `ImageReference` /
  `FootnoteReference` 未解析、`==高亮==` 不生效;长代码、宽表、图片查看缺交互。

## 2. 范围

### 做

| # | 工作单元 | 内容 | 完成判据 |
|---|---|---|---|
| W0 | 地基 | ① `preview/` 按 [02-app-modules](../../architecture/02-app-modules.md) 目标态拆块分发器 + 环节模块(code / math / mermaid / html / image / footnote),不改行为、不新增 crate;② `aimio-md` 扩展:开启 math 构造、`==高亮==` 行内标记(保留原文偏移与块切分/哈希键)、脚注与引用定义解析;③ 新依赖登记 standards/02 附录 A + ADR-0003;④ `xtask` 生成全块样本文档(公式 / 图表 / HTML / 脚注 / 引用式链接 / 长代码 / 宽表 / `==高亮==` / SVG·GIF / 远程图)与离屏基准;⑤ `md_window` 高度估计扩展 | 分发器 + 环节模块落位;解析扩展有单测且旧渲染测试全绿;依赖准入表与 ADR 登记;样本文档可生成、shot 离屏可渲染;既有门禁全绿 |
| W1 | 代码块 | ① tree-sitter + 8 grammar(markdown / javascript / typescript / python / rust / bash / sequel / json;未知语言纯文本)高亮,spans 按块缓存转 `rich_text`;② 自建亮/暗语法高亮 token 表(参考原版默认 HighlightTheme + 飞书配色);③ 代码块标题栏:语言标签 + 悬停复制按钮(复制纯代码不含围栏,成功变勾)+ 折行↔横滚切换;④ 2 行及以上显示行号(不进入复制内容);⑤ 默认软折行(对齐原版),可切换横滚,切换状态按块会话内记忆(不改配置 schema) | 8 语言高亮 + 未知语言回退;行号/复制/切换/标签行为单测 + 离屏 shot;长代码块性能不回退;既有代码块渲染零回归;高亮 token 经所有者实机目测定稿 |
| W2 | 公式 | ① 移植原版 math 模块: `katex-rs` + `quick-xml` 解析,quiet-md katex.css 布局引擎改接 cpui 自绘(文本 / 边框 / 路径);② 20 个 KaTeX 字体随包加载;③ 块级(居中、18px)与行内(16px,不撑行高);④ 失败回退:块级显示源码、行内回退原文;⑤ 公式布局结果缓存(源码 + 样式) | 块级/行内公式样本渲染正确;失败回退可见;缓存/后台不破坏帧预算;单测 + shot + 所有者实机目测;KaTeX 字体许可核对并保留声明 |
| W3 | Mermaid + 图片 | ① 迁入原版 vendored `pele-rs 0.6`(13 类图 → SVG) + `resvg` 栅格化位图(`Bitmap::from_rgba`);后台线程 + 按源码/亮暗/宽度(320..820 步进)缓存;失败显示错误原因 + 源码;缩略/快照仍显示代码块文字;② 本地 SVG 图片用 resvg 栅格化;③ GIF 用 `gif` 解码首帧;④ 远程图片:`aimio-update` 新增下载模块(复用 ureq 与代理检测;20s / 5 重定向 / 20MB 上限;仅 http/https),磁盘缓存 `<cache>/remote-images/<hash>.img` 原子写、30 天未用清理、200MB LRU、残片清理、会话去重失败不重试;进入可见块触发下载,完成唤醒重绘;alt 题注 | 13 类图样本可渲染(明暗/宽度缓存生效);SVG/GIF 本地可显示;远程图片真实下载与代理链路经实机验证;失败/超限/非 http(s) 有测试;网络红线不变(只在 aimio-update);单测 + shot + 所有者实机目测 |
| W4 | HTML + 脚注/引用 +`==高亮==` | ① HTML 白名单:手写扫描器 + 子集标签(div/p/span/details/summary 透传 align 且展开显示、h1-h6、img/picture 暗色源、a、br、hr;kbd 等常用行内),注释丢弃、未知标签保留文字、不执行 CSS/脚本;② 脚注:上标编号链接 + 文末编号定义 + `↩` 回链 + 点击滚动定位;③ `LinkReference` / `ImageReference` 解析 Definition 渲染,`Definition` 块不直接显示;④ `==高亮==` 行内高亮(亮/暗底色 token),保留原文偏移 | 白名单各标签/align/picture 暗色源/未知标签行为有单测;脚注上标+回链+跳转可用;引用式链接/图片渲染正确;`==高亮==` 与翻译切分/缓存键零回归;单测 + shot + 所有者实机目测 |
| W5 | 表格 + lightbox | ① 表格单元格行内富文本(粗/斜/删/码/链接);列宽按内容比例 + GFM 对齐;宽表容器横向滚动、不压缩裁切;表头底色/圆角对齐原版;② 图片遮罩层 lightbox:点击块级图片(本地/SVG/远程)打开全窗遮罩居中;Esc / 点遮罩 / 关闭按钮退出;滚轮 + 按钮缩放 1x~3x;放大后可拖动平移;不新开窗口 | 富文本单元格/列宽/对齐/宽表横滚有布局测试;lightbox 打开/关闭/缩放/平移行为测试 + shot;既有表格与图片测试零回归;所有者实机目测 |

> 实施顺序:W0 → W1 → W2 → W3 → W4 → W5。每单元完成后过门禁并按其完成判据自验;
> UI 项(W1 配色、W2、W3、W4、W5)过 standards/10 交付循环(所有者实机目测)。
> **收缩预案(所有者确认)**:核心优先——W0 + 代码块 + 公式 + 表格 + 脚注/引用 + `==高亮==` 必须完成;
> Mermaid、远程图片与 SVG·GIF、HTML 白名单、图片 lightbox 若超预期可按批次顺延记 backlog
> (每批完成仍独立验收并记入 report,不静默跳过)。

### 不做(明确排除;纳入须先修订本合同并经所有者确认,架构级影响另按 adr/README 立 ADR)

- 编辑器(源码视图)行号与语法高亮——本轮不做,记 backlog(需自建富编辑器或改 cpui textarea)。
- 任务列表勾选回写、表格复制、GIF 动画播放、文内标题锚点跳转/相对路径 Markdown 链接——记 backlog。
- 嵌套有序列表第二层起字母编号(原版 gpui-kit 固定行为,已知差异;本仓保留数字编号)。
- 替换 markdown-rs 解析库;引入 plinth-markdown / plinth-typeset;自建整篇排版引擎;新增 crate。
- 改配置 schema(代码块折行↔横滚状态只在会话内按块记忆);把网络放进 aimio-app(红线不变)。
- 发布准备、Q-098、项目仓库管理场景与其余既有 backlog;Phase-1/Phase-2 已验收行为回归零容忍。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 保留解析与窗口化,渐进拆分 | `aimio-md` 继续用 markdown-rs AST;`preview/` 拆块分发器 + 环节模块,复用 `md_window` 窗口化与行内 runs | 复用已验收的性能与渲染基座;plinth-typeset 强耦合 plinth-render::Frame,替换成本高 |
| 公式/图表来源对齐原版 | 公式移植原版 math 模块(katex-rs + katex.css 引擎 + KaTeX 字体);Mermaid 迁入原版 vendored pele-rs,cpui 无 SVG 渲染故用 resvg 栅格化为位图 | 原版基线已实现且自家代码可迁;resvg 同时填补本地 SVG 图片;新依赖登记 ADR-0003 + 附录 A |
| 新增块必须缓存 + 可后台 | 高亮 spans / 公式布局 / Mermaid 位图 / 图片按内容哈希缓存;图表与远程图片走后台线程 + `ui.waker()`;扩展 `md_window::estimate` | cpui immediate-mode 每帧重排;守 research/05 的 16.7ms 预算与 10 万字文档性能 |
| 远程图片归位逻辑层 | `aimio-update` 新增下载模块(复用 ureq 与代理检测),`aimio-app` 只消费位图;缓存路径/上限/原子写 | 网络红线只在 translate/update;原版 `image_agent` 逻辑可迁入 |
| 体验增强规格由所有者逐项确认 | 代码块默认软折行 + 按块切横滚、≥2 行行号不进复制、复制纯代码成功变勾;表格富文本 + 宽表横滚;lightbox 1x~3x;`==高亮==` 保持原文偏移 | 原版没有的新特性,先定规格再实现;不扩配置 schema |
| 视觉基准自建 + 目测定稿 | 语法高亮 token 与 `==高亮==` 底色在 `document_theme` 建亮/暗两套,参考原版 HighlightTheme + 飞书配色;新增 UI 走 standards/10 | 原版没有对应色板(文档漂移),先出实现版由所有者目测锁定 |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Phase-3 合同 | 本文件(W0~W5 工作单元) | 各单元门禁 + 完成判据 + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W0 | 分发器 + 环节模块 / 解析扩展 / 依赖登记 + ADR / 样本与基准 | 单测 + 旧测试全绿 + 门禁 | [roadmap §1](../roadmap/00-roadmap.md) |
| W1 | 代码高亮 + 代码块增强 + 高亮 token 表 | 单测 + shot + 性能守卫 + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W2 | 公式渲染(块级/行内) | 单测 + shot + 目测 + 帧预算 | [roadmap §1](../roadmap/00-roadmap.md) |
| W3 | Mermaid + SVG/GIF + 远程图片 | 单测 + shot + 真机下载/代理 + 目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W4 | HTML 白名单 + 脚注/引用 + `==高亮==` | 单测 + shot + 翻译切分零回归 + 目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W5 | 表格富文本/宽表横滚 + 图片 lightbox | 布局测试 + shot + 目测 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

> 逐条可执行;验收结果如实记录(passed / failed / skipped / not run,不混用)。
> 阶段报告写 `docs/design/specs/phase-3/report.md`。

- [ ] A1(一票否决)门禁:`cargo fmt --check` / `clippy --workspace --all-targets -D warnings` /
      `cargo check --workspace --all-targets` / `cargo test --workspace --locked` /
      `bash scripts/check-size` / `bash scripts/check-secrets` 全绿。
- [ ] A2 W0 地基:`preview/` 为分发器 + 环节模块且既有渲染行为零回归;`aimio-md` 的 math /
      `==高亮==` / 脚注与引用解析有单测且块切分/哈希键与原文偏移不漂移;
      ADR-0003 + standards/02 附录 A 登记完成;样本文档可生成并可离屏渲染。
- [ ] A3 W1 代码块:8 语言高亮 + 未知语言回退;2 行及以上行号不进复制;复制纯代码成功态;
      默认软折行 + 横滚切换且按块会话内记忆;语言标签;高亮 token 表经所有者实机目测定稿;
      长代码块性能不回退。
- [ ] A4 W2 公式:块级/行内渲染正确、失败回退可见、字体随包加载、许可声明核对保留;
      单测 + shot + 所有者实机目测;长文档帧预算不回归。
- [ ] A5 W3 Mermaid + 图片:13 类图样本渲染(宽度/明暗缓存生效、失败显示原因 + 源码);
      本地 SVG 栅格化与 GIF 首帧;远程图片经 aimio-update 真实下载、磁盘缓存上限/清理/
      代理链路经实机验证;非 http(s)/超限/失败路径有测试;网络红线不变。
- [ ] A6 W4 HTML/脚注/引用/`==高亮==`:白名单标签、align 传播、picture 暗色源、未知标签保文字、
      不执行 CSS/脚本;脚注上标 + 文末定义 + `↩` 回链 + 点击滚动;引用式链接/图片解析正确;
      `==高亮==` 样式正确且翻译切分/缓存零回归;单测 + shot + 所有者实机目测。
- [ ] A7 W5 表格 + lightbox:单元格富文本、列宽与对齐、宽表横滚不裁切;lightbox 打开/关闭
      (Esc/遮罩/按钮)、滚轮与按钮 1x~3x 缩放、放大后拖动平移;布局测试 + shot + 所有者实机目测。
- [ ] A8(一票否决)回归:既有预览 / 译文 / 分屏 / 宫格快照 / 编辑 / 翻译链路零回归;
      长文档(10 万字)离屏性能基准记录对比,不破 16.7ms 帧预算;翻译块切分与缓存键不因解析扩展漂移。
- [ ] A9 文档同步:architecture/02-app-modules 目录树与现状、architecture/overview 差异清单、
      research/11、ADR-0003 与 INDEX、standards/02 附录 A、pages.md 预览等级、CHANGELOG、
      CONTEXT、阶段报告 `specs/phase-3/report.md` 定稿;若发生收缩顺延,backlog 与报告如实登记。

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| KaTeX 字体许可不一致(原版文档写 OFL 1.1、仓内 LICENSE 写 MIT) | 风险 | 实施前向上游 KaTeX 核对,随字体保留正确许可声明并在附录 A 记录 |
| 新依赖与 vendored 体量(tree-sitter 家族 / pele-rs / resvg)增大构建与供应链面 | 风险 | 先登记附录 A + ADR-0003;resvg 同时服务 Mermaid 与 SVG 图片;版本锁定入 Cargo.lock;保留 NOTICE |
| immediate-mode 新增块每帧成本 / 首次栅格化卡顿 | 风险 | 内容哈希缓存 + 后台线程 + `ui.waker()`;扩展 `md_window::estimate`;perf 基准守卫 16.7ms;必要时只渲染可见块 |
| cpui 能力缺口(表格富文本/横滚、canvas 文本/路径自绘、文本复制到剪贴板) | 风险 | 实施前 spike;缺 API 按 research/02 §5 走本地小补丁(不改公开 API),并记录 |
| 远程图片网络与缓存安全(协议/大小/重定向/路径) | 风险 | 仅 http/https、20s / 5 重定向 / 20MB 上限、哈希文件名 + 原子写、清理策略、失败不重试;逻辑只在 aimio-update |
| 范围大(基线 + 体验增强) | 风险 | 按价值分批 W0~W5;核心优先收缩预案(Q15);每批独立验收,顺延项记 backlog |
| 新增 UI 视觉(高亮色、lightbox)无原版基准 | 风险 | 自建亮/暗 token 表,先实现后由所有者实机目测定稿;走 standards/10 交付循环 |
| 原版文档与实现存在漂移(syntect→tree-sitter、resvg、同步 Mermaid、飞书色) | 风险 | 以 research/11 的实现事实为准;方案与验收按实现口径 |
