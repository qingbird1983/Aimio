# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**Phase-1 W1 硬 bug + W1b shot 自检工具完成;下会话从 W2 开工**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。
- **Phase-1「UI 精修重做」进行中**——
  [plans/phase-1-ui-rebuild.md](../docs/design/plans/phase-1-ui-rebuild.md) 是范围合同。
  实施顺序 W1 → W1b → W2 → W3~W9 → W10,每页目标 L2、验收 = 逐页对照 briefs/111 原版截图
  + 所有者目测 + 逻辑链路零回归(A1~A11)。
- **W1 完成**:双标题栏(`decorations(false)` + 自绘顶栏)、段落多行重叠(`rich_text.line_height`)、
  窗口标题误用 `ui.title`(改 `ui.set_title`,只显示文件名)三处 P0 已修;
  cpui 用法核实沉淀 research/02 §3 纪律 10~12。
- **W1b 完成**:`crates/aimio-app/examples/shot.rs` 离屏出图可用(empty/document/preview/settings/
  gallery;`--page/--size/--theme/--path/--out/--tree`);cpui-test 与 cpui-render 只在
  aimio-app dev-dependencies,正式产物零新增依赖。自检图存 `briefs/assets/phase-1/`。
- 门禁全绿:`cargo fmt --check` / `clippy --all-targets -D warnings` / `cargo test --locked` /
  `check-size` / `check-secrets`。
- 版本控制:本地 git(main);无远端;无 tag。逻辑层五 crate 未动。

## 上一轮完成了什么(3~5 条)

- W1:核实 `integrated_title_bar` 仅 macOS(源码 app.rs 与 zh-CN guide),Windows 单标题栏必须
  `decorations(false)`;段落容器 `.h(26)` 定高是重叠根因;`ui.title` 是绘制元素、`ui.set_title` 才是
  窗口标题(误用导致顶部多一行全路径标题)。
- W1b:shot 工具落地——cpui-test `Harness::with` + `Setup(size/theme/fonts)` →
  `settle()` → `snapshot()` → `cpui_render::png::encode` 写 PNG;字体用 `FontSet::default()`
  (机器字体,中文可显示,不追求跨机逐像素)。
- `lib.rs` 增加 `#[doc(hidden)] pub fn offscreen(page, path, dark) -> impl cpui::App`,
  `boot::offscreen` 用默认配置 + mock provider,不读不写真实配置(截图不污染用户数据)。

## 下一步(下会话从这里开工;按合同 §2 顺序)

1. **W2 组件层**(第一动作):读 [visual-baseline](../docs/design/ui/visual-baseline.md) +
   [research/03 §3.2](../docs/design/research/03-ui-gap-audit-2026-12-12.md) + [pages.md](../docs/design/ui/pages.md);
   先做 theme token(cpui `Theme` 映射色板、间距/圆角/字号/字重常量,禁裸值),再建
   `components/`(Card / SettingRow / Chip / Kbd / Segmented 样式 / 导航胶囊 / 按钮三级 /
   开关滑杆统一 / 对话框容器 / 图标出口)。组件层被 ≥2 页复用视为达标(合同 §3)。
2. **每页交付循环(W3 起)**:`cargo run -p aimio-app --example shot -- --page …` 自检截图 →
   对照基准修 → 截图存 `briefs/assets/phase-1/` → 所有者目测 → 下一页。
3. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- **W1 的真实窗口验证待所有者目测**:离屏图证明内容/段落已修,但 `decorations(false)` 的
  系统标题栏消失、边缘缩放、最大化/贴靠、阴影圆角只能实机看(A2 一票否决项)。启动
  `cargo run -p aimio-md` 或 `aimio-md.exe` 验证即可。
- shot 的 gallery 页在离屏下扫描结果未到(后台线程),只显示空宫格——属 W6 快照管线的数据准备,
  W1b 不阻塞。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **先设计文档后代码是硬规则**(standards/06)——W1/W1b 属合同内工作,已直接动代码;
  范围外变更先修订合同。
- **cpui API 陷阱**(research/02 §3):`integrated_title_bar` 仅 macOS;多行段落禁手动定高,
  用 `rich_text.line_height`;`ui.title` 是绘制、`ui.set_title` 才是窗口标题;`Color::hex`、
  `FontWeight` u16、链尾 Drop 自动 show、children 闭包先取文案。
- **shot 自检命令**:`cargo run -p aimio-app --example shot -- --page preview --path
  tmp/samples/sample.md --size 1400x900 --out tmp/shots/preview.png`(样本文档先
  `cargo run -p xtask -- samples`;xtask 别名 `.cargo/config.toml` 当前缺失,直接用 `cargo run -p xtask`)。
- UI 交付循环:**AI 先 shot 自检** → 对照基准修 → 所有者目测(唯一 L2 判据,P-001 不变);
  「检查绿 ≠ 完成」。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  rune(MIT)栈不同不搬码;路径先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`
  (Windows 用 `C:\Program Files\Git\bin\bash.exe`)。
