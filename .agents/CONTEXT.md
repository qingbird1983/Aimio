# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-13(会话主题:**W3/W5 按 briefs/111 实物复核返工;下会话从 W6 宫格开工**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。Phase-1 进行中(W1~W5 完成,W3/W5 已返工)。
- **窗口壳最终口径(briefs/111 实物)**:侧栏占满窗口高度、自带头部;顶栏只覆盖主区。
  文档页顶栏 = 面包屑(左对齐)+ 布局分段 + 主题 + 更多(…)+ 窗口控制;
  打开/文件夹、宫格、设置、翻译、导出全部收在「更多」菜单。
- **侧栏最终口径**:顶部右侧两图标(添加文件夹 / 收起);下面当前工作区行(高亮胶囊 + ∨)
  + **展开文件树**(目录行 chevron + 文件夹图标,点击展开/收起;文件行蓝色图标;缩进 14/级)
  + 其他工作区根行(点行切换);底部齿轮「设置」。树是自绘列表,行高 30 / 高亮 28 /
  圆角 9 / 图标 18(原版规格)。
- **空态**:纯文本(标题 + 两行说明),无图标按钮。
- 已实机启动验证(2026-12-12 修 `mod-backquote` panic 后);W1/W3/W5 视觉仍待所有者目测。
- 门禁全绿:`fmt` / `clippy --all-targets -D warnings` / `test --locked` / `check-size` /
  `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- 按 briefs/111 原版半屏逐项复核,发现 W3/W5 结构性跑偏:顶栏横跨全窗、工作区做成下拉、
  顶栏按钮铺满、空态带图标按钮。
- 返工:`root` 改为 侧栏全高 + 主区 column(顶栏+内容);`title_bar` 动作收敛;`sidebar`
  恢复 当前工作区行 + 树 + 其他根行;`panes::render_empty` 纯文本;`translate_group` 拆成
  顶栏进度 + 更多菜单项。
- 修正 research/03 §2.1/§2.2 与实物不符的描述(面包屑左对齐、侧栏不是下拉、顶栏只有 4 组)。
- 真实启动验证通过(4 秒常驻)。

## 下一步(下会话从这里开工;按合同 §2 顺序)

1. **W6 宫格 + 真快照管线**(第一动作):读 [research/03 §2.5](../docs/design/research/03-ui-gap-audit-2026-12-12.md)、
   [research/04 §4B](../docs/design/research/04-offscreen-render.md):
   - **先裁 briefs/111 原版宫格图(205135/205432)逐项对照**(卡片尺寸/圆角/间距/文件夹造型/
     底部「N 项」/顶栏 + 与 …);
   - 文档卡 = 真快照(cpui-test Harness 后台渲染首屏 → 下采样 scale≈0.28 → PNG → 哈希缓存),
     未热回退文本微缩卡;文件夹卡 = canvas 背板 / tab / 倾斜纸 / 前片;
   - 列数公式(1440→4 / 1180→3)、面包屑下钻、悬停动效;
   - 宫格主区已有侧栏(本轮已并入窗口壳),顶栏只保留 + / … / 窗控。
2. W7 设置整页 → W8 编辑器 → W9 对话框 → W10 收尾。
3. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **W1/W3/W5 视觉待所有者目测**。已确认能启动(空态窗口);交互(拖宽/切换/缩放/贴靠)
  只能实机看(A2 一票否决项)。
- 侧栏剩余差异:目录展开箭头常显(原版可能 hover 才显现)、底部设置按钮居中(原版左对齐)。
  树规格(行高/高亮/圆角/缩进/图标)与文件图标颜色已对齐。
- 预览已知缺口:SVG data URL 图片按链接占位、表格列宽由内容决定、大纲面板本体未实现。
- 宫格卡片 / 快照管线未做(W6)。
- briefs 阶段截图 20 张 + 111 的 18 张,超 check-size 软上限;W10 清理(shot 可重生成)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **实物复核纪律(本轮教训)**:research/03 的文字描述会失真(面包屑居中、侧栏下拉都是错的)。
  开页前先把 briefs/111 的**原版半屏裁出来**(System.Drawing 裁右半到 tmp/audit)逐项对照:
  窗口壳归属、顶栏动作、侧栏层级、行高/圆角/图标、空态形态。不要只对照自己生成的图。
- **窗口壳**:侧栏全高、`title_bar::root` 用 resizable(侧栏|主区 column);顶栏只在主区。
  resizable 第一栏 `h_fill` 不生效,侧栏用 `window_size().1` 显式高度。
- **cpui API 陷阱**(research/02 §3):`integrated_title_bar` 仅 macOS;多行段落禁定高;
  `ui.title` 是绘制、`ui.set_title` 才是窗口标题;图片 `size()` 不保比例;快捷键键名只认
  命名表与单字符(反引号写成 mod- 加反引号,不能写 backquote);`children_with_response`
  返回 `(值, Response)`;弹菜单用 `ui.popover(&trigger_response)`。
- **cpui `tree` 组件不要用于精修页面**:图标色/尺寸、缩进、高亮圆角都是内部常量。
  彩色图标本身不受限(`ui.icon(...).size(18).text_color(...)`),自绘行即可全部对齐;
  侧栏树已自绘(W5),W6/W7 遇到同类限制优先自绘小组件,不要登记成"框架做不了"。
- **token 单一真源**:界面 token 在 `tokens.rs`,文档阅读区在 `document_theme.rs`。
- **树规格**:行高 30 / 高亮 28 由 theme.row_height;圆角/缩进/图标是 cpui tree 常量。
- shot:`cargo run -p aimio-app --example shot -- --page document --path tmp/samples/sample.md
  --workspace tmp/samples --size 1440x900 --out tmp/shots/x.png`。
- UI 交付循环:AI 先对照实物 + shot 自检 → 修 → 所有者目测(唯一 L2 判据,P-001 不变)。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
