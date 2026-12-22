# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**编辑页滚动跳顶 / Mermaid 上缘裁切 / 首次解锁误显 `#` 修复并验收** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- Phase-15 已验收通过（2026-12-22 所有者验收）；Phase-13 已验收归档；Phase-14 已验收；图片类编辑暂全部跳过。
- 本轮（2026-12-22 所有者实机验收通过，修复提交 `efe1e15`）：
  - 滚动到中部/底部后点选区工具栏或右键菜单命令跳回文首：cpui `ui.focus(&canvas)` 对整篇高
    的超大画布按首端对齐 reveal；工具栏回焦帧与右键菜单关闭同帧记录 `scroll_to` 并在下一趟
    布局恢复，`scroll_caret_into_view` 真正跟随滚动时清除恢复值；记录 pitfall
    [P-058](pitfalls/P-058-cpui-focus-scrolls-tall-editor-to-top.md)，回归
    `tests_regressions::toolbar_click_keeps_scroll_offset_when_document_scrolled`（工具栏加粗 +
    右键复制断言偏移不变）。
  - Mermaid 从视口上边离开时整块消失：`scene::build` 的 `Item::Mermaid` 剔除由 `top + 24`
    改为 `top + layout.height` 与视口矩形相交；核心单测
    `scene::tests::diagram_ops_stay_visible_while_any_part_touches_the_viewport`。
  - 新文档首次解锁编辑提前显示标题 `#`：智能标记 `BlockUiState.caret` 注入限定
    `rich_editor.focused`，未聚焦默认选区不显标记；`m1a_show_markup` 断言同步。
  - 上一轮已完成并验收：表格单元格末字命中回落、代码块扁平同色、Markdown 标记智能识别、
    单击误框选 `drag_origin` 3px 阈值。
- 安装版已重建：`dist\aimio-md-0.1.0-setup.exe`（7,161,486 B，0.1.0 未升）。

## 本轮完成了什么（3~5 条）

1. 滚动保持：`richtext/mod.rs` refocus 前记录 `scroll_to = offset`；`richtext/context_menu.rs`
   菜单关闭帧同帧记录；`richtext/input.rs` 跟随滚动时清 `scroll_to`。
2. Mermaid：`aimio-markdown/src/scene/build.rs` 矩形相交剔除 + `scene/mod.rs` 核心单测。
3. 智能标记：`richtext/mod.rs` caret 注入限定聚焦；`tests_m1a` 更新断言。
4. 回归：新增滚动保持回归移入 `tests_regressions.rs`（保持单文件 ≤600 行）。
5. 文档与交付：P-058、CHANGELOG、CONTEXT 同步；全量门禁通过后提交并重建安装版。

## 下一步（按优先级，注明阻塞项）

1. **等所有者安排下一阶段**（Phase-15 已归档，roadmap 进行中仅 Phase-8 剩余）：
   - Phase-8 剩余（W4：布局精修/键盘无障碍/展开动画/50k 实测/阶段报告）；
   - 宫格缩略缓存状态机/预取线程去 App 字段（`ThumbStore`/`PrefetchState`，roadmap §3.2）；
   - roundtrip 长尾 / 1MB 编辑性能 / i18n CI 消费检查等 backlog 单独立项。
2. **图片类编辑另开版**：等所有者给出单独实现要求再立项；不要按旧 Q-178 草案直接开工。
3. 其余 backlog 见 roadmap §3；fuzz 探测器 `cargo test -p aimio-richtext --test fuzz -- --ignored`；
   research 下一份从 `28` 起。
4. 若后续改动需重建安装版：`cargo build --release -p aimio --locked` → ISCC →
   `dist\aimio-md-0.1.0-setup.exe`（ISCC 路径见 `local/paths.md`）；默认不升版本号。
5. 后续新增任何菜单/工具栏/浮层/弹层回焦路径，必须在已滚动到底部的编辑页测 `view_offset`
   保持不变（P-058 硬纪律）。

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
- **显示标记口径**：设置开关 = `Smart` 智能识别（默认渲染外观，仅聚焦光标落处显示标记）；
  `Shown` 仅核心显式全显；阅读/译文/缩略图固定 `Hidden`。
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
- 测试基线：全量测试全绿；app lib 293 条（含新增滚动保持回归）；核心 scene 单元 50 条（含
  Mermaid 裁剪回归）；`m1a_show_markup` 4 条；`m2_code_table` 3 条。
- 性能（本轮 selfcheck --perf）：`wysiwyg_code` type p95 13.32ms；`wysiwyg_200k` type p95 8.31ms；
  1MB 编辑页 PASS；9 页离屏图 PASS。
- 单文件 600 上限：新增回归放入 `tests_regressions.rs`（236 行），无超限。
- 依赖：本轮未改任何 crate 依赖。
- 既有提醒：`briefs/` 由所有者管；`tmp/` 155 个本地产物待按需清理。
- 收尾门禁顺序执行（避免并行自检互相干扰）；全量测试并行时 `layout` 集成测试曾偶发 3 条
  失败，单跑与复跑均全绿，留意是否复现。
