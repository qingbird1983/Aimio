# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-15(会话主题:**下一轮规划：阅读布局/滚动 + i18n/主题对齐 + cpui 远端依赖方案**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3 已验收;Q-118~Q-121 审计 13 修复已完成。
- **本轮只做规划设计,未改代码**:
  - `docs/design/research/14-reading-layout-scroll-i18n-theme.md` 定稿:精读 cpui 官方
    `layout.md`/`theming.md`/`i18n.md`/`testing.md`/`performance.md`/`design.md`/`guide.md`,
    逐项对照现有实现,确认滚动条/空白区滚轮/译文表格裁切的根因。
  - 所有者确认按推荐方案:拆两个阶段;译文统一块窗口化;i18n 全量 Fluent 并收缩/删除
    `aimio-i18n`;主题加 System 并默认跟随;平滑跳转原版 320ms easeOutCubic;阅读字号跟随
    系统文本缩放。
  - Phase-4 合同 + `specs/phase-4/00~02`、Phase-5 合同 + `specs/phase-5/00~01` 已定稿;
    ADR-0005(i18n)/ADR-0006(主题)已登记;roadmap 看板与 backlog 已同步。
- `check-size` / `check-secrets` 通过(仅 briefs 100 / tmp 93 两项既有提醒)。

## 上一轮完成了什么(3~5 条)

- 精读 cpui 官方文档:滚动容器尺寸/滚动条位置/页面结构(§9)、滚动 API、主题两套 + Appearance、
  Fluent i18n、cpui-test 行为测试;结论写入 research/14。
- 根因:预览/分栏/译文的 `ui.scroll()` 被居中限宽容器包住,滚动条贴列宽边、两侧空白区滚轮
  不命中;源码页 textarea 在 padding 容器内;译文用 `ui.list` + 单块渲染,与预览排版分叉。
- Phase-4 设计:阅读几何纯函数 + 滚动外壳、源码页 API 试验、译文块窗口化、320ms 平滑跳转、
  目录跟随、分栏同步、验收 A1~A9。
- Phase-5 设计:cpui `i18n` feature + `.ftl` + `t!` + `set_language`;逻辑层结构化解耦;
  `Options::themes` + `Appearance`(默认 System) + 文本缩放;配置 v7 迁移。
- 新增 ADR-0005/ADR-0006 并更新 ADR INDEX;roadmap 决策日志与 backlog 去向已同步。

## 下一步(下会话从这里开工)

1. **Phase-4 W1**:先写 `reading_geometry` 纯函数与单测,再改 `workspace/panes.rs` 滚动外壳
   (预览/分栏);核对目录停靠/状态栏坐标不回归。
2. **W2**:textedit API 试验(文字内缩 + 滚动条贴边);失败则保留 24px 内缩并登记 backlog。
3. **W3**:译文视图迁移到块窗口化(设计稿 02);先写 5/6 列表格 + 代码 + 图片样本,
   复现并锁定表格裁切根因后再改结构。
4. **W4/W5**:平滑跳转/目录跟随/分栏同步;按合同 A1~A9 验收,UI 走实机目测(P-022)。
5. Phase-4 验收后开 Phase-5;收尾常规:重写 CONTEXT、沉淀 pitfalls、门禁 +
   `check-size`/`check-secrets`(Windows 用 `C:\Program Files\Git\bin\bash.exe`)。

## 未决问题

- Phase-4 W2:cpui `TextInput` 是否支持内部 padding;结论未定,设计稿已写降级路径。
- 译文表格被裁的精确成因待样本文档离屏截图复现;不要凭猜测改宽度。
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
- **译文视图**:不要继续用 `ui.list` 行内渲染表格;表格横向滚动容器嵌在 list row 里会
  裁切/错位。Phase-4 统一到块窗口化。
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
