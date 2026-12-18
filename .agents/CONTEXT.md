# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**合入 main + 修复阅读区滚动跳页/到底回弹 + 修复「更多」菜单页宽四档不能切换**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-159 已验收。
- **`main`（本地，未推送；无 remote）**：`test/cpui-0.4-upgrade` 已快进合入（`fc4bba0`，原分支已删），
  随后文档提交 `b215314`（现行文档 cpui 0.3 → 0.4、依赖表失真表述订正）。版本保持 **0.1.0**。
- **cpui 0.4.0 无本地源码补丁**：`third_party/cpui` workspace 0.4.0，四个 crate（cpui / cpui-icons / cpui-render /
  cpui-test）的 `src` 与 crates.io `cpui 0.4.0` 逐文件哈希 0 差异（`THIRD-PARTY-NOTICES.md`、快照文档已同步）。
- Q-161 P0~P5：P1 已验收；P2/P3/P4/P5 已提交待验收（P4 含交付后缩略图点击回归修复 `b29e47b`，已验收并重建
  安装版 `dist/aimio-md-0.1.0-setup.exe` 6,887,691 字节）。Q-161 方案见 `docs/design/plans/q-161-ui-core-and-self-built-controls.md`。
- **本轮工作树改动未提交（待验收）**：
  - 滚动跳页/到底回弹修复：`ReadingStyle.content_width` 稳定列宽，行内富文本/表格/代码/HTML 折行宽度显式传入；
    新增 `crates/aimio-app/src/workspace/panes_tests.rs`（原 `panes.rs` 测试移出，另加 2 条回归）；
    `panes.rs` 原 `#[cfg(test)] mod tests` 改为 `#[path = "panes_tests.rs"]`。
  - 「更多」菜单文档页宽四档修复：`shell/more_menu.rs` 闭包去掉 `move` 借用外层 `width`；新增单测。
  - 文档：CHANGELOG Fixed、Q-161 方案 P3/P4 回归修复记录、roadmap Q-161 行、本 CONTEXT。
- Q-161 模型配置/添加服务面板：所有者裁决暂不重构（顺延）；W4/W5 不自动开工。

## 本轮修复（根因与做法）

- **滚动跳页 / 滚到底弹簧回弹（预览页与双栏都有；源码页没有；0.3 起已有）**：
  - 根因：P4 `InlineParagraph` 在 build 阶段用 `ui.available_width()` 决定折行宽度，而 cpui 对**新声明容器首 pass**
    会把可用宽回退为**窗口宽**，同帧后续 relayout pass 才收敛到阅读列宽（820 等）。窗口化滚动时块容器/单元格容器
    id 随声明窗口变化 → 表格列宽/单元格、长段落、代码行高度逐 pass 变化（实测表 33：1450→2014→2794，块 57
    224↔158，65/66 86↔60）。`BlockWindow` 只在 `stable`（跨帧同 range）时回填上一帧布局的 `rect.h`，中间值被
    当实测 → `plan.total` / `range`（31..34 ↔ 31..36）来回摆 → 向上滚瞬间跳到不相邻段落；中文 README 到底
    offset 回弹 66px 并反复（源码页不经阅读渲染无此问题）。
  - 修复：`ReadingStyle` 加 `content_width`（`typography.rs`，0=未定）；`reading_body` 设 `geo.column`；
    `render_document` / `render_markdown` 入口兜底 `ui.available_width()`；缩略图 `scale.rs` 设 `content_w`。
    所有折行宽度显式用 `content_width`：`md_view` 段落/标题，`html` 段落/标题/表格（列宽与单元格），`table` 列宽
    （`available`）与单元格 `.w(inner_width)`，`code` 卡内折行 `content_width - code_right - code_left`；
    嵌套按实际缩进扣减：`md_list` 减 `spec.indent`，`render_quote` 减 `bar_width + gap`，`callout` 减 `64z`，
    `footnote` 有编号时减 `36z`。`inline_text` 自身 `place()` 未改（仍支持 `.w_fill()`，目前调用点全部显式 `.w(...)`）。
  - 测试（`panes_tests.rs`）：`long_table_scroll_keeps_visible_content_continuous`（长表格 + 前后段落快速滚到底
    后上滚 50 帧，逐帧同标签屏幕 y 位移 = 滚动偏移位移 ±1.5px）；`long_document_scroll_stays_stable_at_bottom`
    （长段落 + 长代码块：80 次滚轮到底后继续 60 次 `preview_scroll` 不回退，上滚 40 帧连续）。已实测：回退 table
    修复（`.w_fill()`/available）或回退 code 修复，测试均失败；修复后通过。9 张 `selfcheck --shots` 截图与修复前
    **逐字节一致**（显式宽度与原最终收敛布局一致）。
