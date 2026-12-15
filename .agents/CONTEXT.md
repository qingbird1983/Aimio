# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**Phase-3 规划定稿——Markdown 能力升级(原版基线 + 体验增强 W0~W5)**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1 所有者实机验收**通过**(§1~§10 基本通过;
  唯一未验 §10 卸载式清理 blocked——未安装过,暂缓);Phase-2 已全部收尾(W1 动效库 / W2
  第二场景前置 / W3 槽位布局过渡,所有者实机验收「手感很好」/ W4 Q-115~Q-117),阶段报告
  `docs/design/specs/phase-2/report.md` 定稿。
- **Phase-3 合同已定稿(2026-12-15,所有者 grilling 三轮确认)**:
  [phase-3-markdown-upgrade.md](../docs/design/plans/phase-3-markdown-upgrade.md)。
  路线 [ADR-0003](../docs/design/adr/ADR-0003-markdown-rendering-upgrade.md),事实底数
  [research/11](../docs/design/research/11-markdown-rendering-baseline.md),依赖已预登记
  standards/02 附录 A。
  - **W0 地基**:`preview/` 拆块分发器 + 环节模块(code/math/mermaid/html/image/footnote);`aimio-md`
    开启 math 构造 + `==高亮==` 行内标记 + 脚注/引用定义解析(保留原文偏移与块切分/哈希键);
    xtask 全块样本文档 + 离屏基准;`md_window` 高度估计扩展。
  - **W1 代码块**:tree-sitter 8 语言(markdown/javascript/typescript/python/rust/bash/sequel/json);
    自建亮/暗高亮 token 表;语言标签 + 悬停复制纯代码(不含围栏、成功变勾)+ ≥2 行行号(不进复制);
    默认软折行 + 按块会话内切横滚(不改配置 schema);高亮 spans 按块缓存。
  - **W2 公式**:移植原版 math 模块(katex-rs + quick-xml + quiet-md katex.css 引擎改接 cpui 自绘
    文本/边框/路径)+ 20 个 KaTeX 字体;块级/行内;失败回退源码/原文;布局缓存。
  - **W3 Mermaid + 图片**:迁入原版 vendored pele-rs 0.6(13 类图 → SVG)+ resvg 栅格化位图
    (`Bitmap::from_rgba`,后台线程 + 源码/亮暗/宽度缓存,失败显示原因 + 源码);本地 SVG resvg、
    GIF 首帧(gif crate);远程图片经 `aimio-update` 下载(ureq+代理,20s/5 重定向/20MB,仅 http/https,
    `cache/remote-images/<hash>.img` 原子写、30 天/200MB LRU、会话去重失败不重试)。
  - **W4 HTML + 脚注/引用/`==高亮==`**:手写白名单子集(div/p/span/details/summary 展开+align 传播、
    h1-h6、img/picture 暗色源、a、br、hr、kbd;注释丢弃、未知标签保文字、不执行 CSS/脚本);
    脚注上标链接 + 文末编号定义 + `↩` 回链 + 点击滚动;LinkReference/ImageReference 解析 Definition;
    `==高亮==` 亮暗 token 表。
  - **W5 表格 + lightbox**:单元格行内富文本 + 列宽/对齐 + 宽表横向滚动不裁切;图片遮罩层
    lightbox(点击块级图打开居中,Esc/遮罩/关闭退出,滚轮+按钮 1x~3x,放大可拖动平移)。
  - **收缩预案(Q15 核心优先)**:W0+代码块+公式+表格+脚注/引用+`==高亮==` 必做;
    Mermaid / 远程图片与 SVG·GIF / HTML / lightbox 若超预期可按批顺延记 backlog。
  - **不做**:编辑器行号/语法高亮(记 backlog);任务列表勾选回写、表格复制、GIF 动画、文内标题
    锚点跳转/相对路径 md 链接(记 backlog);嵌套有序列表字母编号(已知差异,保留数字);
    换解析库/引 plinth-typeset/新增 crate/改配置 schema。
- 当前门禁(2026-12-15):上一实现提交时 fmt/clippy/check/test(workspace)/check-size/check-secrets
  全绿;本次仅文档规划变更,收尾已复跑 verify/check-size/check-secrets 与 cargo 门禁(见提交)。
- 版本控制:本地 git(main);无远端;无 tag。最新提交见 git log。

## 上一轮完成了什么(3~5 条)

- Phase-3 范围与路线三轮 grilling 定稿:原版基线 + 体验增强五项、渐进拆分、tree-sitter / katex-rs /
  pele-rs+resvg / 图片全对齐、编辑器本轮不做、按价值分批 + 核心优先收缩。
