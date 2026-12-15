# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-6 W2~W5 全部实现完成，待所有者一起实机验收**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3/4/5 已验收。
- **Phase-6 进行中**：[合同](../docs/design/plans/phase-6-markdown-polish.md) · W0/W1 已验收并勾
  A2/A3；**W2~W5 实现完成、待所有者一起实机验收**（A4~A7 未勾）。
- **W2 排版偏好设置 UI**（[02-w2](../docs/design/specs/phase-6/02-w2-preferences-ui.md)）：设置 ›
  外观 › 文档正文字号/行距滑杆 + 四档正文宽度；`settings/reading.rs`；顶栏更多页宽四档；
  cpui Slider accessible name 补丁；离屏 `+translation`/`+both` 修正真正进入译文/对照视图 + `+reading-large`。
- **W3 阅读交互**（[03-w3](../docs/design/specs/phase-6/03-w3-interactions.md)）：`preview/md_list.rs`
  任务框 canvas（Role::CheckBox）点击等长回写 `[ ]`↔`[x]`、标脏、保存才写盘；表格悬停复制 TSV
  （`table::TableSession` + pill 按钮 1500ms）；`workspace/links.rs` GitHub slug 锚点跳转与相对
  `.md#anchor` 打开；GIF 多帧合成 + `GifPlayer` 可见播放/不可见暂停/`reduce_motion` 首帧；修复
  位图圆角容器缺显式宽高被裁切（P-027）。
- **W4 细节与提示块**（[04-w4](../docs/design/specs/phase-6/04-w4-details.md)）：`preview/callout.rs`
  GitHub Callout 五调（ArcMD 色板、默认/自定义标题、子块）；脚注定义多段/列表块渲染 + 多引用逐个
  `↩` 回链；HTML `align` 跨顶层块传播（`html/align.rs` + `ReadingStyle.block_align`）、HTML `<table>`
  解析复用自研布局、`kbd` 键帽与 `sub/sup` 偏移（`md_inline` HtmlState + html Piece）；
  表格单元格公式混排 / 超大表行虚拟化 / 公式段落选区复制（见 W4 实施稿 §2）。
- **W5 子集扩展**（[05-w5](../docs/design/specs/phase-6/05-w5-subsets.md)）：SVG `A` 圆弧/CSS/
  `<use>/<symbol>`/渐变近似/`<marker>`；Mermaid classDiagram/stateDiagram-v2/erDiagram；LaTeX 对照
  plinth 补齐约 200 符号与命令/环境（保留子集外回退）；`xtask` 样本补多段脚注/HTML 表格/新图。
- 已建每日 09:00 定时任务「cpui 新版本检查」；ArcMD/plinth 路径已在 `local/paths.md`。

## 上一轮完成了什么(3~5 条)

- 完成 W2 设置 UI 与离屏修复（提交 `8d1b1cf`）。
- 完成 W5 SVG/Mermaid/LaTeX 子集扩展（提交 `4a0f60c`，含 pnpm-free 自研实现与测试）。
- 完成 W3 任务勾选/表格复制/锚点与相对链接/GIF（提交 `1b1642e`），修复图片容器裁切。
- 完成 W4 Callout/脚注/HTML align·table·kbd·sub·sup/公式选区/表格公式与虚拟化；
  文档同步（03/04/05 实施稿、pages、roadmap、CHANGELOG、ADR-0007、P-025~P-027）。
- 门禁：fmt / clippy / check / 全 workspace test / check-size / check-secrets 通过；样本重生成。

## 下一步(下会话从这里开工)

1. **所有者一起实机验收 W2~W5**：W2 外观字号/行距滑杆与四档列宽（原文/译文/对照）；W3 任务框点击
   写回与保存、表格 hover 复制 TSV、锚点/相对 `.md` 链接、GIF 播放与 reduce_motion；W4 Callout 五调、
   脚注多段/多回链、HTML 对齐/表格、kbd/上下标、公式选区复制、表格公式与大表滚动；W5 SVG 新特性、
   Mermaid 三新图、公式新命令。通过后勾合同 A4~A7、写 `docs/design/specs/phase-6/report.md`、
   跑 A1/A8 收尾（遗留在 `live` 之外的观感项按反馈返工或记 backlog）。
2. 收尾后可按 roadmap backlog 选下一批（发布准备 Q-098/CI、设置独立窗口等需所有者先批准）。
3. 收尾常规：重写 CONTEXT、沉淀 pitfalls、`check-size`/`check-secrets`、自测合格后提交。

## 未决问题

