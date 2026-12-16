# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-6 全部验收通过并收尾**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3/4/5/6 全部验收通过。
- **Phase-6 已完成验收**（2026-12-16 所有者实机验收全部通过；A1~A8 passed；阶段报告
  [report.md](../docs/design/specs/phase-6/report.md) 定稿）。W0~W5 全部落位：
  - W0 地基：ArcMD 排版对照设计稿、`ReadingStyle/Typography::from_reading` 比例化（原文/译文/分栏
    同源）、配置 v7（字号 12–28 / 行距 1.2–2.2 / 窄档 680）、visual-baseline 修订、样本/shot。
  - W1 ArcMD 排版精修：标题 400/粗体 600/表头 500、行内码/高亮/链接/引用/已完成任务/分隔线/页尾
    140/图片题注/公式尺寸/ArcMD 代码卡（返工代码卡外框叠层 `a06a5ef`）；cpui run 级补丁。
  - W2 设置 UI：`settings/reading.rs` 字号/行距滑杆 + 四档正文宽度，仅 `slider.changed()` 写回；
    更多菜单四档；离屏 `+translation`/`+both` 真正进入译文/对照（P-026）+ `+reading-large`。
  - W3 交互：任务框 canvas（Role::CheckBox）等长回写 `[ ]`↔`[x]`、标脏、保存才写盘；表格悬停
    复制 TSV（TableSession/pill 1500ms）；`workspace/links.rs` GitHub slug 锚点与相对 `.md#anchor`；
    GIF 多帧合成 + `GifPlayer` 可见播放/离开暂停/reduce_motion 首帧；修复位图圆角容器裁切（P-027）。
  - W4 细节：`preview/callout.rs` 五调 Callout；脚注多段/列表块渲染 + 多次引用逐个 `↩` 回链；
    HTML align 跨顶层块（`html/align.rs` + `ReadingStyle.block_align`）、HTML `<table>` 复用表格
    布局、kbd 键帽/上下标；表格公式单元格混排 + ≥120 行虚拟化；公式段落自绘选区 + Ctrl/Cmd+C
    复制原文（保留 `$...$`）。
  - W5 子集：SVG 圆弧/CSS/use·symbol/渐变近似/marker；Mermaid classDiagram/stateDiagram-v2/erDiagram；
    LaTeX 对照 plinth 补齐约 200 符号与命令/环境；样本补多段脚注/HTML 表格/新图。
- 已建每日 09:00 定时任务「cpui 新版本检查」；ArcMD/plinth 路径在 `local/paths.md`。

## 上一轮完成了什么(3~5 条)

- 完成 W2~W5 全部实现（提交 `8d1b1cf` / `4a0f60c` / `1b1642e` / `d79aa0c`），并通过全量门禁与
  长文档性能测试（preview steady p95 1.5ms）。
- 所有者一起实机验收 W2~W5 全部通过（2026-12-16）。
- 收尾文档：合同 A1~A8 全勾；六篇实施稿状态改已验收；`report.md` 定稿；roadmap 看板移入已完成、
  清掉已收编的 backlog 条目；pages/architecture·02/CHANGELOG/CONTEXT 同步。
- 沉淀 pitfalls：P-025（滑杆默认值）、P-026（离屏译文视图）、P-027（overflow_hidden 裁位图）。

## 下一步(下会话从这里开工)

1. **债务清点**：过 roadmap §3 Backlog（未实现：设置独立窗口需先批准+ADR、宫格拖拽/仓库管理、
   设置返回宽度自适应、窗口化粗估、Inno 安装包与文件关联、i18n CI 检查、高亮死变体清理；
   顺延项按触发条件）与 CONTEXT 未决，选定下一批（新阶段或 Q 任务）。
2. 发布准备前外部条件仍需所有者：Q-098、CI 触发策略、安装包/更新；推送/发布/标签须明确授权
   （本轮未打 tag、未推送）。
3. 若做下一阶段：先按 standards/08 建合同/设计稿再改代码；门禁与收尾沿用本轮流程。

## 未决问题

- 后台线程取文案的时点（设置页探测按错误产生时语言，切语言后仍是旧文案，概率低）。
- 阅读固定像素不随系统文本缩放；150% 下裁切风险待实机看。
- 滚轮滑行手感：cpui 内置 glide 约 125ms、无惯性尾（顺延）。
- 译文行高估计首次滚动可能有偏差，终点校正/实测回填会收敛。
- 发布外部条件:Q-098、CI 触发策略顺延;`.github/workflows/ci.yml` 未配。
- 框架/环境:cpui `ui.image` 转场首帧不渲染;目录停靠需窗口宽 ≥1660;`models.dev` 首次
  缓存为空;Switch 场景树行 press 不可达;每包 README 缺 app 与顶层入口。
