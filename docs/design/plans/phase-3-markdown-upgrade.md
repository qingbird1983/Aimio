# Phase 3:Markdown 能力升级(自研/适配路线)

- 状态:定稿(2026-12-15 所有者确认;自研修订版,取代原依赖路线)
- 日期:2026-12-15
- 关联:[00-roadmap.md](../roadmap/00-roadmap.md) §1 · [ADR-0004](../adr/ADR-0004-self-built-markdown-upgrade.md)(取代 [ADR-0003](../adr/ADR-0003-markdown-rendering-upgrade.md)) · [ADR-0001](../adr/ADR-0001-cpui-replatform.md) · [research/11](../research/11-markdown-rendering-baseline.md) · [research/12](../research/12-ArcMD与cpui渲染适配评估.md) · [architecture/02-app-modules](../../architecture/02-app-modules.md) · [standards/02 附录 A](../standards/02-coding.md) · [standards/03](../standards/03-security.md) · [standards/10](../standards/10-ui-delivery.md) · [phase-2 合同](phase-2-motion-kit.md)
- 何时读:接手 Phase-3 工作、开工任一工作单元前、改动 preview / aimio-md 渲染与排版时

## 1. 目标

项目定位与原版 UI 设计已复刻完成;本轮**功能加强不跟原版走**,以 **cpui 原生能力 + 自研/适配** 为主:
把预览的 Markdown 能力升级到可用且清晰(doc 排版对齐 ArcMD/Quiet.md 规格),补齐代码高亮、
公式、Mermaid、HTML 白名单、图片(SVG 子集/GIF/远程)、脚注与引用解析、`==高亮==`、
表格富文本/宽表横滚、图片 lightbox;按「块分发器 + 环节模块」渐进拆分渲染层。

- 给谁用:阅读含代码、公式、图表、表格、HTML 片段与在线图片的 Markdown 文档的用户;
  需要能随时改动任意块的样式的开发者/所有者。
- 解决什么问题:当前预览只有基础块级渲染——代码块纯 mono 无高亮、公式与 Mermaid 退化为源码、
  HTML 按等宽原文显示、SVG / 远程图片只显示占位、`LinkReference` / `ImageReference` /
  `FootnoteReference` 未解析、`==高亮==` 不生效;标题间距/表格/代码卡片等排版细节与
  ArcMD/Quiet.md 基准有差距;长代码、宽表、图片查看缺交互。
- 依赖原则:**只引必须的成熟小库**(当前仅 `gif` + `roxmltree`),其余渲染/排版/解析/图表全部
  自研或适配;不引入 tree-sitter 家族、katex-rs、quick-xml、pele-rs、resvg、image 大包。

## 2. 范围

### 做

