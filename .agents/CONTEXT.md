# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-3 定稿——Markdown 能力升级走自研/适配路线**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 所有者实机验收**通过**(§1~§10 基本通过;
  唯一未验 §10 卸载式清理 blocked——未安装过,暂缓);Phase-2 已全部收尾(W1~W4 完成,W3
  槽位布局过渡所有者实机验收「手感很好」),阶段报告 `docs/design/specs/phase-2/report.md` 定稿。
- **项目定位与原版 UI 设计已复刻完成;本轮功能加强不跟原版走。**
- **Phase-3 合同已定稿(2026-12-15,自研修订版)**:
  [phase-3-markdown-upgrade.md](../docs/design/plans/phase-3-markdown-upgrade.md)。
  路线 [ADR-0004](../docs/design/adr/ADR-0004-self-built-markdown-upgrade.md)(取代 ADR-0003),
  事实 [research/11](../docs/design/research/11-markdown-rendering-baseline.md) /
  [research/12](../docs/design/research/12-ArcMD与cpui渲染适配评估.md)。**时间与工作量不是问题,
  W0~W5 全部完成,不预设顺延/缩减**。
  - 依赖原则:只引必须的成熟小库——新增仅 `gif`(0.14,约 3 包)+ `roxmltree`(0.20,极小),
    已登记 standards/02 附录 A;不引 tree-sitter / katex-rs / quick-xml / pele-rs / resvg / image。
  - **W0 地基**:`preview/` 拆块分发器 + 环节模块(code/math/mermaid/html/image/footnote,接口 =
    源码→spans/布局项/绘制指令/位图);`aimio-md` 开启 math 构造 + `==高亮==` 标记 + 脚注/引用定义
    解析(保留原文偏移与块切分/哈希键);**排版规格对齐 ArcMD/Quiet.md**:`document_theme` 单一排版
    规格表(正文/行高/标题层级与上下间距/首 H1/表格/代码卡片/引用/列表/列宽页边距;保留三档宽度),
    所有数值所有者目测定稿;许可登记(plinth Apache-2.0 声明、KaTeX 字体 OFL 1.1 文本);xtask 全块
    样本 + 离屏基准;cpui API spike(FontSet/Painter/Path/剪贴板)。
  - **W1 代码块**:自研静态规则词法高亮(从 plinth-syntax Apache-2.0 复制/裁剪适配,行首状态缓存,
    常用语言含原版 8 种、未知语言纯文本);按块缓存 spans → `rich_text`;自建亮/暗高亮 token 表;
    语言标签 + 悬停复制纯代码(不含围栏、成功变勾)+ ≥2 行行号(不进复制);默认软折行 + 按块
    会话内切换横滚(不改 schema)。
  - **W2 公式**:自研 TeX 子集解析 + 盒子布局(参考/适配 plinth math),输出 cpui canvas 绘制
    (文本/边框/Path);随包 KaTeX 字体(OFL 1.1)经 `FontSpec::Builtin/Path` 加载;块级/行内;
    子集外回退源码/原文;布局缓存。
  - **W3 Mermaid + 图片**:自研 Mermaid 高频子集(先 flowchart + sequence,可选 pie;参考/适配
    plinth diagram,直接画在 cpui canvas;后台/按源码·明暗·宽度缓存;失败显示原因 + 源码);
    本地 SVG 用 `roxmltree` 解析 + cpui canvas 基础子集自绘(子集外回退占位);GIF 用 `gif` 首帧
    → `Bitmap::from_rgba`;远程图片经 `aimio-update` 下载(ureq+代理,20s/5 重定向/20MB,仅 http/https,
    `cache/remote-images/<hash>.img` 原子写、30 天/200MB LRU、会话去重失败不重试)。
  - **W4 HTML + 脚注/引用/`==高亮==`**:手写白名单子集(div/p/span/details/summary 展开+align 传播、
    h1-h6、img/picture 暗色源、a、br、hr、kbd;未知标签保文字、不执行 CSS/脚本);脚注上标链接 +
    文末编号定义 + `↩` 回链 + 点击滚动;LinkReference/ImageReference 解析 Definition;
    `==高亮==` 亮暗 token。
  - **W5 表格 + lightbox**:单元格行内富文本 + 列宽/对齐 + 宽表横向滚动不裁切;图片遮罩层
    lightbox(打开居中,Esc/遮罩/关闭,滚轮+按钮 1x~3x,放大可拖动平移)。
  - **不做**:编辑器行号/高亮(记 backlog);任务列表勾选回写、表格复制、GIF 动画、文内标题锚点/
    相对路径 md 链接、完整 SVG/更多 Mermaid 图类型/LaTeX 子集外命令(记 backlog 或回退);
    嵌套有序列表字母编号(已知差异,保留数字);换解析库/新增 crate/改配置 schema。
