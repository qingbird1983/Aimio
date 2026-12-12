# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**Phase-1 W4 预览渲染完成;下会话从 W5 侧栏开工**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。
- **Phase-1「UI 精修重做」进行中**——[plans/phase-1-ui-rebuild.md](../docs/design/plans/phase-1-ui-rebuild.md)
  是范围合同;顺序 W1 → W1b → W2 → W3~W9 → W10,每页目标 L2、验收 = 对照 briefs/111
  + 所有者目测 + 逻辑链路零回归(A1~A11)。
- **W1 完成**:单标题栏 `decorations(false)`;段落 `rich_text.line_height`;`ui.set_title` 文件名。
- **W1b 完成**:`examples/shot.rs` 离屏出图(`--page` 含 `settings/<分区>`、`--tree` 元素树)。
- **W2 完成**:`tokens.rs` 视觉唯一真源;`components.rs` Card / SettingRow / group_label。
- **W3 完成**:顶栏分组(面包屑 muted/当前 500 + 图标分段 + 翻译组 + 图标组 + 贴边窗口控制,
  组间 1px 竖线);设置/宫格/空态隐藏文档动作组。
- **W4 完成**:frontmatter 默认折叠可展开;分割线文档色;引用左线撑满;块级图片居中等比 + 题注;
  表格行高 36;行内码圆角 4。shot 的 `--page preview` 现在真正是单栏预览(布局在
  `config.default_layout` 指定,否则打开文档会重置)。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- W3 顶栏重写(分组/竖线/图标分段/贴边窗口控制);设置页 "设置"、宫格 "文档库" 面包屑。
- W4 预览:frontmatter 折叠、分割线、引用线、图片居中/等比/题注、表格行高。
- shot `--page preview` 布局 bug 修复(之前截图实际是分栏)。
- 自检图:briefs/assets/phase-1/w3-*、w4-*。

## 下一步(下会话从这里开工;按合同 §2 顺序)

1. **W5 侧栏**(第一动作):读 [research/03 §2.2](../docs/design/research/03-ui-gap-audit-2026-12-12.md)
   + [pages.md](../docs/design/ui/pages.md) 侧栏行规格,改 `sidebar.rs` + `title_bar.rs`:
   - 工作区切换下拉(顶部「工作区 ∨」;多工作区可切);
   - 顶部宫格 / 文档切换入口(宫格入口必须在侧栏顶部可见,不靠顶栏图标);
   - 树规格:行高 30 / 高亮 28 / 圆角 9 / 缩进 14 / 图标 18,宽 280 可拖 240–800(宽度逻辑已有);
   - 「添加文件夹」不再裸文字按钮(次级按钮形态);底部「设置」按钮(齿轮);
   - 纯色底层次感(毛玻璃已接受降级,ADR-0001):侧栏底与主区分层。
   自检:`--page document --path tmp/samples/sample.md`(侧栏需要工作区数据;shot 目前用默认
   空配置,侧栏为空——必要时给 shot 加 `--workspace <dir>` 参数)。
2. W6 宫格(含真快照管线)→ W7 设置整页 → W8 编辑器 → W9 对话框 → W10 收尾。
3. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **W1/W3 实机验证待所有者目测**(`cargo run -p aimio-md`):系统标题栏消失、边缘缩放、
  最大化/贴靠、顶栏悬停与拖拽只能实机看(A2 一票否决项)。
- 预览已知缺口,如实登记不冒充:SVG data URL 图片按链接占位;表格列宽由内容决定;
  大纲面板本体未实现(backlog 阅读项),其样式精修随本体实现。
- shot 的 gallery 页离屏下只有空宫格(后台扫描结果未到)——W6 一并解决。
- 顶栏"未激活变淡"与窗口控制 44×48 满高未做(cpui button 固定 32 高);W10 润色时评估。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`;
  新代码不得写裸 hex / 裸字号 / 裸间距。
- **cpui API 陷阱**(research/02 §3):`integrated_title_bar` 仅 macOS;多行段落禁定高;
  `ui.title` 是绘制、`ui.set_title` 才是窗口标题;图片 `size()` 不保比例(需按
  `bitmap.size()` 自己算);`ui.available_width()` 取容器宽;`ui.local` 做帧间状态。
- **树/行规格**:侧栏行高 30、高亮 28、圆角 9、缩进 14、图标 18;`sidebar_item` 的行高来自
  `theme.row_height`(已设 30)。
- shot:`cargo run -p aimio-app --example shot -- --page preview --path tmp/samples/sample.md
  --size 1440x900 --out tmp/shots/x.png`;样本文档先 `cargo run -p xtask -- samples`。
- UI 交付循环:AI 先 shot 自检 → 对照基准修 → 所有者目测(唯一 L2 判据,P-001 不变);「检查绿 ≠ 完成」。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  路径先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