| # | 工作单元 | 内容 | 完成判据 |
|---|---|---|---|
| W0 | 地基 | ① `preview/` 按 [02-app-modules](../../architecture/02-app-modules.md) 目标态拆块分发器 + 环节模块(code / math / mermaid / html / image / footnote),不改行为、不新增 crate,环节以「源码 → spans / 布局项 / 绘制指令 / 位图」为稳定接口;② `aimio-md` 扩展:开启 math 构造、`==高亮==` 行内标记(保留原文偏移与块切分/哈希键)、脚注与引用定义解析;③ **排版规格对齐 ArcMD/Quiet.md**:`document_theme` 收敛为单一排版规格表(blockMetrics 风格:正文/行高、块距、标题字号与行高/上下间距、首个 H1、表格字号/行高/padding/最小行高、代码字号/行高/卡片头/缩进、引用、列表缩进、行内码比例、列宽与页边距;保留现有标准/较宽/全宽档位),先出设计稿与所有数值由所有者目测确认;④ 依赖与许可登记:仅新增 `gif`、`roxmltree` 入 standards/02 附录 A;plinth 适配代码保留 Apache-2.0 声明与来源说明,KaTeX 字体随包保存 OFL 1.1 文本;⑤ `xtask` 生成全块样本文档(多语言/长代码、块级与行内公式、Mermaid、SVG/GIF/远程图片、HTML、脚注/引用式链接、宽表、`==高亮==`)与离屏基准;⑥ 性能基准含光栈/自研环节耗时(spike) | 分发器 + 环节模块落位;解析扩展有单测且旧渲染测试全绿;排版规格表经所有者目测确认;附录 A 仅新增两项且许可声明齐备;样本文档可生成、shot 离屏可渲染;既有门禁全绿 |
| W1 | 代码块(自研高亮) | ① 自研静态规则词法高亮(从 plinth-syntax 复制/裁剪适配,Rust、行首状态缓存、无外部 crate、无 C 编译;覆盖常用语言,含原版 8 种 markdown/javascript/typescript/python/rust/bash/sequel/json,未知语言纯文本);② spans 按块缓存后转 `rich_text`;③ 自建亮/暗语法高亮 token 表(参考 Winc/plinth/ArcMD 与飞书配色);④ 代码块标题栏:语言标签 + 悬停复制按钮(复制纯代码不含围栏,成功变勾)+ 折行↔横滚切换;⑤ 2 行及以上显示行号(不进入复制内容);⑥ 默认软折行(对齐原版),可切换横滚,切换状态按块会话内记忆(不改配置 schema) | 常用语言 + 原版 8 种高亮正确、未知语言回退;行号/复制/切换/标签行为单测 + 离屏 shot;长代码块性能不回退;既有代码块渲染零回归;高亮 token 经所有者实机目测定稿 |
| W2 | 公式(自研 TeX 子集) | ① 自研 TeX 子集解析 + 盒子布局(参考/适配 plinth 的 math 解析与排版思路,Apache-2.0 可复制适配;或移植原版 math 样式与回退规则),直接输出绘制指令到 cpui `canvas`(文本 / 边框 / `Path`);② 随包 KaTeX 字体(OFL 1.1)经 `FontSpec::Builtin/Path` 加载;③ 块级(居中)与行内(不撑行高);④ 失败回退:块级显示源码、行内回退原文;⑤ 公式布局结果缓存(源码 + 样式);⑥ 不引 katex-rs / quick-xml | 常用 TeX 子集(分式/上下标/根号/求和积分/括号伸缩/矩阵/重音/字体等)渲染正确;子集外命令回退源码可见;字体许可声明齐备;缓存/性能不回退;单测 + shot + 所有者实机目测 |
| W3 | Mermaid + 图片 | ① 自研 Mermaid 高频子集(先 flowchart + sequence,可选 pie;参考/适配 plinth diagram 布局算法,Apache-2.0,直接画在 cpui `canvas`/文本上);后台线程/按源码·亮暗·宽度缓存;失败显示错误原因 + 源码;不引 pele-rs / resvg;② 本地 SVG 图片:`roxmltree` 解析 + cpui canvas 基础元素子集(rect/circle/ellipse/line/polyline/polygon/path/text 与基础 fill/stroke/transform),外链/脚本/CSS 忽略,子集外回退占位提示;③ GIF:`gif` 解码首帧 → `Bitmap::from_rgba`;④ 远程图片:`aimio-update` 新增下载模块(复用 ureq 与代理检测;20s / 5 重定向 / 20MB 上限;仅 http/https),磁盘缓存 `<cache>/remote-images/<hash>.img` 原子写、30 天未用清理、200MB LRU、残片清理、会话去重失败不重试;进入可见块触发下载,完成唤醒重绘;alt 题注 | Mermaid 子集样本可渲染(明暗/宽度缓存生效、失败回退);SVG 子集/GIF 首帧可显示,子集外有回退;远程图片真实下载与代理链路经实机验证;失败/超限/非 http(s) 有测试;网络红线不变(只在 aimio-update);单测 + shot + 所有者实机目测 |
| W4 | HTML + 脚注/引用 + `==高亮==` | ① HTML 白名单:手写扫描器 + 子集标签(div/p/span/details/summary 透传 align 且展开显示、h1-h6、img/picture 暗色源、a、br、hr、kbd 等常用行内),注释丢弃、未知标签保留文字、不执行 CSS/脚本;② 脚注:上标编号链接 + 文末编号定义 + `↩` 回链 + 点击滚动定位;③ `LinkReference` / `ImageReference` 解析 Definition 渲染,`Definition` 块不直接显示;④ `==高亮==` 行内高亮(亮/暗底色 token),保留原文偏移 | 白名单各标签/align/picture 暗色源/未知标签行为有单测;脚注上标+回链+跳转可用;引用式链接/图片渲染正确;`==高亮==` 与翻译切分/缓存键零回归;单测 + shot + 所有者实机目测 |
| W5 | 表格 + lightbox | ① 表格单元格行内富文本(粗/斜/删/码/链接);列宽按内容比例 + GFM 对齐;宽表容器横向滚动、不压缩裁切;表头底色/圆角与间距按 W0 规格表;② 图片遮罩层 lightbox:点击块级图片(本地/SVG/远程)打开全窗遮罩居中;Esc / 点遮罩 / 关闭按钮退出;滚轮 + 按钮缩放 1x~3x;放大后可拖动平移;不新开窗口 | 富文本单元格/列宽/对齐/宽表横滚有布局测试;lightbox 打开/关闭/缩放/平移行为测试 + shot;既有表格与图片测试零回归;所有者实机目测 |

