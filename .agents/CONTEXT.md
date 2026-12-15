# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-6 W1 验收通过 + W2 排版偏好设置 UI 实现完成**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3/4/5 已验收。
- **Phase-6 进行中**：[合同](../docs/design/plans/phase-6-markdown-polish.md) · W0/W1 已验收；
  **W2 实现完成、待所有者实机目测**；W3~W5 未开工。
- **W1 ArcMD 排版精修**已所有者实机目测通过（[实施稿](../docs/design/specs/phase-6/01-w1-typography.md)）；
  返工：代码卡外框被卡头底色盖住，已改为顶层 absolute 叠画外框/内缘高光（`a06a5ef`），
  `tests/code_block.rs` 有边框色像素回归。
- **W2 排版偏好设置 UI 落位**（[实施稿](../docs/design/specs/phase-6/02-w2-preferences-ui.md)）：
  新增 `crates/aimio-app/src/settings/reading.rs`：设置 › 外观 › 文档三行——正文字号滑杆（12–28）、
  行距滑杆（1.2–2.2）、正文宽度四档（窄 680/标准 820/较宽 1040/全宽）；值文本走 `.ftl`
  （`settings-reading-font-size*` / `settings-reading-line-height*`）；仅 `slider.changed()` 时写
  `app.config` 并 `save_config`；行距写回归 0.1 步进；顶栏「更多」页宽同步四档并统一用
  `settings-width-*`（旧 `settings-body-width-{standard,wide,full}` 已删）。
  cpui 本地补丁：`ui/slider.rs` 增 `.label(...)` accessible name（登记 ADR-0007）。
  离屏修复：`+translation` / `+both` 改为文档就绪后真正进入译文/对照视图（`App.offscreen_translation`），
  新增 `+reading-large`（22 / 1.9）做偏好对照 shot。
- 自验（W2）：`sliders_and_four_widths_update_config_and_persist`（滑杆/四档/显示值/落盘读回）、
  `reading_config_live_updates_source_and_translation`（preview / document+translation / document+both
  三视图实测段落高度随配置变化且 `translation_on` 为真）、`layout.rs` more_menu 四档；全 workspace
  test、fmt、clippy、check-size、check-secrets 通过。shot：`tmp/shots/w2-settings-{light,dark}.png`、
  `w2-large-light.png`、`w2-translation-light.png`、`w2-large-translation-light.png`、
  `w2-large-both-light.png`。
- 已建每日 09:00 定时任务「cpui 新版本检查」；ArcMD 路径已补登 `local/paths.md`（不入库）。

## 上一轮完成了什么(3~5 条)

- W1 所有者实机验收通过；修复代码卡边框被卡头覆盖（顶层叠画 + 像素回归）。
- 实现 W2 设置 UI（字号/行距滑杆、四档宽度）、中英 `.ftl` 文案、更多菜单四档；cpui Slider label 补丁。
- 修复离屏 `+translation`/`+both` 签名不副实问题，新增 `+reading-large`；三视图热更新实测。
- 文档同步：W2 实施稿、合同勾 A2/A3、roadmap、pages、CHANGELOG、ADR-0007；沉淀 P-025/P-026。
- 门禁全绿，W1 修复与 W2 已提交。

## 下一步(下会话从这里开工)

1. **W2 所有者实机目测**（重点：外观 › 文档滑杆拖动即时刷新原文与译文/对照、值文本显示、
   四档列宽两处入口、中英文案）；通过后勾合同 A4。
2. **开工 W3 阅读交互补齐**：① 任务列表勾选回写（等长替换 `[ ]`↔`[x]`、改内存原文标脏、保存写回、
   分栏同步）；② 表格复制 TSV（悬停复制按钮、成功态）；③ `#slug` 标题锚点跳转 + 相对 `.md` 链接打开
   （含 `#anchor`）；④ GIF 可见时循环播放、不可见停播、缓存上限、`reduce_motion` 停首帧。
   按先行复现测试 + 单文件 600 行拆模块推进。
3. 之后 W4（脚注/HTML/sub·sup/kbd/Callout/公式选区/大表虚拟化）→ W5（SVG/Mermaid/LaTeX 子集扩展）。
4. 收尾常规：重写 CONTEXT、沉淀 pitfalls、`check-size`/`check-secrets`、按门禁提交。

## 未决问题