- 文档落盘:phase-3 合同、ADR-0003(+ INDEX)、research/11、standards/02 附录 A 依赖预登记、
  roadmap(Phase-3 行 / backlog 重整 / 决策日志 3 条 / 风险簿 2 条)、docs/design/README research 索引。
- 事实调研:原版 Aimio md 能力基线与 4 处文档漂移;plinth 渲染参考(可复制点/不宜搬);本仓 preview
  缺口与 cpui 能力(`Bitmap::from_rgba` 可用、无 SVG/Markdown 渲染)。

## 下一步(下会话从这里开工)

1. **开工 W0**:先读 phase-3 合同 + ADR-0003 + research/11;按合同做 W0(先改 02-app-modules 现状/
   设计稿再改代码);每个 W 完成过门禁与完成判据;UI 项走 standards/10 所有者实机目测。
2. **实施前必核**:KaTeX 字体上游许可(OFL 1.1 vs 原版仓内 LICENSE 写的 MIT)并在资产保留声明;
   新依赖版本线实施时锁定入 Cargo.lock 并回填附录 A;cpui 能力 spike(表格富文本/宽表横滚、
   canvas 文本/路径自绘、剪贴板文本复制)。
3. Phase-1 验收清单继续由所有者并行收尾(仅 §10 卸载式清理 blocked);审计 10 实机抽验(翻译/查找
   替换/rename 缓存/代理)待做。
4. 发布准备仍受 Q-098 外部条件(CI cpui 路径、更新源指原项目)阻塞,需所有者决策。

## 未决问题

- **KaTeX 字体许可**:原版文档写 SIL OFL 1.1、仓内 LICENSE 写 MIT——W2 前向上游核对,随资产保留
  正确声明(风险已记合同/roadmap)。
- **新依赖版本线**:附录 A 暂写 tree-sitter 0.2x / katex-rs 0.3 / quick-xml 0.37 / pele-rs 0.6 /
  resvg 0.4x / gif 0.13,实施时以 Cargo.lock 锁定为准并回填。
- **收缩触发**:某批若超预期,与所有者确认顺延项记 backlog 并写入 report,不静默跳过。
- Phase-1 卸载式清理 blocked(未安装过,暂缓不判失败);Q-098 外部条件(CI ubuntu + `F:/` cpui 路径;
  更新源仍指原项目 `aimio-update/src/github.rs:15`,接线前必须改否则会替换用户为原版 Aimio)。
- i18n 宏级 CI 消费检查仍在 backlog;cpui `ui.image` 真实转场帧不渲染(已用 `custom_area` 绕过);
  Switch 场景树行 press 不可达。
- 翻译链路:分屏滚动同步、译文视图滚动目录高亮;目录面板 docked 需 ≥1660 宽;models.dev 首次为空。
- 设置页返回入口宽度固定 256(设置导航固定 280)是否跟 `app.sidebar_width - 24` 走待所有者决定。
- 是否新增 crate(workspace/document_trail/file_ops_fs → `aimio-workspace`):触发条件为第二入口/
  复用方/独立发布;批准前不做。
- briefs 超软上限(95 > 30)与 tmp/ 文件数(57 > 20):该开一轮对齐会话沉淀进 docs/ 后清理。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-3 渲染事实/路线**:research/11 是事实源(原版文档有 4 处漂移,实现为准);ADR-0003 定
  保留 markdown-rs AST + preview 分发器/环节拆分;不引 plinth-typeset;不新增 crate;不改配置 schema。
- **新块性能**:immediate-mode 每帧重排——高亮 spans/公式布局/Mermaid 位图/图片必须内容哈希缓存;
  图表与远程图片走后台线程 + `ui.waker()`;`md_window::estimate` 随新块类型扩展;守 16.7ms 预算。
- **网络红线**:远程图片下载只在 `aimio-update`(ureq+代理);aimio-app 只消费位图;仅 http/https。
- **`==高亮==` 偏移**:aimio-md 扩展必须保留原文字节偏移与块切分/哈希键(翻译缓存不漂移)。
- **代码块增强规格**:默认软折行,折行↔横滚按块会话内记忆;≥2 行行号不进复制内容;复制纯代码
  不含围栏、成功变勾;不新增配置项。
- **依赖纪律**:新依赖先登记 standards/02 附录 A(Phase-3 已预登记);pele-rs vendored 留 NOTICE;
  KaTeX 字体许可待核;Winc GPL-3.0 只读不复制。
- **布局过渡槽位模型**:槽位按 `(col,row)` 存活;同列排序/增删瞬时替换,仅 folder↔doc 类型变化记
  `fade_from`;ghost 旧卡须按自身卡型高度底对齐;`LayoutSpec` 是参数唯一真源(k=300/c=40/滞后带=24)。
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