> 实施顺序:W0 → W1 → W2 → W3 → W4 → W5;全部工作单元均在本轮完成,不预设顺延或缩减。
> 每单元完成后过门禁并按其完成判据自验;UI 项过 standards/10 交付循环(所有者实机目测)。

### 不做(明确排除;纳入须先修订本合同并经所有者确认,架构级影响另按 adr/README 立 ADR)

- 编辑器(源码视图)行号与语法高亮——本轮不做,记 backlog(需自建富编辑器或改 cpui textarea)。
- 任务列表勾选回写、表格复制、GIF 动画播放、文内标题锚点跳转/相对路径 Markdown 链接——记 backlog。
- 完整 SVG 规范/复杂 SVG、Mermaid 子集外图类型、LaTeX 子集外命令的真排版——按回退显示(源码/占位),
  需要时后续扩展并记 backlog。
- 嵌套有序列表第二层起字母编号(原版 gpui-kit 固定行为,已知差异;本仓保留数字编号)。
- 替换 markdown-rs 解析库;引入 plinth 的外部 crate/依赖或 plinth-typeset/plinth-render 模型;新增 crate。
- 引入 tree-sitter 家族、katex-rs/quick-xml、pele-rs、resvg、image 大包(见 ADR-0004)。
- 改配置 schema(代码块折行↔横滚状态只在会话内按块记忆);把网络放进 aimio-app(红线不变)。
- 发布准备、Q-098、项目仓库管理场景与其余既有 backlog;Phase-1/Phase-2 已验收行为回归零容忍。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 复刻基线已达成,功能加强走自研/适配 | 定位与原版 UI 已复刻;本轮以 cpui 原生能力为基础,按 Winc(只读思路)/plinth( Apache-2.0 可适配)/ArcMD(规格参考)的经验自研,不再跟随原版功能清单 | 所有者定调:功能加强不必跟原版走;减少外部依赖、把可改性握在自己手里 |
| 只引必须的成熟小库 | 新增仅 `gif`(约 3 包)与 `roxmltree`(极小);高亮/公式/图表/SVG 渲染/HTML/排版均为仓内代码;不引 tree-sitter/katex-rs/pele-rs/resvg | 避免 tree-sitter C 编译、pele-rs 约 99k 行 vendored、resvg 约 70 包且与 cpui 重复字体 shaping 栈;文本度量/绘制统一走 cpui 自身 shaping(harfrust/skrifa/zeno) |
| 环节可替换、块可单独改 | 分发器 + 环节模块(code/math/mermaid/html/image/footnote)以稳定数据接口解耦;排版常量集中在 `document_theme` 规格表 | 「对某个块不喜欢就可改」:换高亮/公式/图表实现不动其他块;样式调整只改规格表 |
| 排版规格对齐 ArcMD/Quiet.md | W0 先定单一规格表:正文 16/26、块距 8、标题层级与上下间距、首 H1、表格 14/22+padding、代码卡片、引用/列表、列宽/页边距等;保留现有三档正文宽度 | 所有者最喜欢 ArcMD 的清晰排版;把数值集中、由所有者目测定稿,避免散落裸值 |
| 内容哈希缓存 + 后台 + 基准守卫 | 高亮 spans / 公式布局 / Mermaid 绘制缓存按源码(及宽度/明暗)缓存;远程图片后台线程 + `ui.waker()`;扩展 `md_window::estimate`;保留 perf 基准 | cpui 是 immediate-mode 每帧重排;新增块不能突破 10 万字文档 16.7ms 预算;自研代码可完全掌控缓存粒度 |
| 许可与来源纪律 | Winc(GPL-3.0)只读思路,不复制/不翻译/不结构照搬;plinth 代码复制适配保留 Apache-2.0 版权、许可证与来源说明;ArcMD 只参考规格/思路;KaTeX 字体 SIL OFL 1.1 随包保留 OFL 文本;原版自家代码可迁 | 遵守 standards/03 外部源码许可证纪律,避免污染 |
| 体验增强规格由所有者逐项确认 | 代码块默认软折行 + 按块切横滚、≥2 行行号不进复制、复制纯代码成功变勾;表格富文本 + 宽表横滚;lightbox 1x~3x;`==高亮==` 保持原文偏移 | 原版没有的新特性,先定规格再实现;不扩配置 schema |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Phase-3 合同 | 本文件(W0~W5 工作单元) | 各单元门禁 + 完成判据 + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W0 | 分发器 + 环节模块 / 解析扩展 / 排版规格表 / 依赖与许可登记 / 样本与基准 | 单测 + 旧测试全绿 + 排版目测 + 门禁 | [roadmap §1](../roadmap/00-roadmap.md) |
| W1 | 自研词法高亮(plinth-syntax 适配)+ 代码块增强 + 高亮 token 表 | 单测 + shot + 性能守卫 + 所有者目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W2 | 自研 TeX 子集公式 + KaTeX OFL 字体 | 单测 + shot + 目测 + 帧预算 | [roadmap §1](../roadmap/00-roadmap.md) |
| W3 | 自研 Mermaid 子集 + SVG 子集 + GIF(`gif`)+ 远程图片 | 单测 + shot + 真机下载/代理 + 目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W4 | HTML 白名单 + 脚注/引用 + `==高亮==` | 单测 + shot + 翻译切分零回归 + 目测 | [roadmap §1](../roadmap/00-roadmap.md) |
| W5 | 表格富文本/宽表横滚 + 图片 lightbox | 布局测试 + shot + 目测 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

