# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**Phase-1 W2 组件层完成;下会话从 W3 窗口壳 + 顶栏开工**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。
- **Phase-1「UI 精修重做」进行中**——
  [plans/phase-1-ui-rebuild.md](../docs/design/plans/phase-1-ui-rebuild.md) 是范围合同。
  顺序 W1 → W1b → W2 → W3~W9 → W10,每页目标 L2、验收 = 对照 briefs/111 + 所有者目测
  + 逻辑链路零回归(A1~A11)。
- **W1 完成**:双标题栏 → `decorations(false)` + 自绘顶栏;段落重叠 → `rich_text.line_height`;
  窗口标题 → `ui.set_title` 且只显示文件名。cpui 用法沉淀 research/02 §3 纪律 10~12。
- **W1b 完成**:`examples/shot.rs` 离屏出图,`--page`(含 `settings/translation` 等分区)、
  `--size/--theme/--path/--out/--tree`;cpui-test / cpui-render 只在 dev-dependencies。
- **W2 完成**:`tokens.rs` 是界面视觉唯一真源(间距刻度 4/8/12/16/24、设置导航宽、
  主题覆盖:次按钮底色 / 控件 6-8 / 卡片 12 圆角 / 行高 30);`components.rs` 提供
  `card`、`setting_row`、`group_label`,已接入设置页六个分区与 provider 基座列表。
  Chip 组 = `segmented().small()`、导航胶囊 = `sidebar_item`(cpui 内置,不重复包装)。
  设置页 pages.md 等级 L0 → L1(W2 接入;L2 待 W7 重做后目测)。
- 门禁全绿:`cargo fmt --check` / `clippy --all-targets -D warnings` / `cargo test --locked` /
  `check-size` / `check-secrets`。版本控制:本地 git(main);无远端;无 tag。

## 上一轮完成了什么(3~5 条)

- W1 三处 P0(`decorations(false)` / 段落行高 / `ui.set_title`)与 research/02 沉淀。
- W1b shot 工具 + `lib.rs` 的 `offscreen` / `theme` 隐藏入口(示例与实机同一套主题)。
- W2 token/组件:设置页与翻译分区的行控件、分组卡片、行线内缩、provider 空态文案;
  快捷键页动作名走 i18n(`Shortcut*` 8 条),不再显示 `save`/`mod-s` 式英文 id。

## 下一步(下会话从这里开工;按合同 §2 顺序)

1. **W3 窗口壳 + 顶栏**(第一动作):对照 research/03 §2.1 与 briefs/111——
   自绘标题栏唯一(已修);顶栏按钮分组(左=布局分段+翻译组,右=图标按钮组)、分组间距;
   居中面包屑;窗口控制一排;`window_focused` 时顶栏变淡(可选);拖拽区保持。
   先 `cargo run -p aimio-app --example shot -- --page document --path tmp/samples/sample.md`
   看现状,改后出图对照。
2. W4 预览渲染 → W5 侧栏 → W6 宫格 → W7 设置整页 → W8 编辑器 → W9 对话框 → W10 收尾。
3. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **W1 实机验证待所有者目测**(`cargo run -p aimio-md`):系统标题栏消失、边缘缩放、
  最大化/贴靠只能实机看(A2 一票否决项)。
- shot 的 gallery 页离屏下只有空宫格(后台扫描结果未到)——W6 快照管线一并解决。
- 设置页控件宽度尚不统一(语言 160 / 启动 200 / 模型 220),W7 整页重做时统一。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **token 单一真源**:界面颜色/字号/间距/圆角只从 `tokens::app_theme` 与 `components` 取;
  文档阅读区仍走 `document_theme`。新组件不得写裸 hex / 裸字号 / 裸间距。
- **组件不重复包装**:按钮三级 / 开关 / 滑块 / 分段 / 对话框 / `kbd` / `badge` 用 cpui 原控件;
  导航胶囊用 `sidebar_item`。只有 Card / SettingRow / 分组标题这类原版层才自建。
- cpui API 陷阱(research/02 §3):`integrated_title_bar` 仅 macOS;多行段落禁手动定高;
  `ui.title` 是绘制、`ui.set_title` 才是窗口标题;`Color::hex`、`FontWeight` u16、链尾 Drop 自动 show。
- shot 自检:`cargo run -p aimio-app --example shot -- --page settings/translation --size 1400x900
  --theme dark --out tmp/shots/x.png`;样本文档先 `cargo run -p xtask -- samples`。
- UI 交付循环:AI 先 shot 自检 → 对照基准修 → 所有者目测(唯一 L2 判据,P-001 不变);「检查绿 ≠ 完成」。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  路径先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
