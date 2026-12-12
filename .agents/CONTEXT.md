# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**W6 宫格重做完成;下会话从 W7 设置页 provider 对话框开工**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 进行中(W1~W6 完成,W3/W5/W6 按实物返工)。
- **窗口壳/顶栏/侧栏口径**(briefs/111 实物):侧栏全高、自带头部;顶栏只覆盖主区。
  顶栏 = 面包屑 + 布局分段 + 主题 + 更多(…)+ 窗口控制;打开/文件夹、宫格、设置、翻译、导出在「更多」。
- **侧栏**:顶部两图标 + 当前工作区行 + 自绘展开文件树(行高 30/高亮 28/圆角 9/缩进 14/图标 18)
  + 其他工作区根行 + 底部设置。分隔 = 侧栏右缘内 4px 抓取区 + 编辑器自身边框(无双线、无白缝)。
- **宫格(W6 新口径)**:canvas 全自绘卡片。文件夹 = 顶部标签 + 灰背板 + 三张朝右上错开的叠纸
  + 名称/N 项;文档卡 = 白纸 + 标题 + 排版缩略(标题/列表点/引用竖线/代码底,文件头 4KB、mtime 缓存)。
  4 列自适应、卡宽高比 1.2、页边 24、间距 20;悬停 `ui.animate` 抬升 2px(文件卡阴影 + accent 边,
  文件夹纸张上浮放大 + 纸下投影 + 背板加深);暗色下纸比背板亮一档;面包屑并入顶栏。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- W6 宫格从「图标 + 名」改为 canvas 自绘:文件夹造型(标签/背板/叠纸)、文档卡排版缩略、
  N 项、4 列 1.2 比例;缩略解析按 Markdown 块类型分层并缓存 mtime。
- 放弃 `ui.grid`:实测 `aspect_ratio` 在 wrap 单元内不生效(卡高塌成内容高),
  改为自算列数/卡宽/卡高,并修 `available_width` 与实际视口的 6px 偏差。
- `subtree_for` 改用 `same_path`(相对/绝对路径归一),修「点进子目录后宫格为空」。
- 宫格面包屑移入顶栏(目录链可点回退),页内不再重复一行。
- `tests/layout.rs` 增加宫格几何测试:同行 y、统一宽高、1.2 比例、列距 20、4 列不出窗、
  下钻后卡宽一致;两个测试改用独立临时目录(并发不再互删)。

## 下一步(下会话从这里开工;按合同 §2 顺序)

1. **W7 设置页收尾**(第一动作):provider 三件对话框(新增/编辑/删除)与并发 chip 组;
   先按 briefs/111 原版设置页逐项对照(briefs/111 的 2054xx~2056xx 一组)。
2. W8 编辑器(行号 + 高亮是渲染升级,先做视觉骨架)→ W9 对话框/空态 → W10 收尾(HUD/README/报告)。
3. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **W1~W6 视觉待所有者目测**(L2 判据只在所有者,P-001)。
- 宫格已知缺口:原版是整页排版快照(现为文本缩略,ADR-0001 降级)、目录间缩放过场、
  卡片悬浮时的 +/⋯ 快捷按钮(右键菜单已覆盖功能)。
- 侧栏剩余差异:当前工作区行终态、拖宽手感实机确认。
- 预览已知缺口:SVG data URL 图片按链接占位、表格列宽由内容决定、大纲面板本体未实现。
- briefs 阶段截图 20 张 + 111 的 18 张,超 check-size 软上限;W10 清理(shot 可重生成)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **实物复核纪律**:research/03 的文字描述会失真。开页前把 briefs/111 的**原版半屏裁出来**
  (System.Drawing 裁右半到 tmp/audit)逐项对照;自检用 shot + 逐像素取色,不整图目测。
- **canvas 是精修页面的主力**:`ui.canvas(w, h).paint(|p| …)`,`p.size()` 给实际尺寸,
  `p.rounded/rect/text(Font::ui(n).bold())/measure` 齐全;文字按估算宽度截断——
  `measure` 对中文走回退字体偏窄,按它截会压出纸边。
- **cpui 布局陷阱**:`aspect_ratio` 在 grid/wrap 单元内不生效(卡高塌陷);`available_width`
  与实际视口差几像素,自算网格要留余量;`children_with_response` 返回 `(值, Response)`,
  容器的 Response 不一定有 hover(bg 才命中),拿子元素(如 canvas)的 response 更稳。
- **cpui `tree` 组件不要用于精修页面**:图标色/尺寸、缩进、高亮圆角都是内部常量。
  彩色图标本身不受限(`ui.icon(...).size(18).text_color(...)`);同类限制优先自绘小组件。
- **窗口壳**:侧栏全高、顶栏只在主区;分隔用侧栏内 4px 抓取区 + 编辑器自身边框,不用 `ui.resizable`。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- shot:`cargo run -p aimio-app --example shot -- --page gallery --path . --workspace .
  --size 1440x900 --hover 430,200 --out tmp/shots/x.png`(pages: empty/document/preview/
  settings[/分区]/gallery;`--hover x,y` 拍悬停态)。
- UI 交付循环:AI 先对照实物 + shot 自检 → 修 → 所有者目测(唯一 L2 判据,P-001)。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明,本轮只参考思路未搬码;
  quiet-md 学风格不搬码。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