> 逐条可执行;验收结果如实记录(passed / failed / skipped / not run,不混用)。
> 阶段报告写 `docs/design/specs/phase-3/report.md`。

- [x] A1(一票否决)门禁:`cargo fmt --check` / `clippy --workspace --all-targets -D warnings` /
      `cargo check --workspace --all-targets` / `cargo test --workspace --locked` /
      `bash scripts/check-size` / `bash scripts/check-secrets` 全绿。
      —— 2026-12-15 全绿（check-size 仅既有 briefs/tmp 软提醒）。
- [x] A2 W0 地基:`preview/` 为分发器 + 环节模块且既有渲染行为零回归;`aimio-md` 的 math /
      `==高亮==` / 脚注与引用解析有单测且块切分/哈希键与原文偏移不漂移;`document_theme` 单一排版
      规格表经所有者目测确认;standards/02 附录 A 仅新增 `gif`/`roxmltree`,plinth Apache-2.0 与
      KaTeX OFL 声明齐备;样本文档可生成并可离屏渲染。
      —— 2026-12-15 通过：W0 设计稿 §7 验收记录；排版规格表所有者 shot 目测确认。
- [x] A3 W1 代码块:自研词法高亮覆盖常用语言 + 原版 8 种、未知语言回退(无 tree-sitter);
      2 行及以上行号不进复制;复制纯代码成功态;默认软折行 + 横滚切换且按块会话内记忆;语言标签;
      高亮 token 经所有者实机目测定稿;长代码块性能不回退。
      —— 2026-12-15 通过：所有者实机目测验收（token 配色定稿）；W1 设计稿 §8。
- [x] A4 W2 公式:TeX 子集块级/行内渲染正确、子集外命令回退源码/原文可见;KaTeX 字体(OFL 1.1)
      随包加载且声明保留;单测 + shot + 所有者实机目测;长文档帧预算不回归;未引入 katex-rs/quick-xml。
      —— 2026-12-15 通过：所有者实机目测验收；W2 设计稿 §9。
- [x] A5 W3 Mermaid + 图片:自研 Mermaid 子集样本渲染正确(宽度/明暗缓存生效、失败显示原因 + 源码);
      SVG 子集可显示且子集外回退;GIF 首帧可显示;远程图片经 aimio-update 真实下载、磁盘缓存上限/
      清理/代理链路经实机验证;非 http(s)/超限/失败路径有测试;网络红线不变;未引入 pele-rs/resvg/image。
      —— 2026-12-15 通过：所有者实机目测；验收反馈（目录跳转/时序图底框/HTML 图片/SVG 徽章）
      修正后复测通过；W3 设计稿 §5~§6。
