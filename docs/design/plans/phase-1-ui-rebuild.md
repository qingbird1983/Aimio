# Phase 1:UI 精修重做(UI 层 L0 → L2)

- 状态:定稿(2026-12-12 所有者确认;定稿即约束实现,范围变更须修订本文件并经所有者确认)
- 日期:2026-12-12
- 关联:[00-roadmap.md](../roadmap/00-roadmap.md) §1.1 · [research/03 UI 差距审计](../research/03-ui-gap-audit-2026-12-12.md) · [research/04 离屏渲染](../research/04-offscreen-render.md) · [visual-baseline](../ui/visual-baseline.md) · [pages.md](../ui/pages.md) · ADR-0001 · [ADR-0002](../adr/ADR-0002-offscreen-via-cpui-test.md) · [standards/10](../standards/10-ui-delivery.md)
- 何时读:Phase-1 全程;每个工作单元开工前重读对应节与 research/03 对应小节

## 1. 目标

UI 层从验收失败的 L0 整体重做到 **L2(精修)**:窗口壳、组件层、全部页面按
[visual-baseline](../ui/visual-baseline.md) 与原版实机(briefs/111 截图)逐项对照达标,
逻辑层链路(翻译 / 文件 / 配置)零回归。
验收口径 = 逐页对照原版截图、所有者目测通过(standards/10)——不是「功能可跑」。

## 2. 范围

### 做(工作单元;顺序即实施顺序,依据 research/03 §3)

| # | 工作单元 | 内容(依据) | 完成判据 |
|---|---|---|---|
| W1 | P0 硬 bug | ① 单标题栏:核实 cpui `integrated_title_bar` 正确启用方式,消除双标题栏;② 多行文本高度测量:消除预览段落文字重叠(research/03 §2.1、§2.3) | 两处复现场景消失（一票否决） |
| W1b | 离屏自检工具 | `crates/aimio-app/examples/shot.rs`:cpui-test Harness 无窗口渲染任意页面 → PNG(`--page/--size/--theme/--out`);cpui-test 入 aimio-app dev-dependencies;工作流升级为「AI 自检截图对照基准 → 修 → 所有者目测」([research/04](../research/04-offscreen-render.md) §4A / ADR-0002) | shot 出图可用;后续每页交付循环以它为前置 |
| W2 | 组件层先行 | design token:cpui theme 映射 visual-baseline 色板,间距 / 圆角 / 字号 / 字重 token 化;基础组件:分组卡片 Card(圆角边框组+组内行分隔线)、SettingRow、Chip、Kbd、Segmented 样式、导航胶囊、按钮三级、开关 / 滑杆统一、对话框容器(阴影 / 圆角 / 按钮层级)、图标出口 cpui-icons(research/03 §3.2) | 后续页面全部由组件拼装;token 无裸值 |
| W3 | 窗口壳 + 顶栏 | 自绘标题栏唯一;顶栏按钮分组(左=布局分段+翻译组,右=图标按钮组);居中面包屑;窗口标题非全路径(research/03 §2.1) | 对照截图所有者目测 |
| W4 | 预览渲染(飞书主题) | 标题节奏 26/22/20/18 字重 500、正文 16/行高 26、块距 8;行内样式(行内码底色+边框、链接蓝、粗体 700);表格(圆角 8 / 外框 / 表头底 / 行线);列表标记色、引用左线、分割线;正文列宽三档;大纲面板样式精修(停靠 / 悬浮 / 跳转)(research/03 §2.3) | 逐项对照 visual-baseline |
| W5 | 侧栏 | 工作区切换下拉、顶部宫格 / 文档切换(宫格入口可发现)、树规格(行高 30 / 高亮 28 / 圆角 9 / 缩进 14 / 图标 18;宽 280 可拖 240–800)、添加文件夹样式、底部设置按钮、纯色底层次感(research/03 §2.2) | 对照截图所有者目测 |
| W6 | 宫格 | 文档卡=**真快照管线(初版)**:后台 `std::thread` worker 离屏渲染文档首屏 → 下采样(scale≈0.28)→ PNG → 内容哈希缓存,卡片命中显示快照、未热回退文本微缩卡;文件夹卡(canvas 背板 / tab / 倾斜纸 / 前片)、底部「N 项」、列数公式(1440→4 / 1180→3)、面包屑下钻、悬停动效(ui.animate)(research/03 §2.5、research/04 §4B、ADR-0002;ADR-0001 降级项升级) | 对照截图所有者目测;快照管线与回退两形态均可验证 |
| W7 | 设置页 | 分区对齐原版:通用 / 外观 / 模型 / 翻译 / 文档库 / 快捷键 / 关于;分组卡片容器;控件形态(并发 chip 组、开关 / 滑杆、动作行「测试连接 / 清除缓存… / 检查更新」);provider 管理:服务卡片行 + 添加服务对话框(搜索 + 13 预设网格)+ 编辑模型商双栏对话框(research/03 §2.6) | 对照截图所有者目测 |
| W8 | 编辑器 | mono 字体与配色统一;行号能力评估(结论登记,不硬做——textarea 能力见 research/02)(research/03 §2.4) | 样式统一 + 评估结论落盘 |
| W9 | 对话框与空态 | 全部对话框走 W2 容器样式;空态按钮 token 化(research/03 §2.7) | 目测统一 |
| W10 | 收尾 | pages.md 逐页登记等级;帧耗时 HUD 简版(backlog「Phase-1 收尾前建立」);每包 README 补齐核对(backlog);阶段报告 report.md | 报告定稿 |

