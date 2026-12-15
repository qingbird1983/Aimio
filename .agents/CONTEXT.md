# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-6 规划定稿：ArcMD 排版精修 + 渲染/交互待办全收**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3/4/5 已验收。
- **Phase-6 合同定稿，待开工**：[docs/design/plans/phase-6-markdown-polish.md](../docs/design/plans/phase-6-markdown-polish.md)
  （govern`plan --phase 6` 取件；两轮 grilling 已收敛，决策入 roadmap §4，backlog 已标去向）。
  - 范围：W0 地基与规格定稿 / W1 ArcMD 排版精修 / W2 排版偏好设置 UI / W3 阅读交互补齐 /
    W4 细节补齐与提示块 / W5 子集扩展；全部本轮完成，不预设缩减。
  - 已定口径：排版基准切到 **ArcMD 默认纸面**（几何 + 派生色，属逆转变更；保留语法高亮 token、
    Mermaid 配色、`==高亮==` 底色、**自研表格智能列宽/≤5 铺满/>5 横滚**）；阅读偏好只做
    正文字号 12–28 + 行距 1.2–2.2 + 四档列宽（加窄 680）；表格复制只做 TSV；任务勾选改原文
    标脏、保存写回；GIF 可见播放、`reduce_motion` 停首帧；公式段落自绘行内选区 + 复制原文；
    Mermaid 扩 classDiagram/stateDiagram-v2/erDiagram；SVG 扩 A 圆弧/CSS 类/use + 渐变/marker/symbol；
    LaTeX 按 plinth 上游完整命令表补齐；代码块采用 ArcMD 静态阅读态（无交通灯）。
  - 明确不做：自定义富编辑器（保留 backlog）、纸张预设/style.json/整页缩放/字体族等偏好扩展、
    Mermaid 其余图类型、表格复制 Markdown 源（见 roadmap §3.3 顺延）。
- Phase-5 已完成并验收（i18n 自建 crate、主题 System、文字四档/图标规则）；报告见
  `docs/design/specs/phase-5/report.md`。
- 已建每日 09:00 定时任务「cpui 新版本检查」。
- 本次规划已把 ArcMD 路径补登进 `local/paths.md`（不入库）。

## 上一轮完成了什么(3~5 条)

- Phase-6 re-grilling 两轮收敛：范围 / 排版基准口径 / 可调偏好 / 交互项 / 子集范围 / 复制方案 /
  流程全部由所有者确认（备注：表格智能判断列宽必须保留）。
- 新建 Phase-6 合同 `docs/design/plans/phase-6-markdown-polish.md`（W0~W5 + 做/不做 + 验收 A1~A8）。
- 同步看板：§1 Phase-6 进行中行；§3.1 backlog 渲染/交互条目标注去向；§3.3 新增 4 条顺延；
  §4 新增 3 条决策（含排版基准逆转变更）；§5 新增 1 条风险。
- 事实调查沉淀：ArcMD 排版规格逐项源码值 + 本仓 `document_theme` / 交互现状清单（本会话临时，
  关键数值进合同与后续 W0 设计稿）。
- `check-size` 通过、`check-secrets` 通过；`govern verify` 失败项均为既有（.zcode 已知残留、
  phase-1/4/5 文本误报与既有断链），本次新增文件无新增失败。

## 下一步(下会话从这里开工)

1. **从 Phase-6 W0 开工**：先写《ArcMD 排版对照设计稿》（`docs/design/specs/phase-6/00-w0-foundation.md`，
   当前值→ArcMD 值→目标值，列保留项），交所有者定稿后再动渲染实现。
2. W0 其余：排版比例化（`document_theme` 由偏好推导 + `md_window` 联动）、配置 schema v8
   （字号/行距/`Narrow` 680 + 迁移 + `.ftl` 文案）、文档漂移修正（`visual-baseline.md` 改 ArcMD 基准、
   Wide 1020/1040 注释）、样本文档与 shot 基准补齐。
3. 开工前读：合同、research/12、`visual-baseline.md`、`typography.md`、`architecture/02-app-modules.md`、
   `crates/aimio-app/AGENTS.md`。
4. 滚轮滑行偏涩、设置页返回入口宽度自适应等旧 backlog 不在 Phase-6 范围（见 roadmap §3）。

## 未决问题

- 后台线程取文案的时点（设置页探测按错误产生时语言，切语言后仍是旧文案，概率低）。
- 阅读固定像素不随系统文本缩放；150% 下裁切风险待实机看。
- 滚轮滑行手感：cpui 内置 glide 约 125ms、无惯性尾（顺延，需上游可调或自绘滚动）。
- 译文行高估计首次滚动可能有偏差，终点校正/实测回填会收敛。
- 发布外部条件:Q-098、CI 触发策略顺延;`.github/workflows/ci.yml` 未配。
- 框架/环境:cpui `ui.image` 转场首帧不渲染;目录停靠需窗口宽 ≥1660;`models.dev` 首次
  缓存为空;Switch 场景树行 press 不可达;每包 README 缺 app 与顶层入口。
- 本地目录既有提醒:`briefs/` 100(所有者自管)、`tmp/` 114 待清。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-6 视觉口径**：排版基准是 ArcMD 纸面，不再是旧飞书 visual-baseline 字面值；改写
  `visual-baseline.md` 时保留已定稿项（语法高亮 token、Mermaid 配色、`==高亮==` 底色、
  表格智能列宽）；表格边线/表头色属本轮要改的派生色，但列宽算法不动。
- **改文案只改 `.ftl`**：`crates/aimio-i18n/locales/<tag>/<区域>.ftl` 是唯一真源；
  改完必须跑 `cargo test -p aimio-i18n`（语法、两语言 id/变量一致）。代码里用 `t!` / `tr`。
- **语言切换**：`LocaleChoice` 存配置（`auto`/tag）；切换时 `aimio_i18n::set_locale` +
  `ui.set_locale` 一起做；离屏测试固定中文 (`Fixed(ZhCn)`) 且必须已 `install()`。
- **滚动容器结构**:不要把 `ui.scroll()` 套在居中/限宽容器里;滚动容器必须占满 pane,内容内部限宽。
- **译文视图**:`RowWindow` + 阅读滚动容器;不要退回 `ui.list` 行内渲染表格。
- **文字档位**:界面文字四档（大标题 20 / 次标题 17 / 正文·小标题 13 / 说明 11）；颜色两档
  `foreground` > `muted_foreground`；界面字重只用 400。阅读区按 reading 规格（另套），
  不受 typography.md 界面约束。
- **cpui 依赖**:`Cargo.toml` 绝对 path 只在本机成立；推送前按 ADR-0007 vendor；cpui HEAD
  `d4bfe12` 未推远端。
- **P-022**:清掉「跳过真实渲染」开关后必须补 `request_repaint`；滚动条/动画手感只有实机目测。
- **看板防流水账**:路线图只记「要实现什么 + 完成情况/去向」；过程证据归 CHANGELOG/设计稿/CONTEXT/git。
- **体量**:源文件 600 行上限;设计稿 ≤500 行/篇;账本 ≤300 行/篇;合同 ≤300 行。
- **分层红线**:cpui 只在 `aimio-app`;网络只在 `aimio-translate`/`aimio-update`;HTTP 全仓唯一
  ureq;禁 tokio。**原文边界**:原文仅由「保存」动作写回（任务勾选=编辑标脏，不直接写盘）。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`；提交授权:
  自测合格后主动 commit，推送/分支/PR/发布须所有者明确要求。
