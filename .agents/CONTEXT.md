# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-19（会话主题：**Phase-11 所见即所得编辑器完善规划定稿（写作闭环 + 轻量体验）**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~10、Q-154~Q-164 均已验收；Q-164 后安装版
  `dist/aimio-md-0.1.0-setup.exe`（0.1.0 未升）。
- **Phase-11 规划定稿（2026-12-19）**：方案 `docs/design/plans/phase-11-wysiwyg-writing-flow.md` +
  设计稿 `docs/design/specs/phase-11/00-wysiwyg-writing-flow.md`；看板 §1.1 已加进行中行，§3.3 backlog 与
  §4 决策日志、§5 风险已同步。**待所有者确认方案后从 W0 开工。**
  - 范围（2026-12-19 grilling 一轮所有者按推荐确认）：写作闭环 + 轻量体验——结构编辑（列表/引用/代码块/
    硬换行）、块类型转换与插入块、块级 Markdown 输入规则（含全角；不做行内定界符/自动配对）、pending
    marks 与键入继承、编辑页查找/替换（与源码同口径基础档）、右键菜单补全 + 选区浮动工具栏 + 斜杠 `/`
    菜单、链接面板完整化 + 行内公式就地浮层 + 行内图片/引用图统一入口（不做图片缩放）、表格基础修复
    （宽表横滚/同列方向键/单元格 Shift+Enter 硬换行）、Markdown/TSV 剪贴板（不做系统富 HTML 剪贴板）、
    代码块手感 + callout 头编辑 + frontmatter 展开源框。
  - 批次：W0 模型规则与事务（`flow`/`convert`/`rules`/`search`/`clipboard` + `paste`/`source`/`edit`/
    `history` + `<br>`↔Break）→ W1 结构/转换/pending/链接接线 → W2 编辑页查找/替换 → W3 浮动条/斜杠/
    表格修复 → W4 剪贴板/复杂块 → W5 收尾与验收（详见方案 §4、设计稿 §7）。
  - 沿用 ADR-0013：不改 `BlockKind`/`RichText`/`Marks` 形状、未编辑块原字节保留、锁/翻译两态、无新依赖、
    不改 cpui。
- 看板其他活跃项：**Phase-8 侧栏分组与右栏强绑定**（剩余布局视觉精修 / 50k 性能实测 / 阶段报告；
  只读与权限门禁按裁决延后至知识库阶段）。
- 上一轮事实：Phase-10 W0~W7 已验收（2026-12-19；A5/A6 顺延为已知边界，本轮 Phase-11 承接）；Q-164 审计
  25 全部修复（提交 `9494e52`）并重建安装版。

## 本轮变更与证据（2026-12-19，仅文档）

- 新增/更新：Phase-11 方案、设计稿；roadmap（§1.1 Phase-11 行、§3.3 backlog 拆分与移除已承接项、§4 决策
  日志、§5 风险）；本卡；已提交 `docs(phase-11): plan WYSIWYG writing flow and interaction enhancements`。
- 文档门禁（2026-12-19）：`govern.py verify --project .` 中 check-size passed；仍报既有项——残留 `.zcode`
  （已登记豁免）、占位符 9 处（phase-1/4/5「一票否决」误报）、断链 44 处（历史文档/代码样例既有，本轮 45→44），
  本轮新增/改动文档无新增占位符与断链；`bash scripts/check-size`（Git Bash）全部通过（2 项提醒 briefs/tmp）；
  `bash scripts/check-secrets` 通过（229 文件）；cargo 门禁 not run（本轮无代码改动，沿用 Phase-10 证据）。
- 上一轮自动化证据留档：`docs/design/specs/phase-10/report.md` §2（fmt/clippy/test/`selfcheck --perf --shots`/
  check-size/check-secrets 全绿；200KB 编辑页稳态 1.41ms/滚动 2.55ms/输入 9.23ms；1MB 打开 2.2s、输入 54ms）。

## 已知边界与提醒

- Phase-11 不做（已顺延 backlog）：行内定界符自动转换/自动配对/智能标点、块拖拽/多选/块手柄/属性面板、
  表格合并/底色/列宽写回/区域粘贴铺开、系统富 HTML 剪贴板、HTML 块样式预览、图片缩放/独立题注、编辑页
  远程图/GIF、脚注/Definition/Raw 可视化编辑、嵌套容器内斜杠/转换、1MB 性能优化、统一排版渲染层、
  预览与编辑页选区翻译。
- 沿用 Phase-10 边界：源码框末尾换行归一、行内其他 HTML 胶囊、HTML 块纯文本预览、图片无阴影、GIF 首帧、
  1MB 输入性能；宽表无横滚与 frontmatter 仅摘要将由 Phase-11 修复。
- 设计中待 W0/W1/W3 前核对/探针：块转换快捷键 `mod-alt-0..6` 写法与 AltGr；cpui 浮层（`popover`/
  `floating_panel`/`overlay_for`）/裁剪/滚轮字段；表格 `<br>` 硬换行往返与预览折行（不成立先报所有者）。
- 本地卫生提醒（非阻断）：`briefs/` 66 > 30；`tmp/` 文件数多于 20（含自检图）。

## 下一步（新会话从这里开工）

1. 等所有者确认 Phase-11 方案（或直接下令开工）→ 从 **W0 模型规则与事务** 开工：先精读
   `docs/design/specs/phase-11/00-wysiwyg-writing-flow.md` §4，再按 W0 清单实现 `aimio-richtext` 新模块与
   测试（先跑 `cargo test -p aimio-richtext --locked`）。
2. W1 开工先核对块转换快捷键解析；W3 前核对 cpui 浮层/裁剪/滚轮能力并做表格 `<br>` 探针（不成立先报
   所有者，不静默降级）。
3. 每批完成跑 fmt/clippy/test + 200KB perf 回归；W5 全量 `--perf --shots`、文档回填、阶段报告
   `specs/phase-11/report.md`；所有者验收后按规则重建安装版（沿用 0.1.0 不自动升版）。
4. 其他 backlog 项（Phase-8 剩余、高阶 WYSIWYG 项、1MB 性能）按所有者安排另领。

## 门禁命令

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo xtask selfcheck --perf --shots`
- `bash scripts/check-size` 与 `bash scripts/check-secrets`

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
