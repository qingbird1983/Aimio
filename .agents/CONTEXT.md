# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**Phase-1 合同定稿 + 离屏渲染定案;下会话从 W1 开工**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。
- **Phase-1「UI 精修重做」合同已定稿**(2026-12-12 所有者确认)——
  [plans/phase-1-ui-rebuild.md](../docs/design/plans/phase-1-ui-rebuild.md) 是范围合同,
  **现在可以动代码**;实施顺序 W1 → W1b → W2 → W3~W9 → W10,每页目标 L2、验收 =
  逐页对照 briefs/111 原版截图 + 所有者目测 + 逻辑链路零回归(A1~A11)。
- **离屏渲染定案(ADR-0002)**:cpui 官方测试 crate `cpui-test` 的 Harness 提供无窗口渲染
  (尺寸/主题/字体可设、脚本输入、`snapshot()` 公开帧像素、`cpui_render::png::encode`);
  rune(MIT,GPU 栈)不移植代码、仅参考工作流。research/02「无离屏渲染」旧结论已修正。
- 版本控制:本地 git(main,7 个提交);无远端;无 tag。逻辑层五 crate 不受返工影响。

## 上一轮完成了什么(3~5 条)

- Phase-1 合同定稿:W1 P0 硬 bug → W1b 离屏自检工具(shot)→ W2 组件层 → W3~W9 逐页
  (窗口壳顶栏 / 预览 / 侧栏 / 宫格真快照 / 设置含 provider 三件 / 编辑器 / 对话框空态)→ W10 收尾。
- rune 调研 + cpui 离屏可行性:[research/04](../docs/design/research/04-offscreen-render.md)、
  [ADR-0002](../docs/design/adr/ADR-0002-offscreen-via-cpui-test.md)(两个用途:AI 自检工具 +
  宫格真快照管线;ADR-0001 快照降级项升级,其余降级不变)。
- 登记链:ADR INDEX / ADR-0001 头部修订注 / research/02 缺口表修正 / roadmap / CHANGELOG /
  local/paths.md(rune 登记为工作流范本)。

## 下一步(下会话从这里开工;按合同 §2 顺序)

1. **W1 P0 硬 bug**(第一动作):
   a. 查 cpui 源码 examples/doctest 核实 `integrated_title_bar` 正确启用方式 → 修双标题栏;
   b. 查多行文本测量正确用法(research/02 §3 纪律 9:多行禁手动定高)→ 修预览段落文字重叠;
   c. 结论沉淀 research/02;两处复现场景消失 = W1 完成(合同一票否决项 A2/A3)。
2. **W1b shot 自检工具**:`crates/aimio-app/examples/shot.rs`(cpui-test 入 aimio-app
   **dev-dependencies**,红线不破);设计已定稿(research/04 §4A / ADR-0002)。
3. **W2 组件层** → **W3~W9 逐页**:每页「shot AI 自检 → 对照 visual-baseline/briefs/111 修 →
   截图存 briefs/ → 所有者目测」再进下一页。
4. 每轮开工步骤 0:债务清点(backlog + 本卡未决 + 上轮移交)。

## 未决问题

- 无(合同定稿时已全部裁决;实施中新问题按 standards/08 记 backlog 或修订合同)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **先设计文档后代码是硬规则**(standards/06)——W1 属合同内工作,可直接动代码;
  范围外变更先修订合同。
- **cpui-test Harness 是离屏渲染正解**(ADR-0002):自检工具 dev-deps、快照管线 std::thread
  worker + waker(worker 限 1~2、只渲首屏、哈希命中跳过)。
- UI 交付循环:**AI 先 shot 自检** → 对照基准修 → 所有者目测(唯一 L2 判据,P-001 不变);
  「检查绿 ≠ 完成」。
- cpui API 陷阱速查:[research/02 §3](../docs/design/research/02-cpui-capability.md)——
  多行文本禁手动定高、Color::hex、FontWeight u16、链尾 Drop 自动 show、children 闭包先取文案。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  rune(MIT)栈不同不搬码、学工作流;路径先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`。
