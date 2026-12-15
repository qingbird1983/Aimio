# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-4 实机验收通过 + Phase-5 主题机制完成**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3 已验收;Q-118~Q-121 审计 13 修复已完成。
- **Phase-4 W1~W5 已实现，所有者实机验收通过**（唯一反馈：滚轮滑行偏涩，应用层 offset
  已测连续；cpui 内置 125ms glide 无惯性尾，登记 backlog）:
  - 阅读几何抽成 `workspace/reading_geometry.rs`；预览/分栏右栏/译文的滚动容器铺满 pane，
    正文在内部限宽居中；空白区滚轮有集成测试，截图 `tmp/shots/phase4-preview.png`。
  - 译文视图从 `ui.list` 迁移到 `RowWindow` + 阅读滚动容器；与原文共用块间距规则，
    5 列表格按正文列宽铺满，集成测试通过。
  - 目录跳转改为 320ms easeOutCubic + 用户滚动打断 + 终点校正（`scroll_motion.rs`）；
    原文/译文目录跟随，长目录当前项 `scroll_into_view`。
  - 分栏同步用 `scroll_metrics` 同帧读写 + 锚点吸收（`scroll_sync.rs`），新增集成测试。
  - 源码页 W2 结论：cpui `TextInput` 无内部 padding 接口，保留 24px 内缩并登记 backlog。
- **Phase-5 主题部分完成**：`config.theme` 增加 System（默认）；启动
  `Options::themes(light,dark)` + `Options::appearance`；设置页三档；reduce_motion 同时作用于
  两套；阅读明暗取 `ui.theme().is_dark()`。i18n Fluent 迁移尚未开始。
- Phase-4 报告：[specs/phase-4/report.md](../docs/design/specs/phase-4/report.md)；
  Phase-5 报告：[specs/phase-5/report.md](../docs/design/specs/phase-5/report.md)。
- `check-size` / `check-secrets` 通过；`cargo test --workspace --locked`、fmt、clippy 全绿。
- 已建每日 09:00 定时任务「cpui 新版本检查」：发现 crates.io cpui 新版本时报告，不自动改 main。

## 上一轮完成了什么(3~5 条)

- 精读 cpui 官方 layout/theming/i18n/testing/performance 文档，根因与方案落 research/14、
  Phase-4/5 合同与设计稿、ADR-0005/0006/0007。
- W1：阅读几何纯函数 + 预览/分栏滚动外壳重构；`outline::docked` 复用同一几何。
- W3：译文块窗口化与行距合并；修复 `ui.list` 行内表格裁切/错位。
- W4/W5：平滑跳转、目录跟随/入视口、分栏滚动同步；新增纯逻辑与集成测试。
- 门禁：`cargo test --workspace --locked` 全绿（lib 173 + 各集成套件），fmt/clippy 通过。

## 下一步(下会话从这里开工)

1. **Phase-5 i18n 迁移**：启用 cpui `i18n` feature；建 `locales/zh-CN|en-US/*.ftl`；
   `Translations::install`；设置页语言列表/切换走 `ui.set_language`；按 00 号设计稿拆
   `aimio-translate` 的错误/占位文案依赖。
2. 实机看主题三档 + 系统亮暗跟随；150% 文本缩放下表格/固定间距的裁切。
3. 滚轮滑行偏涩（cpui 125ms glide 无惯性尾）登记 backlog；要改需上游可调或自绘滚动。
4. 收尾常规：重写 CONTEXT、沉淀 pitfalls、门禁 +
   `check-size`/`check-secrets`（Windows 用 `C:\Program Files\Git\bin\bash.exe`）。

## 未决问题

- Phase-5 i18n 未开始；`aimio-i18n` 最终删除时点：先解除 `aimio-translate` 依赖，再删
  crate/文档表项。
- 阅读固定像素（页边距/表格行高）不随系统文本缩放；150% 下裁切风险待实机看。
- 滚轮滑行手感：应用层 offset 已连续；cpui 内置 glide 约 125ms、无惯性尾，需上游可调或
  自绘滚动（backlog）。
- 译文行高估计首次滚动可能有偏差，终点校正/实测回填会收敛。
- `aimio-i18n` 最终删除时点:Phase-5 先解除 `aimio-translate` 依赖,再删 crate/文档表项。
- 已知限制不变(roadmap §3.1):SVG/Mermaid/LaTeX 子集外、脚注多段、公式选中复制等。
- 发布外部条件:Q-098、CI 触发策略顺延;`.github/workflows/ci.yml` 未配。
- 框架/环境:cpui `ui.image` 转场首帧不渲染;目录停靠需窗口宽 ≥1660;`models.dev` 首次
  缓存为空;Switch 场景树行 press 不可达;每包 README 缺 app 与顶层入口。
- 本地目录既有提醒:`briefs/` 100(所有者自管)、`tmp/` 93 文件(可清)。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **滚动容器结构**:不要把 `ui.scroll()` 套在居中/限宽容器里(官方 layout §9);滚动容器
  必须占满 pane,内容在内部限宽。否则滚动条内缩、空白区滚轮失效。
- **译文视图**:已改为 `RowWindow` + 阅读滚动容器;不要再退回 `ui.list` 行内渲染表格
  (横向滚动容器嵌在 list row 里会裁切/错位)。
- **i18n/主题**:Phase-5 之前不要新增 `aimio-i18n` 文案或自研主题机制;新文案先等 Fluent
  迁移,避免两套继续分叉。
- **cpui 依赖**:`Cargo.toml` 的绝对 path 只在本机成立。推送远端前按 ADR-0007 执行 vendor
  快照(`third_party/cpui`,相对 path、保留 Apache-2.0);当前 cpui HEAD `d4bfe12` 未推远端,
  crates.io 0.3.0 缺项目所用 `focus_ring`/`open_context_menu_at`,不能直接切 0.3.0。
- **P-022**:清掉「跳过真实渲染」的开关后必须补 `request_repaint`;harness `advance`
  无条件补帧,滚动条/动画手感只有实机目测。
- **看板防流水账**:路线图只记「要实现什么 + 完成情况/去向」,过程细节归 CHANGELOG /
  设计稿 / CONTEXT / git。
- **体量**:源文件 600 行上限;设计稿 ≤500 行/篇;账本 ≤300 行/篇;合同 ≤300 行。
- Phase-3 红线仍生效:只新增 `gif`/`roxmltree`;网络只在 `aimio-translate`/`aimio-update`;
  cpui 只在 `aimio-app`;不改配置 schema(Phase-5 才升 v7)。
- **许可**:plinth 适配保留 Apache-2.0 声明;Winc GPL 只读;`THIRD-PARTY-NOTICES.md` 入口。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`;提交授权:
  自测合格后主动 commit,推送/分支/PR/发布须所有者明确要求。
