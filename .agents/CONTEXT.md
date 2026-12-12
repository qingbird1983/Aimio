# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**Phase-1 W3 窗口壳 + 顶栏完成;下会话从 W4 预览渲染开工**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。
- **Phase-1「UI 精修重做」进行中**——[plans/phase-1-ui-rebuild.md](../docs/design/plans/phase-1-ui-rebuild.md)
  是范围合同;顺序 W1 → W1b → W2 → W3~W9 → W10,每页目标 L2、验收 = 对照 briefs/111
  + 所有者目测 + 逻辑链路零回归(A1~A11)。
- **W1 完成**:单标题栏 `decorations(false)`;段落 `rich_text.line_height`;`ui.set_title` 文件名。
- **W1b 完成**:`examples/shot.rs` 离屏出图(`--page` 含 `settings/<分区>`、`--tree` 元素树)。
- **W2 完成**:`tokens.rs` 视觉唯一真源;`components.rs` Card / SettingRow / group_label,
  设置页六个分区 + provider 列表已接入;Chip=segmented、导航=sidebar_item。
- **W3 完成**:顶栏分组(面包屑 muted/当前 500 + 图标分段 + 翻译组 + 图标组 + 贴边窗口控制,
  组间 1px 竖线);设置/宫格/空态隐藏文档动作组;侧栏收起 12 / 展开 28 缩进;窗口控制贴右。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- W2 token/组件 + 设置页接入;快捷键动作名走 i18n(8 条 Shortcut*)。
- W3 顶栏重写:`bar` 分组、`divider`(1px×20/mx6)、图标分段(Code/SplitView/Eye + tooltip)、
  面包屑当前项 500、窗口控制 gap 0 贴右;`--page settings` 顶栏显示 "设置"、宫格显示 "文档库"。
- shot 自检图:briefs/assets/phase-1/w3-{document,document-dark,empty,settings}.png。

## 下一步(下会话从这里开工;按合同 §2 顺序)

1. **W4 预览渲染(飞书主题)**(第一动作):读 [visual-baseline](../docs/design/ui/visual-baseline.md)
   §1/§2 + [research/03 §2.3](../docs/design/research/03-ui-gap-audit-2026-12-12.md),按项改
   `md_view.rs` / `md_inline.rs` / `document_theme.rs` / `panes.rs`:
   - 标题 26/22/20/18 字重 500(已有)+ 标题与正文节奏;
   - 正文 16/26(已修);行内码浅灰底 + 细边框 + 圆角 4;链接主题蓝;粗体 700;
   - 表格:圆角 8、外框/行线 `#e5e6eb`、表头 `#f2f3f5`、14/22(当前 cpui table 样式待修);
   - 列表标记 `#1456f0`、引用左线 `#bbbfc4`、分割线 `#1f232926`;
   - 正文列宽三档(标准/较宽/全宽)在预览生效;图片水平居中 + 题注 12 灰;
   - 大纲面板样式精修只做样式(停靠/悬浮/跳转逻辑不动)。
   shot:`--page preview --path tmp/samples/sample.md`,对照 `briefs/111` 预览截图(205135/205210 等)。
2. W5 侧栏 → W6 宫格 → W7 设置整页 → W8 编辑器 → W9 对话框 → W10 收尾。
3. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **W1/W3 实机验证待所有者目测**(`cargo run -p aimio-md`):系统标题栏消失、边缘缩放、
  最大化/贴靠、顶栏悬停与拖拽只能实机看(A2 一票否决项)。
- 顶栏"未激活变淡"与窗口控制 44×48 满高未做(cpui button 固定 32 高);W10 视觉润色时评估。
- shot 的 gallery 页离屏下只有空宫格(后台扫描结果未到)——W6 快照管线一并解决。
- 设置页控件宽度未统一(语言 160 / 启动 200 / 模型 220),W7 统一。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`;
  新代码不得写裸 hex / 裸字号 / 裸间距(控件宽度等布局值逐步收敛)。
- **cpui API 陷阱**(research/02 §3):`integrated_title_bar` 仅 macOS;多行段落禁定高;
  `ui.title` 是绘制、`ui.set_title` 才是窗口标题;`Color::hex`、`FontWeight` u16、链尾 Drop 自动 show。
- **分组节奏**:竖线 = `ui.column().w(1.).h(20.).mx(6.).bg(theme.border)`,不要用 separator(会占满)。
- **breadcrumb 当前项** 500(`font_medium`),父级 muted;字号 13 = `font_size_sm + 1`。
- shot:`cargo run -p aimio-app --example shot -- --page preview --path tmp/samples/sample.md
  --size 1440x900 --out tmp/shots/x.png`;样本文档先 `cargo run -p xtask -- samples`。
- UI 交付循环:AI 先 shot 自检 → 对照基准修 → 所有者目测(唯一 L2 判据,P-001 不变);「检查绿 ≠ 完成」。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  路径先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