- 当前门禁(2026-12-15):上一实现提交时 fmt/clippy/check/test/check-size/check-secrets 全绿;
  本次仅文档变更,收尾已复跑 verify/check-size/check-secrets 与 cargo 门禁(见提交)。
- 版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- Phase-3 三轮 grilling 定稿后按所有者定调修订为自研/适配路线:依赖只留 `gif`/`roxmltree` +
  KaTeX OFL 字体;W0~W5 全做不砍项;排版对齐 ArcMD/Quiet.md。
- 调研沉淀:research/11(原版基线/plinth/本仓现状)、research/12(依赖归因、cpui API、ArcMD 规格、
  Winc/plinth 技术栈事实、许可与可自改性)。
- 文档落盘:Phase-3 合同(自研修订版)、ADR-0004(取代 ADR-0003 并加取代横幅)、adr INDEX、
  standards/02 附录 A(仅 gif/roxmltree)、roadmap(Phase-3 行/backlog/决策/风险)、CONTEXT。
- 证据:原版 GPUI 通过框架带入 tree-sitter/resvg;cpui 已有 harfrust 0.16.2/skrifa 0.50/zeno、
  FontSystem、canvas Path/text、FontSpec::Builtin、Bitmap::from_rgba;Winc 用 cpui-render 0.3
  且自研语法/排版/预览(GPL-3.0 只读);plinth-cpui 是自建 CPU UI 层而非 cpui crate(Apache-2.0
  可适配);ArcMD 为 Go+MyGo 全自研排版基准(正文 16/26、列宽 820 等)。

## 下一步(下会话从这里开工)

1. **开工 W0**:先读 Phase-3 合同 + ADR-0004 + research/11/12;先改 02-app-modules 现状/设计稿
   (分发器 + 环节接口、排版规格表)再改代码;每单元完成过门禁 + 完成判据;UI 项走 standards/10
   所有者实机目测。
2. **W0 先做 spike**:cpui API 核对(FontSet/FontSpec::Builtin 加载字体、Painter text/measure/
   path、文本复制剪贴板);plinth 需要适配的模块清单(syntax/math/diagram)与接口差异;更新依赖版本线
   (gif 0.14 / roxmltree 0.20)入 Cargo.lock 并回填附录 A;落位第三方声明(plinth Apache-2.0、
   KaTeX OFL 1.1)。
3. Phase-1 验收清单继续由所有者并行收尾(仅 §10 卸载式清理 blocked);审计 10 实机抽验待做。
4. 发布准备仍受 Q-098 外部条件(CI cpui 路径、更新源指原项目)阻塞,需所有者决策。

## 未决问题

- **自研子集边界**:TeX 子集、Mermaid 子集(flowchart/sequence/可选 pie)、SVG 基础元素集合
  在 W0/W2/W3 设计稿定稿,子集外一律回退源码/占位并记 backlog。
- **依赖版本线**:gif 0.14 / roxmltree 0.20 写在附录 A,实施时以 Cargo.lock 锁定为准并回填;
  不得再新增未登记 crate。
- **第三方声明落位**:plinth 适配代码的 Apache-2.0 版权/来源说明、KaTeX 字体 OFL 文本放在
  合适目录并纳入验收(A9)。
- Phase-1 卸载式清理 blocked(未安装过,暂缓不判失败);Q-098 外部条件(CI ubuntu + `F:/` cpui
  路径;更新源仍指原项目 `aimio-update/src/github.rs:15`,接线前必须改否则会替换用户为原版 Aimio)。
- i18n 宏级 CI 消费检查仍在 backlog;cpui `ui.image` 真实转场帧不渲染(已用 `custom_area` 绕过);
  Switch 场景树行 press 不可达。
- 翻译链路:分屏滚动同步、译文视图滚动目录高亮;目录面板 docked 需 ≥1660 宽;models.dev 首次为空。
- 设置页返回入口宽度固定 256(设置导航固定 280)是否跟 `app.sidebar_width - 24` 走待所有者决定。
- 是否新增 crate(workspace/document_trail/file_ops_fs → `aimio-workspace`):批准前不做。
- briefs 超软上限(95 > 30)与 tmp/ 文件数(57 > 20):该开一轮对齐会话沉淀进 docs/ 后清理。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 路线(ADR-0004)**:功能加强不跟原版走;自研/适配为主;只新增 `gif` + `roxmltree`;
  **禁止**引入 tree-sitter/katex-rs/quick-xml/pele-rs/resvg/image;不新增 crate;不改配置 schema。
