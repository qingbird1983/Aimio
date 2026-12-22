# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**编辑页三项修复（表格末字命中 / 代码块扁平同色 / 智能 Markdown 标记）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- Phase-15 已验收通过（2026-12-22 所有者验收）；Phase-13 已验收归档；Phase-14 已验收；图片类编辑暂全部跳过。
- 本轮（2026-12-22 所有者实机验收通过）：
  - 表格单元格末字之后点击命中修复（`inline_query::model_at` 叶末尾回落）。
  - 基座代码块扁平化：`code_fill`/`code_header_fill` 统一 `table_header` 同色，去内缘高光与
    悬停外框变色；kbd 键帽面随 `code_header_fill` 同步。
  - 「显示 Markdown 标记」改智能识别：`MarkVisibility::Smart`（设置开关传 `Smart`，`Shown`
    保留核心显式全显）；`BlockUiState.caret` 进光标所在块缓存键；行内前后标记按光标落处/紧贴
    两端显现；标题 `#`/列表任务 `-`·`[ ]`/引用 `>`/代码块开围栏仅内容首位置显现；表格网格、
    图片/徽标保持渲染；HTML 源码框平时渲染、光标落入块时显源码（点击渲染态落块首）。
  - 单击误框选修复：`RichEditorState.drag_origin` 记录按下位置，指针移动超过 3px 前不进入
    拖选（标记显现引起文本重排时，按住未动不会用新命中重算选区）。
- 第二轮（2026-12-22，AI 自测通过，待所有者验收）：
  - 滚动到中部/底部点选区工具栏或右键菜单命令跳回文首：cpui `ui.focus` 对超大画布按首端
    对齐 reveal；工具栏/菜单关闭帧记录 `scroll_to` 并在下一趟布局恢复，follow 滚动时清除；
    记录 pitfall P-058，回归 `tests_regressions::toolbar_click_keeps_scroll_offset_when_document_scrolled`。
  - Mermaid 从上边缘滚出时整块消失：`scene::build` 剔除条件改用 `top_y + layout.height < viewport.0`
    的矩形相交（原 `top_y + 24` 误用行内公式口径）；核心场景单测锁定。
  - 新开文档首次解锁编辑提前显示标题 `#`：智能 caret 注入仅限编辑页聚焦（`focused`）；
    未聚焦默认选区不显示标记。
- 安装版尚未重建（等本轮所有者验收后按惯例重建；上一版 7,159,143 B 对应 `96efbb0`）。

## 上一轮完成了什么（3~5 条）

1. 核心：`inline_query::model_at` 叶边界回落 + `m2_code_table` 回归；`colors.rs` 代码块同色、
   `code.rs` 去高光/悬停框；`MarkVisibility::Smart`、`BlockUiState` Clone+caret、`inline_markup::
   smart_flags`、`inline_spans` 智能标记、`layout.rs`/`blocks.rs` 引用/标题/列表/代码围栏首位置
   标记、`layout_flow` HTML 智能源码框。
2. app：`richtext/mod.rs` 按 `show_markup` 传 `Smart` 并注入当前 cursor caret 到 `UiState`；
   `richtext/input.rs` 智能模式下点击渲染态 HTML 块落块首；`tests_m1a` 改智能行为断言。
3. 文档：`CHANGELOG.md`、`phase-13/00-editor-experience.md` §2.1/§2.2、`visual-baseline.md`
   代码块/kbd 基准同步。
4. 门禁：`cargo test --workspace --locked --offline` 全绿（含新增 `m1a_show_markup` 2 条）；
   clippy `-D warnings`、fmt、`scripts/check-size`、`scripts/check-secrets`、
   `cargo xtask selfcheck --perf --shots` 全绿。
5. 验收后已重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,159,143 B）；图片/徽标不叠加源码标记
   （图片类编辑暂跳过）。

## 下一步（按优先级，注明阻塞项）

