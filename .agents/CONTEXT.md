# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-6 W0 完成：ArcMD 排版对照设计稿定稿 + 排版比例化 + 配置 v7 + 译文预览接线**)

> 规划产物（合同/设计稿/看板/决策日志/visual-baseline/样本）与 W0 代码已提交；W0 待阶段验收。

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3/4/5 已验收。
- **Phase-6 进行中**：[合同](../docs/design/plans/phase-6-markdown-polish.md) · **W0 已实现待阶段验收**；
  下一单元 **W1 ArcMD 排版精修落地**（尚未开工）。
  - 范围：W0 地基与规格定稿 / W1 ArcMD 排版精修 / W2 排版偏好设置 UI / W3 阅读交互补齐 /
    W4 细节补齐与提示块 / W5 子集扩展。
  - 已定口径：排版基准切到 **ArcMD 默认纸面**（几何 + 派生色，属逆转变更；保留语法高亮 token、
    Mermaid 配色、`==高亮==` 底色、**自研表格智能列宽/≤5 铺满/>5 横滚**）；字号/行距缩放 **C1=A**：
    `z = 字号/16` 缩放全部内容排版尺寸，行高比只改正文行高，页面框（列宽/页边/页首 48/页尾 140）
    固定；图注 **C2=A** 用正文 16/26 居中；偏好只做字号 12–28 + 行距 1.2–2.2 + 四档列宽（加窄 680）；
    表格复制只 TSV；任务勾选改原文标脏、保存写回；GIF 可见播放、`reduce_motion` 停首帧；公式段落
    自绘行内选区 + 复制原文；Mermaid 扩 classDiagram/stateDiagram-v2/erDiagram；SVG 扩 A 圆弧/
    CSS 类/use + 渐变/marker/symbol；LaTeX 按 plinth 上游完整命令表补齐；代码块 ArcMD 静态阅读态。
  - 明确不做见合同/roadmap §3.3（自定义富编辑器、偏好扩展、Mermaid 其余图类型等）。
- **W0 设计稿**：`docs/design/specs/phase-6/00-w0-foundation.md`（定稿，含全部目标值/色板 token/
  cpui 补丁清单/译文预览接线/样本基准；所有者确认记录在案）。
- **W0 代码落位**：`preview/typography.rs`（`Typography::from_reading` + `ReadingStyle`，默认 16/1.625
  与旧 `TYPOGRAPHY` 零漂移）；`aimio-config` v7（`reading_font_size` / `reading_line_height` /
  `BodyWidth::Narrow`，拆出 `reading.rs`/`legacy.rs`）；全部渲染环节改消费 `&ReadingStyle`；
  **译文预览 `translate_view` 已接线**（页首尾 / `row_spacing` / `estimate_row` / `render_markdown` /
  跳转校正，偏好变化清空原文+译文窗口高度表）；`visual-baseline.md` 已改 ArcMD 纸面；样本新增
  Callout 5 调/上下标/kbd/多次引用脚注；`xtask/src/sample.rs` 拆出。
- Phase-5 已完成并验收（i18n 自建 crate、主题 System、文字四档/图标规则）；报告见
  `docs/design/specs/phase-5/report.md`。
- 已建每日 09:00 定时任务「cpui 新版本检查」；ArcMD 路径已补登进 `local/paths.md`（不入库）。

## 上一轮完成了什么(3~5 条)

- 完成 Phase-6 两轮 grilling 与规划文档（合同 + 看板同步），并在 W0 设计稿中完成 ArcMD 逐项对照，
  所有者确认 C1=A / C2=A 与其余全部目标值。
- 实现排版比例化 `ReadingStyle`/`Typography::from_reading` 并贯穿原文/分栏/译文/窗口估算/Mermaid 缓存。
- 配置升 v7（字号/行距/窄档四列宽 + 迁移 6→7 + 越界收敛），未改设置 UI（W2）。
- 完成译文预览接线（owner 强调项）、文档修订（visual-baseline 换 ArcMD 基准、architecture/02、pages）、
  样本与 shot 基准（`tmp/shots/w0-preview-dark.png` / `w0-translation-light.png`）。
- 门禁：fmt / clippy -D warnings / check / test --workspace --locked / check-size / check-secrets 全通过。

## 下一步(下会话从这里开工)

1. **开工 Phase-6 W1**（先读 W0 设计稿 §2 目标值与 §5 cpui 补丁清单）：
   - cpui 本地补丁：run 级字号比例 / 基线偏移 / 背景圆角+pad / run 边框（行内码 0.875em、高亮圆角 2、
     kbd 键帽、sub/sup），并在 ADR-0007 补丁清单登记；
   - 按 W0 设计稿改 `typography.rs` 基线常量与 `document_theme` 色板 token（ArcMD 派生色、标题 400/
     粗体 600、表格线/表头、代码卡 chrome 等；保留语法高亮/Mermaid/高亮底色/表格智能列宽）；
   - 改各块渲染：引用 caption 色、分隔线 25+gap、页尾 140、图片圆角/阴影/留白/最大宽=列宽/图注正文规格、
     公式 19.36/18/1.1em、代码块 ArcMD 静态阅读态（卡头/缩进 56/18/48/22/胶囊 pill/hover 过渡）、
     表格派生色（保智能列宽）。
2. 再依次 W2 设置 UI（字号/行距滑杆 + 四档列宽 + 原文/译文同步）→ W3~W5。
3. 收尾常规：重写 CONTEXT、沉淀 pitfalls、`check-size`/`check-secrets`、按门禁提交。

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

- **Phase-6 视觉口径**：排版基准是 ArcMD 纸面（`visual-baseline.md` 已改写），不再是旧飞书字面值；
  保留已定稿项（语法高亮 token、Mermaid 配色、`==高亮==` 底色、表格智能列宽）；表格边线/表头色属
  本轮要改的派生色，但列宽算法不动。W0 只做比例化地基（默认零漂移），视觉改动全在 W1。
- **阅读偏好接线**：所有渲染函数消费 `&ReadingStyle`（`preview/typography.rs`，`style.typo`），
  不要再直接读 `TYPOGRAPHY` 常量；页面框固定，内容按 `z=字号/16` 缩放；新增渲染入口必须把
  `translate_view`（页首尾/row_spacing/estimate_row/render_markdown）一起接线；偏好变化由
  `panes::reading_body` 的 `reading_style_key` 清空 `block_window` 与 `translation_window`。
- **配置 v7**：当前 `FORMAT_VERSION = 7`；`reading_font_size: u8`、`reading_line_height: f32`、
  `BodyWidth::Narrow`；`Config` 仅 `PartialEq`（含 f32）；新增字段走 `serde(default)`，load 时
  clamp；`reading.rs`/`legacy.rs` 已从 lib.rs 拆出守 600 行。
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
