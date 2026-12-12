# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-12(会话主题:**UI 验收失败返工定调 + T2 治理对齐装机**)

## 当前状态(对照 roadmap 看板)

- **治理级别:T2(标准)· 模板版本:v2.1**(2026-12-12 由 govern 技能装机;standards 00~10 齐备)。
- **看板**:`docs/design/roadmap/00-roadmap.md` §1——M0~M6 基础版 **UI 侧所有者验收未过(❌ 返工)**;
  治理对齐 ✅;**Phase-1「UI 精修重做」待立项**(phase 合同未写,写完定稿才能动代码)。
- 版本控制:本地 git(5 个 M0~M6 提交);无远端;无 tag。
- 逻辑层(五 crate + 1,654 行集成测试)与翻译编排不受返工影响,资产保留。

## 上一轮完成了什么(3~5 条)

- 所有者 18 张截图对照验收(briefs/111)→ UI 判返工;差距审计定稿
  [research/03](../docs/design/research/03-ui-gap-audit-2026-12-12.md)(逐页差距 + Phase-1 立项建议)。
- T2 治理装机:standards 00~10、.agents 中枢(README/CONTEXT/模板/ponytail)、ADR 制(ADR-0001 登记进 INDEX)、
  roadmap 重写为 Phase/Q 双轨看板、pages.md 重置(全页 L0/未开始)。
- 调研沉淀:research/01(原版架构与迁移基线)、02(cpui 能力矩阵与 API 陷阱)、03(UI 差距)。
- 教训沉淀:[P-001](pitfalls/P-001-复刻UI直用框架默认样式停在L0.md)(停在 L0 就交/跳过组件层/没读视觉真源/调研不落盘)。
- 根 AGENTS.md 重写为薄索引(仓库地图 + 项目红线 + 一轮工作 + 授权边界);crates/aimio-app/AGENTS.md 区域规则。

## 下一步(按优先级,注明阻塞项)

1. **Phase-1 立项(下一会话第一件事)**:写 `docs/design/plans/phase-1-ui-rebuild.md`(合同:
   目标/做不做清单/交付形态 L 级/验收场景),依据 research/03 §3 建议(P0 硬 bug → 组件层 → 逐页:
   窗口壳+顶栏 → 预览渲染 → 侧栏 → 宫格 → 设置 → 编辑器);定稿后 `govern.py plan` 取件或直接按模板写。
2. Phase-1 P0:单标题栏(integrated_title_bar 正确启用)+ 多行文本高度测量(文字重叠)。
3. 组件层:cpui theme 映射 visual-baseline 色板 → Card/SettingRow/Chip/Kbd/胶囊导航/按钮三级 → 页面重做。
4. 每页过 standards/10 交付循环(拉起真实渲染 → 所有者目测)再进下一页。

## 未决问题

- Phase-1 范围边界:provider 对话框(添加服务网格/编辑双栏)、大纲面板是否纳入 Phase-1 还是顺延——
  在 phase 合同「不做」清单里裁决。
- `cpui` 集成标题栏的正确启用方式(源码 examples 待查,Phase-1 P0 第一步)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具的本地会话产物(gitignore 已拦,不进仓库);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。

## 关键提醒(坑/规范变更/易错点,链接 pitfalls 编号)

- **先设计文档后代码是硬规则**(standards/06;所有者 2026-12-12 立规)——任何阶段开工前置是文档定稿。
- UI 交付禁止默认停留 L0(pages.md 已全页重置);「检查绿 ≠ 完成」;所有者目测是唯一升级判据。
- cpui API 陷阱速查:[research/02 §3](../docs/design/research/02-cpui-capability.md)——
  多行文本禁手动定高、Color::hex、FontWeight u16、链尾 Drop 自动 show、children 闭包先取文案。
- 参考边界:Winc(GPL-3.0)只读禁复制;plinth(Apache-2.0)可复制留声明;quiet-md 学风格不搬码;
  路径一律先查 `local/paths.md`。
- 收尾三件套:重写 CONTEXT + 沉淀 pitfalls + `bash scripts/check-size` / `bash scripts/check-secrets`。