- 后台线程取文案的时点（设置页探测按错误产生时语言，切语言后仍是旧文案，概率低）。
- 阅读固定像素不随系统文本缩放；150% 下裁切风险待实机看。
- 滚轮滑行手感：cpui 内置 glide 约 125ms、无惯性尾（顺延，需上游可调或自绘滚动）。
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
  （语法高亮 token、Mermaid 配色、`==高亮==` 底色、表格智能列宽）。W1 的已知差异见实施稿 §3
  （复制 pill 180ms 脉冲、hover 边框过渡、引用线底部 −8z 裁短未做）。
- **阅读偏好接线**：所有渲染函数消费 `&ReadingStyle`（`preview/typography.rs`，`style.typo`），
  不直接读 `TYPOGRAPHY`；页面框固定，内容按 `z=字号/16` 缩放；新增渲染入口必须把 `translate_view`
  （页首尾/row_spacing/estimate_row/render_markdown）一起接线；偏好变化由 `panes::reading_body`
  的 `reading_style_key` 清空 `block_window` 与 `translation_window`。
- **设置页阅读偏好**：`settings/reading.rs::rows`（`settings/mod.rs` 调用）；只有
  `ui.slider(...).changed()` 才写回配置；行距默认 1.625 不在 0.1 步进上，静止帧不能归一化写回
  （P-025）。宽度文案统一 `settings-width-*`（窄/标准/较宽/全宽）。
- **离屏后缀**：`+translation`/`+both` 现在文档就绪后真正切译文/对照（P-026）；`+translate-run`
  会自动 mock 翻译；`+reading-large` 字号 22/行距 1.9；测试里检查译文视图先断言 `translation_on`。
- **cpui 容器陷阱**：`children_with_response` 容器加 `.overflow_hidden()` 会把响应矩形高度变成 0
  （P-024）；代码卡 pill 必须保持 cpui `Button` 语义（可用 ADR-0007 的 `text_color/fills/...` 覆写）；
  滑杆可访问名用 ADR-0007 的 `Slider::label`。
- **色板字段**：`DocumentColors` 已换 ArcMD 名称（`code_fill`/`code_border`/`code_text`/`table_line`/
  `table_header`/`link`/`code_*` chrome 等）；旧的 `code_bg`/`table_border` 已不存在。
- **配置 v7**：当前 `FORMAT_VERSION = 7`；`reading_font_size: u8`、`reading_line_height: f32`、
  `BodyWidth::Narrow`；`Config` 仅 `PartialEq`（含 f32）；新增字段走 `serde(default)`，load 时
  clamp；`reading.rs`/`legacy.rs` 已从 lib.rs 拆出守 600 行。
- **改文案只改 `.ftl`**：`crates/aimio-i18n/locales/<tag>/<区域>.ftl` 是唯一真源；改完必须跑
  `cargo test -p aimio-i18n`（语法、两语言 id/变量一致）。代码里用 `t!` / `tr`。
- **语言切换**：`LocaleChoice` 存配置（`auto`/tag）；切换时 `aimio_i18n::set_locale` +
  `ui.set_locale` 一起做；离屏测试固定中文 (`Fixed(ZhCn)`) 且必须已 `install()`。
- **滚动容器结构**:不要把 `ui.scroll()` 套在居中/限宽容器里;滚动容器必须占满 pane,内容内部限宽。
- **译文视图**:`RowWindow` + 阅读滚动容器;不要退回 `ui.list` 行内渲染表格。
- **文字档位**:界面文字四档（大标题 20 / 次标题 17 / 正文·小标题 13 / 说明 11）；颜色两档
  `foreground` > `muted_foreground`；界面字重只用 400。阅读区按 reading 规格（另套）。
- **cpui 依赖**:`Cargo.toml` 绝对 path 只在本机成立；推送前按 ADR-0007 vendor；cpui 本地
  工作树改动（rich/rich_text/button/slider + tests）尚未提交外仓，需 vendor 时按 ADR-0007 清单带入。
- **P-022**:清掉「跳过真实渲染」开关后必须补 `request_repaint`；滚动条/动画手感只有实机目测。
- **看板防流水账**:路线图只记「要实现什么 + 完成情况/去向」；过程证据归 CHANGELOG/设计稿/CONTEXT/git。
- **体量**:源文件 600 行上限;设计稿 ≤500 行/篇;账本 ≤300 行/篇;合同 ≤300 行。
- **分层红线**:cpui 只在 `aimio-app`;网络只在 `aimio-translate`/`aimio-update`;HTTP 全仓唯一
  ureq;禁 tokio。**原文边界**:原文仅由「保存」动作写回（任务勾选=编辑标脏，不直接写盘）。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`；提交授权:
  自测合格后主动 commit，推送/分支/PR/发布须所有者明确要求。