- 后台线程取文案的时点（设置页探测按错误产生时语言，切语言后仍是旧文案，概率低）。
- 阅读固定像素不随系统文本缩放；150% 下裁切风险待实机看。
- 滚轮滑行手感：cpui 内置 glide 约 125ms、无惯性尾（顺延）。
- 译文行高估计首次滚动可能有偏差，终点校正/实测回填会收敛。
- 发布外部条件:Q-098、CI 触发策略顺延;`.github/workflows/ci.yml` 未配。
- 框架/环境:cpui `ui.image` 转场首帧不渲染;目录停靠需窗口宽 ≥1660;`models.dev` 首次
  缓存为空;Switch 场景树行 press 不可达;每包 README 缺 app 与顶层入口。
- 本地目录既有提醒:`briefs/` 100(所有者自管)、`tmp/` 125 待清。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **Phase-6 视觉口径**：阅读区基准是 ArcMD 纸面（`visual-baseline.md` 已改写）；保留已定稿项
  （语法高亮 token、Mermaid 配色、`==高亮==` 底色、表格智能列宽）。W1 已知差异：复制 pill 脉冲、
  hover 边框过渡、引用线底部裁短未做。
- **阅读偏好接线**：所有渲染消费 `&ReadingStyle`；页面框固定，内容按 `z=字号/16`；新增渲染入口须把
  `translate_view`（页首尾/row_spacing/estimate_row/render_markdown）一起接线；偏好变化由
  `reading_style_key` 清空 `block_window`/`translation_window`。`ReadingStyle.block_align` 为 HTML
  跨顶层块对齐（W4）。
- **设置页阅读偏好**：`settings/reading.rs::rows`；只有 `slider.changed()` 才写回配置（P-025 默认
  1.625 不能被吸附成 1.6）；宽度文案统一 `settings-width-*`。
- **离屏后缀**：`+translation`/`+both` 文档就绪后真正切译文/对照（P-026）；`+translate-run` 自动 mock
  翻译；`+reading-large`（22/1.9）。
- **cpui 容器陷阱**：`children_with_response` + `.overflow_hidden()` 响应矩形高度归零（P-024）；
  `overflow_hidden` 容器需显式 `.w/.h` 否则位图被整张裁掉（P-027）；代码卡/表格 pill 保留 Button 语义；
  Slider accessible name 用 ADR-0007 的 `Slider::label`。
- **交互接线**：链接/任务点击经 `LinkClick` + `OutlineMap.link_action` → `panes`/`translate_view` →
  `App::handle_link_click`；译文视图忽略 `Task`（局部范围）；`pending_anchor` 在 `poll_parse` 兑现；
  表格复制/GIF 状态挂 `CodeSession`（`tables`/`gifs`）；表格公式/虚拟化见 table.rs 与 math/inline*.rs。
- **HTML**：`html/align.rs::track_align` 跨顶层块对齐栈；`html::render_html_table` 复用
  `table::layout_widths/total_width`；`md_inline` 的 `HtmlState` 处理跨节点 kbd/sub/sup 标签；
  HTML `<p>` 块内样式在 `html/build.rs` Piece + `push_piece`。
- **Callout**：`preview/callout.rs::try_render`；色调 `document_theme::callout_tone`；默认标题
  `preview-callout-*`；块间距上 16z/下 24z（`md_extra::is_callout_quote`）；正文重新解析后递归渲染。
- **脚注**：`FootnoteIndex.ref_blocks` 记录全部引用块；回链 URL
  `aimio://footnote/ref/<number>/<index>`；定义渲染改收 `CodeCtx` 递归块。
- **配置 v7**：`FORMAT_VERSION = 7`；`reading_font_size`/`reading_line_height`/`BodyWidth::Narrow`。
- **改文案只改 `.ftl`**：改完跑 `cargo test -p aimio-i18n`。
- **色板字段**：`DocumentColors` 为 ArcMD 名称（`code_*`、`table_line`/`table_header`、`link` 等）；
  语法高亮、Mermaid 配色、高亮底色、表格智能列宽保持不变。
- **W5 子集**：SVG 在 `preview/md_image/svg/`（渐变纯色近似等限制见 05 稿）；Mermaid 三新图在
  `preview/mermaid/{class,state,er,graph,parse/*}.rs`；LaTeX 在 `preview/math/tex/*`。
- **cpui 依赖**：本地工作树改动（rich/rich_text/button/slider + tests）尚未提交外仓，vendor 前按
  ADR-0007 清单带入；提交授权:自测合格后主动 commit，推送/分支/PR/发布须所有者明确要求。
- **看板防流水账**：路线图只记要实现什么 + 完成情况/去向；过程证据归 CHANGELOG/设计稿/CONTEXT/git。
- **体量**：源文件 600 行上限；设计稿 ≤500 行/篇；账本 ≤300 行/篇；合同 ≤300 行。
- **分层红线**：cpui 只在 `aimio-app`；网络只在 `aimio-translate`/`aimio-update`；HTTP 全仓唯一 ureq；
  禁 tokio。**原文边界**：原文仅由「保存」写回（任务勾选=编辑标脏）。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`。