- [x] A6 W4 HTML/脚注/引用/`==高亮==`:白名单标签、align 传播、picture 暗色源、未知标签保文字、
      不执行 CSS/脚本;脚注上标 + 文末定义 + `↩` 回链 + 点击滚动;引用式链接/图片解析正确;
      `==高亮==` 样式正确且翻译切分/缓存零回归;单测 + shot + 所有者实机目测。
      —— 2026-12-15 通过：所有者实机目测验收（`==高亮==` 亮 `#fff3a3`/暗 `#5c4a1a` 定稿）；
      W4 设计稿 §8。
- [x] A7 W5 表格 + lightbox:单元格富文本、列宽与对齐、宽表横滚不裁切;lightbox 打开/关闭
      (Esc/遮罩/按钮)、滚轮与按钮 1x~3x 缩放、放大后拖动平移;布局测试 + shot + 所有者实机目测。
      —— 2026-12-15 通过：所有者实机目测验收（验收前按反馈调整为内容量权重列宽、≤5 列铺满、
      >5 列最小 9em 横滚、列竖线与 `table_border` 边线定稿）；W5 设计稿 §6。
- [x] A8(一票否决)回归:既有预览 / 译文 / 分屏 / 宫格快照 / 编辑 / 翻译链路零回归;
      长文档(10 万字)离屏性能基准记录对比,不破 16.7ms 帧预算;翻译块切分与缓存键不因解析扩展漂移;
      仓内未新增未登记的第三方 crate(除 `gif`/`roxmltree`)。
      —— 2026-12-15 通过：workspace 测试全绿；长文档 preview steady p50 1.3 / p95 1.4 /
      max 1.6ms（预算 16.7ms）；仅新增 `gif`/`roxmltree`。
- [x] A9 文档同步:architecture/02-app-modules 目录树与现状、architecture/overview 差异清单、
      research/11 与 research/12、ADR-0004(及 ADR-0003 取代状态)、standards/02 附录 A、
      pages.md 预览等级、CHANGELOG、CONTEXT、阶段报告 `specs/phase-3/report.md` 定稿;
      第三方代码声明文件/目录落位并有检查。
      —— 2026-12-15 通过：上述文档均已更新，阶段报告定稿；许可声明见 `THIRD-PARTY-NOTICES.md`
      与 `licenses/`、KaTeX `OFL.txt`。

## 6. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 自研覆盖度不足(TeX 子集 / Mermaid 子集 / SVG 子集) | 风险 | 先在设计稿定子集边界;子集外明确回退(源码/占位/提示);样本覆盖高频场景;后续按 backlog 扩展 |
| 适配 plinth 代码(Apache-2.0)工作量与接口差异 | 风险 | 按 W 分批移植;只取需要模块(高亮词法、math 解析布局、diagram 布局)并保留声明;适配层把 plinth 模型转 cpui 绘制接口;每批测试 + 目测 |
| Winc(GPL-3.0)许可污染 | 风险 | 只读思路,严禁复制/翻译/结构性照搬;需要代码时用 plinth(Apache-2.0)或重写;提交前 check-secrets/人工复核来源 |
| immediate-mode 新增块每帧成本 / 首次计算卡顿 | 风险 | 内容哈希缓存 + 后台线程 + `ui.waker()`;扩展 `md_window::estimate`;perf 基准守卫 16.7ms;必要时只渲染可见块 |
| 远程图片网络与缓存安全(协议/大小/重定向/路径) | 风险 | 仅 http/https、20s / 5 重定向 / 20MB 上限、哈希文件名 + 原子写、清理策略、失败不重试;逻辑只在 aimio-update |
| cpui 能力缺口(canvas 文本/路径自绘、文本复制到剪贴板、字体注册) | 风险 | W0 spike 验证 `FontSet`/Painter/Path/剪贴板 API;缺 API 按 research/02 §5 走本地小补丁(不改公开 API),并记录 |
| 新增 UI 视觉(高亮色、lightbox、ArcMD 排版对齐) | 风险 | 自建亮/暗 token 表与规格表,先实现后由所有者实机目测定稿;走 standards/10 交付循环 |
| 原版文档与实现存在漂移(syntect→tree-sitter、resvg、同步 Mermaid、飞书色) | 风险 | 以 research/11/12 的实现事实为准;本轮功能加强本就不跟原版,子集与回退以本合同为准 |