- **「更多」菜单文档页宽四档点击不切换**：
  - 根因：P3 迁移 `shell/more_menu.rs` 的 `m.custom(move |ui| { segmented(ui, &mut width) ... })` 把外层
    `width: BodyWidth`（Copy）按值捕获进闭包，点击只改闭包副本；外层 `width` 永远等于旧配置，`if width !=
    app.config.body_width` 不触发。
  - 修复：去掉 `move` 借用外层 `width`（other `custom` 调用点是 `icon_select`/`provider_select`，返回 `Some` 不受影响）。
    新增 `shell/more_menu.rs` 单测 `page_width_segment_inside_more_menu_saves_the_choice`：顺次点击窄/全宽/较宽/标准，
    断言 `config.body_width` 更新（测试内 `config_file = None` 避免写真实配置）。
- 门禁：fmt / clippy `--all-targets -D warnings` / `cargo test --workspace --locked`（lib 343 + 全量）/ selfcheck --shots /
  check-size（通过，briefs/tmp 既有提醒）/ check-secrets 通过。

## 下一步（新会话从这里开工）

1. **等待所有者实机验收本轮两项修复**（未提交工作树；按惯例验收后提交并重建安装版，若验收前需提交先跑门禁）。
   验证点：`F:\Warehouse\Gitee\plinth\README.zh-CN.md`（到底不再弹）与 `docs/design/roadmap/00-roadmap.md`
   （长表格/长文档上滚不跳页）；预览页与双栏都试；顶栏「更多」→ 文档页宽 4 档点击即切换并保持新值。
2. 验收合格后按规则构建安装版（不升版本 0.1.0）：`cargo build --release -p aimio --locked` →
   `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`；提交本轮改动（含 CHANGELOG/方案/roadmap/CONTEXT）。
3. 其他 P2/P3/P5 与 P4 剩余视觉/交互项仍待验收；推送/tag/发布须所有者明确要求。

## 已知边界 / 注意事项

- `ReadingStyle.content_width` 是运行时宽度：新增渲染入口若传入 0，会在 `render_document`/`render_markdown` 兜底
  `ui.available_width()`；若在测试直接调 `render_block_inner`/`table::render` 需自行设 `content_width`（`table` 有
  `0` 回退 `available_width`）。新增缩进容器必须同步扣减 `content_width`，否则文本/表格会过宽。
- cpui 原生 `RichText` 由 layout 折行不受 `available_width` 首 pass 影响；P4 自研 `InlineParagraph` 在 build 阶段
  算高度，必须显式宽度。后续若新增自绘画布依赖 `available_width`，先考虑窗口化回填稳定性。
- P4 行内富文本：双向混合行按基础字体 clusters 近似；跨行链接仅首片段可 Tab 聚焦；链接中键未启用；选区按文本
  hash + canvas Id 校验；非 `selectable` 段落 canvas 必须 passive（否则缩略图吞卡片点击，`tests/gallery_card_click.rs`）。
- P5 编辑器：离屏 Harness `ui.clipboard_text()` 回退系统剪贴板（菜单跨帧粘贴不做 Harness 断言）；菜单与键盘共用
  `EditorCommand::available`（只读/运行中/选区/撤销栈）；`model.rs` 599 行贴 600 上限。
- 既有 flake：`translation_refills_translated_text`（5s 偶发）、`thumbnail_image_area_still_clicks_open_the_document`；
  cpui 快照剪贴板单测 184/185。`gallery` 自检图受 `xtask samples` 重写目录顺序影响（非像素稳定）。
- 快照补丁 0：后续升级 cpui = 替换快照 + 跑门禁；新增依赖仍需先查 ADR 门槛 + `standards/02` 附录 A + 通知文件 + lock。
- 真实系统文件对话框不能在离屏 Harness 验证（mock 只覆盖请求登记/路由）。

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（门禁/流程）

- 门禁：`cargo fmt --all --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；
  `cargo test --workspace --locked`；`cargo xtask selfcheck --shots`；
  `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`（PowerShell 的 `bash` 是 WSL 占位符）。
- 提交在门禁全连后主动执行；推送/发布/改设置/建分支须所有者明确要求；安装版在验收后主动构建（不升版本）。
- 每轮收尾：重写 CONTEXT、沉淀 pitfalls/经验、check-size/check-secrets；证据分级 passed/failed/skipped/blocked/not run。
