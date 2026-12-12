# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**Phase-1 立项——合同草稿已写,待所有者定稿**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**(2026-12-12 由 govern 技能装机;standards 00~10 齐备)。
- **看板**:`docs/design/roadmap/00-roadmap.md` §1——M0~M6 基础版 UI 侧验收未过(❌ 返工);
  治理对齐 ✅;**Phase-1 合同草稿已写**([phase-1-ui-rebuild.md](../docs/design/plans/phase-1-ui-rebuild.md)),
  **待所有者定稿**——定稿前不动代码。
- 版本控制:本地 git(5 个 M0~M6 提交 + 治理提交 97a7ff2);无远端;无 tag。
- 逻辑层(五 crate + 1,654 行集成测试)与翻译编排不受返工影响,资产保留。

## 上一轮完成了什么(3~5 条)

- **Phase-1 立项**:合同草稿 `plans/phase-1-ui-rebuild.md`(依据 research/03 §3)——
  目标 UI 层 L0→L2;工作单元 W1 P0 硬 bug(单标题栏 / 多行测量)→ W2 组件层(token + Card /
  SettingRow / Chip / Kbd / 胶囊导航 / 按钮三级 / 对话框容器)→ W3~W9 逐页(窗口壳顶栏 / 预览 /
  侧栏 / 宫格 / 设置含 provider 三件 / 编辑器 / 对话框空态)→ W10 收尾;验收 A1~A11(一票否决:
  门禁 / 双标题栏 / 文字重叠 / 逐页目测 / 逻辑回归);不做清单 8 条(渲染升级 / 富编辑器 / 离屏快照 /
  滚动同步逻辑 / 毛玻璃 / 逻辑层变更等)。
- **两个未决问题的裁决已写进合同**(待所有者定稿时确认):provider 对话框 → **做**(W7,依据
  research/03 §3.3 原文);大纲面板 → **样式精修做**(W4),滚动同步逻辑 → **不做**(不做清单)。
- roadmap §1.1 Phase-1 行更新(范围 / 设计文档 / 状态)。

## 下一步(按优先级,注明阻塞项)

1. **所有者定稿 Phase-1 合同**(阻塞项:所有者确认;有意见先改合同再开工)——通过后把状态改「定稿」。
2. W1 P0 硬 bug:先核实 cpui `integrated_title_bar` 与多行文本测量的正确用法(查 cpui 源码
   examples/doctest,结论沉淀 research/02)→ 修单标题栏 + 文字重叠。
3. W2 组件层:token 映射 visual-baseline 色板 → 基础组件 → 后续页面全部组件拼装。
4. W3~W9 逐页:每页过 standards/10 交付循环(拉起真实渲染 → 截图存 briefs/ → 所有者目测)再进下一页。

## 未决问题

- 无新增(上轮两项范围裁决已写入合同 §2,定稿时由所有者最终确认)。
- cpui `integrated_title_bar` 正确启用方式(W1 第一步,前置核实,未解决不动 W1 代码)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **先设计文档后代码是硬规则**(standards/06;所有者 2026-12-12 立规)——Phase-1 合同定稿前禁动代码。
- UI 交付禁止默认停留 L0(pages.md 全页重置);「检查绿 ≠ 完成」;所有者目测是唯一升级判据(P-001)。
- cpui API 陷阱速查:[research/02 §3](../docs/design/research/02-cpui-capability.md)——
  多行文本禁手动定高、Color::hex、FontWeight u16、链尾 Drop 自动 show、children 闭包先取文案。
- 参考边界:Winc(GPL-3.0)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  路径一律先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `bash scripts/check-secrets`。
