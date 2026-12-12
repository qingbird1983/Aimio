# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**离屏渲染调研定案(rune→cpui-test)+ Phase-1 合同修订,待定稿**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**。
- **看板**:`docs/design/roadmap/00-roadmap.md` §1——M0~M6 UI 侧验收未过(❌ 返工);治理对齐 ✅;
  **Phase-1 合同(草稿修订版)待所有者定稿**——含离屏调研带来的 W1b(自检工具)与 W6(真快照)修订。
- **离屏渲染定案(ADR-0002)**:rune(MIT,GPU 栈)不移植、仅参考工作流;**cpui 官方测试 crate
  `cpui-test` 提供无窗口渲染**(Harness:尺寸/主题/字体可设、脚本输入、`snapshot()` 公开帧像素、
  `cpui_render::png::encode`)——research/02「无离屏渲染」结论已修正。
- 版本控制:本地 git;无远端;无 tag。逻辑层五 crate 不受返工影响。

## 上一轮完成了什么(3~5 条)

- **rune 调研 + cpui 离屏可行性**(所有者指示,Phase-1 定稿前置):结论「不移植 rune 代码
  (GPU/wgpu 栈),采纳 cpui-test Harness」;三路线对比与证据链在
  [research/04](../docs/design/research/04-offscreen-render.md)。
- **ADR-0002 生效**:离屏渲染统一走 cpui-test Harness,两个用途——W1b AI 自检工具
  `aimio-app/examples/shot.rs`(P-001「AI 看不到自己渲染结果」根因的机制修复)、W6 宫格真快照
  管线(首屏渲染→下采样→PNG→内容哈希缓存,未热回退文本微缩卡);ADR-0001 快照降级项升级,
  其余降级不变。
- **Phase-1 合同修订**(草稿):加 W1b 单元、W6 升级真快照、验收加 A5b(shot 出图)/ A8 改
  真快照判据;不做清单删除「离屏快照」、新增「快照精修」边界。
- 登记链齐:ADR INDEX、ADR-0001 头部修订注、research/02 缺口表修正、roadmap(backlog/风险/
  决策日志)、CHANGELOG、local/paths.md 登记 rune(工作流范本,栈不同不搬码)。

## 下一步(按优先级,注明阻塞项)

1. **所有者定稿 Phase-1 合同**(阻塞项:所有者确认;含离屏修订,有意见先改再定稿)。
2. W1 P0 硬 bug:核实 cpui `integrated_title_bar` 与多行文本测量正确用法(结论沉淀 research/02)
   → 修单标题栏 + 文字重叠。
3. W1b shot 自检工具(ADR-0002 已定设计;cpui-test 入 aimio-app dev-dependencies)。
4. W2 组件层 → W3~W9 逐页:每页「shot AI 自检 → 对照基准修 → 截图存 briefs/ → 所有者目测」。

## 未决问题

- 无新增;待所有者定稿时对合同整体(含离屏修订)拍板。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **先设计文档后代码是硬规则**(standards/06)——合同定稿前禁动代码。
- **cpui-test Harness 是离屏渲染正解**(ADR-0002/research/04):不要再说「cpui 无离屏能力」;
  用途 A 自检工具(dev-dependencies,红线不破)、用途 B 快照管线(std::thread worker + waker,
  worker 限 1~2、只渲首屏、哈希命中跳过)。
- UI 交付循环已升级:**AI 先 shot 自检** → 对照 visual-baseline/briefs/111 修 → 所有者目测
  (唯一升级判据,P-001 不变)。
- cpui API 陷阱速查:[research/02 §3](../docs/design/research/02-cpui-capability.md)。
- 参考边界:Winc(GPL)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  rune(MIT)栈不同不搬码、学工作流;路径先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `check-secrets`。