> 每个 UI 工作单元完成后过 standards/10 交付循环(拉起真实渲染 → 所有者目测)再进下一单元;
> 目测材料为运行截图(存 briefs/,不入库)。

### 不做(明确排除;纳入须先修订本合同并经所有者确认,架构级影响另按 adr/README 立 ADR)

- KaTeX / Mermaid / HTML 白名单 / 远程图片缓存 / 代码块语法高亮 —— 渲染升级阶段(backlog)。
- 自定义富编辑器、快捷键录制 UI —— backlog;W8 仅样式统一 + 行号评估。
- 宫格卡片拖拽、列表视图、40+ 卡压测 —— backlog(宫格重做后评估)。
- 快照管线精修(预取策略 / 多页快照 / 缩放过场动效)—— 本期只做初版(首屏单页 + 哈希缓存),
  精修项记 backlog。
- 分屏滚动同步逻辑 —— 现状保留不动;实施中发现损坏记 backlog,不在本期修。
- 侧栏毛玻璃 —— ADR-0001 已接受降级(纯色 + 层次补偿),不研究窗口模糊。
- Inno 安装包、`.md` 文件关联、应用内更新 UI —— 发布阶段(backlog)。
- 逻辑层五 crate 行为变更 —— 冻结(双仓漂移纪律,ADR-0001);发现 bug 记 backlog 不顺手改。

## 3. 交付形态与完成度

| 交付物 | 完成度等级 | 说明 |
|---|---|---|
| W1 硬 bug 修复 | 功能完成 | 复现场景消失即过(附验证截图) |
| W1b 离屏自检工具 | 功能完成 | shot 出图可读、可指定页面/尺寸/主题;作为后续所有 UI 交付循环的前置 |
| W2 组件层 | L2(组件) | token 纪律(standards/10 §2);被 ≥2 个页面复用视为达标 |
| W3~W7、W9 页面 | **L2** | 逐页登记 pages.md;唯一判据 = 所有者目测(standards/10 §5),助手不代判 |
| W6 快照管线 | 功能完成 + 回退齐 | 真快照命中显示、未热回退文本微缩卡,两形态均可验证 |
| W4 内大纲面板 | L2(样式) | 仅样式精修,停靠 / 悬浮 / 跳转逻辑不动 |
| W8 编辑器 | L1 + 评估结论 | mono 统一即可;行号 / 高亮属 backlog,登记评估结论 |
| W10 帧耗时 HUD | 功能完成 | 简版(帧耗时显示),非 UI 精修对象 |

> 本期无 L3(发布走查)目标——发布属后续阶段;禁止把「检查绿」当作 L2 凭据(P-001 教训)。

## 4. 开工前置条件

- 本合同所有者定稿(状态改「定稿」)——先设计文档后代码(standards/06;所有者 2026-12-12 立规)。
- 每单元开工前已读:visual-baseline、research/03 对应小节、pages.md 对应页规格(原版实测值)。
- W1 开工前:cpui examples / doctest 中 `integrated_title_bar` 与多行文本测量的正确用法核实,
  结论沉淀进 research/02(不凭印象改)。