- 本地目录既有提醒:`briefs/` 100(所有者自管)、`tmp/` 128 待清。
- cpui 本地工作树补丁（ADR-0007 清单）尚未提交外仓，推送/发布前需 vendor 带入。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **阅读区视觉基准**：ArcMD 纸面（`visual-baseline.md` 已改写）；保留语法高亮 token、Mermaid 配色、
  `==高亮==` 底色、表格智能列宽。W1 已知差异：复制 pill 180ms 脉冲、hover 边框过渡、引用线底部裁短未做。
- **阅读偏好接线**：所有渲染消费 `&ReadingStyle`（`typography.rs`）；页面框固定，内容按 `z=字号/16`；
  新增渲染入口须把 `translate_view` 一起接线；偏好变化由 `reading_style_key` 清 `block_window`/
  `translation_window`；`ReadingStyle.block_align` 为 HTML 跨顶层块对齐。
- **设置页**：`settings/reading.rs::rows`；只有 `slider.changed()` 才写回配置（P-025）；宽度文案统一
  `settings-width-*`；滑杆 accessible name 用 `Slider::label`（ADR-0007）。
- **离屏后缀**：`+translation`/`+both` 文档就绪后真正切译文/对照（P-026）；`+translate-run` 自动 mock
  翻译；`+reading-large`（22/1.9）。
- **cpui 陷阱**：`children_with_response` + `.overflow_hidden()` 响应矩形高度归零（P-024）；
  `overflow_hidden` 容器需显式 `.w/.h` 否则位图被整张裁掉（P-027）；pill 保留 Button 语义；
  `rich_text` 对齐需 `.w_fill()`（P-019）。
- **交互接线**：链接/任务动作经 `LinkClick` + `OutlineMap.link_action` → `panes`/`translate_view` →
  `App::handle_link_click`（`workspace/links.rs`）；译文视图忽略 Task（局部范围）；`pending_anchor`
  在 `poll_parse` 兑现；表格复制/GIF 状态挂 `CodeSession`（`tables`/`gifs`）。
- **HTML/Callout/脚注**：`html/align.rs::track_align`；HTML 表格 `html::render_html_table` 复用
  `table::layout_widths/total_width`；`md_inline::HtmlState` 处理跨节点 kbd/sub/sup；Callout
  `preview/callout.rs::try_render` + `document_theme::callout_tone`，块间距上 16z/下 24z；脚注
  `FootnoteIndex.ref_blocks` 全引用块，回链 `aimio://footnote/ref/<number>/<index>`。
- **表格**：公式单元格走 `math::inline` 自绘入口；行数 ≥120 按阅读视口+240px overscan 虚拟化，
  `TableSession` 缓存内容坐标，虚拟化行高为估算进入视口实测回填。
- **公式选区**：`inline_source.rs` 映射原文偏移；`inline_select.rs` 命中状态；`canvas.keys([Copy,
  SelectAll])` + `ui.copy_text` 复制源文（保留 `$...$`）。
- **W5 子集**：SVG（`md_image/svg/`）渐变首 stop 近似/CSS 简单选择器/缺引用回退；Mermaid 三新图
  （`mermaid/{class,state,er,graph,parse/*}.rs`）仅自上而下分层、ER 基数文本；LaTeX（`math/tex/`）
  `\cancel` 等仍回退。
- **配置 v7**：`FORMAT_VERSION = 7`；`reading_font_size`/`reading_line_height`/`BodyWidth::Narrow`。
- **改文案只改 `.ftl`**：改完跑 `cargo test -p aimio-i18n`。
- **色板字段**：`DocumentColors` 为 ArcMD 名称（`code_*`/`table_line`/`table_header`/`link` 等）。
- **提交授权**:自测合格后主动 commit；推送/分支/PR/发布/标签须所有者明确要求。
- **体量**：源文件 600 行上限；设计稿 ≤500 行/篇；账本 ≤300 行/篇；合同 ≤300 行。
- **分层红线**：cpui 只在 `aimio-app`；网络只在 `aimio-translate`/`aimio-update`；HTTP 全仓唯一 ureq；
  禁 tokio。**原文边界**：原文仅由「保存」写回（任务勾选=编辑标脏）。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`。