1. 等所有者实机验收本轮三项修复；若需安装版按默认流程重建（不升版本号）。
2. **等所有者安排下一阶段**（Phase-15 已归档，roadmap 进行中仅 Phase-8 剩余）：
   - Phase-8 剩余（W4：布局精修/键盘无障碍/展开动画/50k 实测/阶段报告）；
   - 宫格缩略缓存状态机/预取线程去 App 字段（`ThumbStore`/`PrefetchState`，roadmap §3.2）；
   - roundtrip 长尾 / 1MB 编辑性能 / i18n CI 消费检查等 backlog 单独立项。
3. **图片类编辑另开版**：等所有者给出单独实现要求再立项；不要按旧 Q-178 草案直接开工。
4. 其余 backlog 见 roadmap §3；fuzz 探测器 `cargo test -p aimio-richtext --test fuzz -- --ignored`；
   research 下一份从 `28` 起。
5. 若后续改动需重建安装版：`cargo build --release -p aimio --locked` → ISCC →
   `dist\aimio-md-0.1.0-setup.exe`（ISCC 路径见 `local/paths.md`）；默认不升版本号。

## 已确认口径（红线，不重议）

- **ADR-0016**：UI 层零纯逻辑；`aimio-app` 只留 UI/适配/瞬态状态/编排；纯逻辑归各后端 crate 公开入口
  （`aimio-workspace` / `aimio-editor` / `aimio-gallery` / `aimio-platform` / `aimio-translate` 等）。
- **ADR-0017**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一。
- **编辑事务只能产出 Markdown 可表达的结构**（P-053）；加算子同步扩 fuzz。
- **模式切换滚动按内容锚点**（P-054）；IME 预编辑进基座排版（P-054）。
- **对象锚点/命中口径**：行内对象锚点由 L1 `InlineSource::Anchor` 传到 `Item` 再进 `Scene.hits`；
  编辑页交互只消费 `Scene.hits`/核心 query 与模型事务，不自算几何。
- **三套入口统一命令层**：工具栏/右键/斜杠只经 `richtext/command.rs` 与模型事务。
- **图片类编辑**暂全部跳过、另开版按所有者单独要求实现；不改 `third_party/cpui`、不加新依赖、
  不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- **显示标记口径**：设置开关 = `Smart` 智能识别（默认渲染外观，仅光标落处显示标记）；`Shown`
  仅核心显式全显；阅读/译文/缩略图固定 `Hidden`。
- **P-058 回焦滚动纪律**：任何菜单/工具栏/浮层关闭后 `ui.focus(&canvas)`（整篇高的超大画布）
  会被 cpui 按首端对齐滚到顶部；要在回焦**同帧**记录 `scroll_to` 并在下一趟布局恢复，
  `scroll_caret_into_view` 真正滚动时清除恢复值。新增任何回焦路径都要在滚动到底部的页面测
  `view_offset` 不变（[P-058](pitfalls/P-058-cpui-focus-scrolls-tall-editor-to-top.md)）。
- **看板强制限制**：严禁路线图总览记流水账（roadmap 顶部规则第 6 条 + standards/06 §4）。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`、
  `bash scripts/check-secrets`（Git Bash：`C:\Program Files\Git\bin\bash.exe`）；
  `$env:CARGO_NET_OFFLINE='true'; cargo xtask selfcheck --perf --shots`。
- 测试基线：全量 72 个运行二进制 + 12 个 doctest 全绿；核心 `m1a_show_markup` 4 条（原 2 + 智能/块
  标记 2）、`m2_code_table` 3 条（含末字命中回归）；app lib 291 条（`show_markup_config_controls_
  editing_layout_markers` 已改智能行为）。
- 性能（本轮 selfcheck --perf）：`wysiwyg_code` type p95 12.69ms；`wysiwyg_200k` type p95 7.21ms；
  1MB 编辑页 PASS；9 页离屏图 PASS。
- 单文件 600 上限：本轮 `inline_markup.rs` 承接智能标记辅助、`layout_quote` 迁入 `blocks.rs`；
  当前无新增超限。
- 依赖：本轮未改任何 crate 依赖。
- 既有提醒：`briefs/` 由所有者管；`tmp/` 152 个本地产物待按需清理。
- 收尾门禁顺序执行（避免并行自检互相干扰）。