- **许可红线(standards/03)**:Winc 是 GPL-3.0——**只读思路,严禁复制/翻译/结构性照搬**;
  plinth 是 Apache-2.0——复制适配必须保留版权/许可/来源声明与 NOTICE;ArcMD 为 Go 项目——只参考
  排版规格与思路,不复制代码;KaTeX 字体 SIL OFL 1.1 随包保留 OFL 文本;原版自家代码可迁。
- **New blocks 性能**:immediate-mode 每帧重排——高亮 spans/公式布局/Mermaid 绘制必须内容哈希缓存;
  远程图片后台线程 + `ui.waker()`;`md_window::estimate` 随新块类型扩展;守 16.7ms 预算。
- **网络红线**:远程图片下载只在 `aimio-update`(ureq+代理);aimio-app 只消费位图;仅 http/https。
- **`==高亮==` 偏移**:aimio-md 扩展必须保留原文字节偏移与块切分/哈希键(翻译缓存不漂移)。
- **代码块增强规格**:默认软折行,折行↔横滚按块会话内记忆;≥2 行行号不进复制内容;复制纯代码
  不含围栏、成功变勾;不新增配置项。
- **排版规格**:`document_theme` 是单一真源(对齐 ArcMD/Quiet.md 数值,所有者目测定稿);块级
  样式不散落裸值;每个块对应独立环节模块,可单独替换/修改。
- **布局过渡槽位模型**:槽位按 `(col,row)` 存活;同列排序/增删瞬时替换;ghost 旧卡须按自身卡型
  高度底对齐;`LayoutSpec` 是参数唯一真源(k=300/c=40/滞后带=24)。
- **收割器自愈(P-013)**:新增后台收割循环对照 `grep TryRecvError`,Disconnected 清通道 + 清全部
  在途标志(`busy`/`catalog_loading` 曾漏)。
- **路径派生状态(P-014)**:新增派生字段在 `rewrite_path_prefix` 登记;路径进哈希前归一;禁 `join("")`。
- **目录分区规则**:组根 `mod.rs`;组内 `pub(crate) mod`;跨组 `crate::<组>::<模块>`;单文件 ≤ 600 行。
- **图标**:官方 `IconName::More` 13~15px 不可见,组件层已自绘三点;不删透明 1×1 占位位图;
  自绘图标用 absolute 层 + `canvas.pointer_events_none()`。
- **动效边界**:`ui/motion` 不读 `App`/`Card`;`reduced` 由场景传;`theme.motion=0` 只关时长类;
  弹簧/Presence/转场/布局过渡均须显式判断 reduce;转场快照 = 窄状态克隆 + custom_area/paint(P-006);
  弹簧手感唯一真源 = gallery-cards §5.1。
- **provider 随配置重建**(`refresh_translation_engine`);防抖输入切页/关窗落盘兜底。
- **链接打开禁回 shell**:仅 http/https/mailto,Windows 走 rundll32。
- **查找命中非重叠语义**:命中后跳 hit_end;`FindState` 由 `snapshot` 重算,切文档清空。
- **缓存落盘 2s 节流**:停止/末批/切文档/关窗/导出/rename-move 迁移前立即写;坏缓存隔离 `.json.bad`。
- **解析/扫描单在途**:只置 pending 不覆盖 rx;落地补跑;Disconnected 自愈;宫格行窗口化 + 缓存由
  `gallery/layout.rs`/缓存回收维护。
- **并行测试共享 static(P-010)**:转场快照进程级 `SNAPSHOT`,测试用 `TRANSITION_LOCK` 串行;
  **诊断日志共用坑(P-008)**:`%TEMP%\aimio-md-debug.log` 实机与测试都写,分析前核对来源。
- **滚动条安全距离(layout-standards)**:内容页边距 ≥ 6+10+安全距离;全局最小 18、推荐 22–24。
- **cpui 对话框取消(P-012)**:`dialog_dismissed` 只在 dialog 声明同帧有效;弹窗选项用普通按钮;
  **cpui 是 path 依赖(P-011)**:`F:/Warehouse/Github/cpui` 外部更新会改变构建,升级另走任务。
- **后台纪律**:`std::thread` + `mpsc` + `ui.waker()`,禁 tokio。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
