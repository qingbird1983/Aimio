# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Phase-20 编辑器强化方案与设计定稿（三轮 grilling 按推荐确认，待实施）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- 上一轮已闭环：审计 33 修复全部完成、所有者验收通过并重建安装版（Q-198，`4a32afe` 行为修复 +
  `f027f6e` 代码卫生；报告 `docs/design/research/33-ponytail-audit-2026-12-24.md`）。
- **本轮（规划完成，待开工）**：Phase-20 编辑器强化方案与设计定稿（2026-12-24 grilling 三轮「按推荐」）。
  - 方案：`docs/design/plans/phase-20-editor-strengthening.md`；
    设计稿：`docs/design/specs/phase-20/00-editor-strengthening.md`。
  - 范围：M1 输入手感（定界符自动转换/自动配对/智能标点 + `Config.input_assist` 总开关）→
    M2 嵌套容器（列表项/引用/callout/脚注）内斜杠与块转换 + `Definition` 编辑态源码框 →
    M3 顶层块手柄 + 块菜单（上移/下移/复制 Markdown/删除块）+ `Alt+↑/↓` →
    M4 顶层块拖拽排序（落点指示/边缘自动滚动/Esc 取消/一步撤销）+ 收尾。
  - 口径：核心单事务一步撤销；仅 ASCII 键入触发，代码块/源码框排除定界符转换与智能标点；
    链接与引号不自动转换；嵌套容器不脱出、不含容器内块级输入规则；手柄/拖拽仅顶层块且几何取基座
    `LaidDoc`；不新增依赖、不改 cpui。
  - 不做：图片类编辑与 HTML 样式预览/远程图 GIF（随图片另开版）、多选块、属性面板、源码编辑器增强、
    1MB 性能、表格增强（维持 backlog）。
  - 看板已同步：§1 进行中（Phase-20 行）、§3 backlog 拆分（已纳入项移出、未纳入项保留）、§4 决策日志、
    §5 风险登记簿。

## 证据 / 门禁

- 本轮为规划轮，仅文档变更（方案 / 设计稿 / 看板 / CONTEXT）；未跑代码门禁。
- 提交前跑 `bash scripts/check-size`、`bash scripts/check-secrets` 与 `govern.py verify`。

## 下一步

- 待所有者开工确认后从 **Phase-20 M1** 开始；每批所有者实机验收后重建安装版（不升版本号）。
- 其余 backlog 不变：§3.1 代码卫生剩余 200~450 行函数约 22 个（未指派，待所有者安排）；§3.2/§3.3
  其余条目见 roadmap。

## 风险 / 待留意

- 图片不要再加 cpui 元素 `shadow`；缩略图路径不要在 UI 线程跑重 SVG 光栅（Q-196 既有口径不变）。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；`bash` 用 Git Bash 路径。
- 注：check-size 的 briefs（82>30）/tmp（224>20）为既有限制提醒，待沉淀清理。