- W1b 前置已就绪:research/04 与 ADR-0002 定稿(cpui-test Harness 用法与 API 已核实)。

## 5. 交付物

| 类别 | 清单 |
|---|---|
| 代码 | crates/aimio-app:`theme/`(token)· `components/`(W2 组件库)· `examples/shot.rs`(W1b)· 快照管线(W6)· 各页面模块重做;单文件 ≤600 行(check-size 硬卡) |
| 文档 | 本合同定稿版;pages.md 等级登记;research/02 增补(cpui 用法核实结论);report.md(`specs/phase-1/`) |
| 其他 | AI 自检截图 + 逐页目测截图(briefs/,不入库);CHANGELOG 里程碑条目 |

## 6. 验收场景(逐条可执行;结果记入 report.md)

> 标注（一票否决）的场景未通过时不得打 `phase-1.end` tag。

- [x] A1（一票否决）门禁:`cargo fmt --check` / `clippy -D warnings` / `cargo check --all-targets` /
      `cargo test --locked` / `bash scripts/check-size` / `bash scripts/check-secrets` 全绿。
- [x] A2（一票否决）启动应用:系统标题栏不出现、自绘标题栏唯一、窗口控制仅一排;窗口标题非全路径。
- [x] A3（一票否决）打开含长段落的样本文档(`cargo xtask samples`):预览多行段落行距正常、无文字重叠。
- [x] A4（一票否决）pages.md 全部页面逐一与 briefs/111 对应截图并排对照,所有者逐页确认达到
      本合同 §3 声明的目标等级;pages.md 等级列全部更新。**交目测前每页先过 W1b shot AI 自检**
      (对照基准自查修整,截图留 briefs/)。
- [x] A5 组件纪律:aimio-app 内颜色 / 字号 / 间距 / 圆角引用 token、无裸值;抽查 3 个页面确认由 W2 组件拼装。
- [x] A5b 自检工具:`cargo run -p aimio-app --example shot -- --page settings --size 1400x900
      --theme dark --out tmp/shots/settings.png` 出图可读,明 / 暗 / 尺寸参数生效。
- [x] A6 预览规格:标题字号字重、正文 16/26、行内码样式、链接色、表格边框 / 表头、列表标记、
      引用左线逐项对照 visual-baseline。
- [x] A7 侧栏规格:行高 30 / 高亮 28 / 圆角 9 / 缩进 14 / 图标 18;宽 280 可拖 240–800;宫格入口侧栏顶部可见。
- [x] A8 宫格:窗口宽 1440 时 4 列、1180 时 3 列;文档卡显示真快照(首开异步填充、二次进入哈希
      缓存命中即显),缓存未热时回退文本微缩卡;文件夹卡 / 「N 项」形态齐;面包屑下钻可用。
- [x] A9 设置:七分区与原版一致;并发为 chip 组;provider 三件可用(服务卡片行 / 添加服务对话框 / 编辑双栏对话框)。
- [x] A10 编辑器:mono 字体统一;行号评估结论已登记(research/02 或 backlog)。
- [x] A11（一票否决）回归:`--mock-translator` 端到端(打开 → 翻译 → 中断 → 缓存 → 导出 .zh.md)
      与文件全流程(打开 / 编辑 / Ctrl+S / 关窗确认)零回归——UI 重做不得破坏已验收的逻辑链路。

## 7. 依赖与风险

- **所有者目测是串行依赖**:每页须目测通过才标 L2;缓解——W1b shot 让 AI 先自检一轮,按页攒截图
  批量目测,不阻塞后续页开发,但 A4 未过不得收尾。
- cpui `integrated_title_bar` / 多行测量用法待核实(W1 前置);若框架能力缺失:app 层补救或登记 ADR 降级,
  不静默带过。
- 快照渲染开销(每文档一次布局 + shaping + 光栅化):限 worker 1~2 个、只渲染首屏 viewport、
  哈希命中跳过;若实测开销不可接受,回退文本微缩卡并如实登记(ADR-0002 后果)。
- 工作量:整层重做;组件层先行 + 逐页交付循环控制返工(风险簿见 [roadmap §5](../roadmap/00-roadmap.md))。
- cpui 0.x API 迭代(path 依赖):接触面收在 aimio-app 一层;升级窗口化、独立提交。
