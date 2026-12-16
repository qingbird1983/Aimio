# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**全仓审计 15 的 20 项修复与门禁收尾**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3/4/5/6 全部验收通过。
- 已完成审计 15 全部 20 项修复（[research/15](../docs/design/research/15-ponytail-audit-2026-12-16.md)）：
  - Must：HTML 实体 32 字节截断对齐 UTF-8 边界；快捷键录制存 canonical `to_text()` 并按解析结果判冲突；
    文件对话框结果改在 `title_bar::root` 每帧回收并合并 `add-folder`；任务勾选要求 `units_ready`
    且取三种标记最早偏移；HTML/SVG 嵌套深度上限 64，SVG 路径解析时按剩余点数预算计费。
  - Should：表格派生数据按内容/宽度/字号缓存且虚拟表离屏不再双算高度；代码块缓存键含字号并缓存
    分行；Callout/HTML 块解析进会话缓存；翻译引擎换作用域时取消在途批次并立即收尾；阅读滑杆
    300ms 防抖落盘且仅 provider 相关配置变化时重建；移动文档同步 `image_base`；网络 JSON 限读、
    SSE 有界逐行读取且要求 `[DONE]`/`finish_reason`、取消立即解冻 UI；图片缓存改 LRU 并单独缓存
    超大图；远程图片拒绝回环/私网/链路本地并手动校验每跳重定向、清理只删 10 分钟前残留 `.tmp`；
    非法手动代理指向失效本地端口而非直连；版式时序测试改轮询到条件；免费源保护引用链接标识符。
  - Nice：`workspace::is_markdown`/`markdown_stem` 统一扩展名；另存为扩展名改写将覆盖时中止并提示；
    关于页隐藏未接线自动更新开关；更新下载写唯一 `.part`、校验大小与必需 SHA-256、资产名匹配
    tag 版本后再重命名；删除 `session_generation`、`AIMIO_DBG_JUMP`、死分支与未用色板字段。
- 验证：`cargo test --workspace --locked --no-fail-fast` 全绿；版式测试连跑 3 次 37/37；
  `cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；
  `scripts/check-size` 全通过（2 项既有提醒：briefs/tmp）；`scripts/check-secrets` 通过。
- 已建每日 09:00 定时任务「cpui 新版本检查」；ArcMD/plinth 路径在 `local/paths.md`。

## 上一轮完成了什么(3~5 条)

- 完成审计 15 的 20 项修复并新增回归测试（openai/remote_image 测试拆到独立文件以守住 600 行上限）。
- 删除审计 Lean 项中的死代码：`session_generation`、`AIMIO_DBG_JUMP`、`open-folder` 分支、
  未用色板字段 `placeholder`/`code_header_muted` 及过期 `allow(dead_code)`。
- 文档收尾：roadmap 完成行 Q-122~Q-141 与 backlog 更新项同步、CHANGELOG 增审计 15 条目、
  审计报告修正 `free/markup/inline.rs` 路径。
- 本机 bash 是 WSL 占位，脚本校验用 `C:\Program Files\Git\bin\bash.exe` 执行。

## 下一步(下会话从这里开工)

1. **债务清点**：过 roadmap §3 Backlog 与 CONTEXT 未决，选定下一批（新阶段或 Q 任务）；
   所有者可决定是否实机目测本轮 UI/网络相关修复（快捷键录制、另存为防覆盖、阅读滑杆落盘、更新页）。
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
- 本地目录既有提醒:`briefs/` 100(所有者自管)、`tmp/` 待清。
- cpui 本地工作树补丁（ADR-0007 清单）尚未提交外仓，推送/发布前需 vendor 带入。
- 审计 Lean 余项未做：`aimio-md::footnote_definition` 仅测试使用；`apply_proxy`/`CancelToken`
  在 translate/update 仍各有一份。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **审计 15 新增约束**：远程图片 URL 校验在 `cfg!(test)` 下放行回环地址以兼容本地 mock 服务，
  `validate_public_url` 另有独立单测；SSE 必须收到 `[DONE]` 或 `finish_reason` 才视为完整；
  任务勾选只有 `units_ready` 时才能按 AST 偏移回写；HTML 实体解码截断必须落在字符边界。
- **阅读区视觉基准**：ArcMD 纸面（`visual-baseline.md` 已改写）；保留语法高亮 token、Mermaid 配色、
  `==高亮==` 底色、表格智能列宽。W1 已知差异：复制 pill 180ms 脉冲、hover 边框过渡、引用线底部裁短未做。
- **阅读偏好接线**：所有渲染消费 `&ReadingStyle`（`typography.rs`）；页面框固定，内容按 `z=字号/16`；
  新增渲染入口须把 `translate_view` 一起接线；偏好变化由 `reading_style_key` 清 `block_window`/
  `translation_window`；滑杆写盘经 `settings/reading.rs::poll_save` 防抖。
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
  `FootnoteIndex.ref_blocks` 全引用块，回链 `aimio://footnote/ref/<number>/<index>`；HTML/Callout
  解析缓存挂 `CodeSession`（有界 64 条）。
- **表格**：公式单元格走 `math::inline` 自绘入口；行数 ≥120 按阅读视口+240px overscan 虚拟化，
  `TableSession` 缓存派生布局并按内容/宽度/字号失效。
- **公式选区**：`inline_source.rs` 映射原文偏移；`inline_select.rs` 命中状态；`canvas.keys([Copy,
  SelectAll])` + `ui.copy_text` 复制源文（保留 `$...$`）。
- **W5 子集**：SVG（`md_image/svg/`）渐变首 stop 近似/CSS 简单选择器/缺引用回退，深度≤64；
  Mermaid 三新图（`mermaid/{class,state,er,graph,parse/*}.rs`）仅自上而下分层、ER 基数文本；
  LaTeX（`math/tex/`）`\cancel` 等仍回退。
- **配置 v7**：`FORMAT_VERSION = 7`；`reading_font_size`/`reading_line_height`/`BodyWidth::Narrow`。
- **改文案只改 `.ftl`**：改完跑 `cargo test -p aimio-i18n`。
- **色板字段**：`DocumentColors` 为 ArcMD 名称（`code_*`/`table_line`/`table_header`/`link` 等）。
- **提交授权**:自测合格后主动 commit；推送/分支/PR/发布/标签须所有者明确要求。
- **体量**：源文件 600 行上限；设计稿 ≤500 行/篇；账本 ≤300 行/篇；合同 ≤300 行。
- **分层红线**：cpui 只在 `aimio-app`；网络只在 `aimio-translate`/`aimio-update`；HTTP 全仓唯一 ureq；
  禁 tokio。**原文边界**：原文仅由「保存」写回（任务勾选=编辑标脏）。
- **收尾三件套**：重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`（Git Bash 执行）。
