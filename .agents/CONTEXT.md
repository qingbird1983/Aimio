# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-20 · 会话主题：**Phase-12 统一 Markdown 排版基座（W2 阅读页切换完成 → W3 翻译/缩略图）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- **Phase-12 进行中**（合同/设计稿/W0 审计/W1/W2 记录均在 `docs/design/specs/phase-12/`）：
  - 合同：`docs/design/plans/phase-12-unified-markdown-base.md`；设计稿：`00-unified-markdown-base.md`；ADR-0014 生效（部分取代 ADR-0013）。
  - W0 审计：`w0-audit.md`；W1 记录：`w1-kernel.md`；**W2 记录**：`w2-reading.md`。
- **W2 已完成（本轮收尾提交见 git）**：
  - 阅读页切统一基座：`workspace/reading_base/{mod.rs, overlay.rs, tests.rs}`；`panes::reading_body` 走 `render_document`，`App.base_reading.enabled` 内部回退开关可切旧预览；`translate::Parsed.rich` → `import_document` → `App.source_rich` 并 `base_reading.reset_doc()`。
  - 双路径截图门禁：`workspace::reading_base::tests::base_matches_legacy_reading_screenshots`（四语料×亮暗，可见差异 ≤10px 已知边界：complex-dark 2px、extra-light 8px 圆角边框抗锯齿；其余 0）。
  - 覆盖层：图片层（位图/GIF/SVG + 阴影 + lightbox source）、透明无障碍（Label/Role::Image/链接/任务/公式/Mermaid/Action）、横向滚动代理（`ScrollRegion` + `BlockUiState.scroll_x` + `md_base/scroll_clip.rs` 平移裁剪与 leaves 平移）、选区/复制（拖选/双击/三击/Ctrl+A/Ctrl+C）、悬停胶囊（代码折行/复制、表格复制）、frontmatter 展开、脚注/大纲跳转、任务锁定忽略。
  - 基座扩展（W2）：`Item::{Border.inside, NativeIcon, Ring, Checkbox, Label, A11yImage, Math.rect/label, Mermaid.label, Image.source, Link.label, Task.start/label}`、`Span.math_label`、`LaidBlock.leaves`、`LaidDoc.sources/estimated`、`LayoutCache::{remote, remote_wanted}`、`md_base/query::{text_selection_rects, selection_text}`、`md_base/scroll_clip.rs`、`md_base/html.rs::{has_inline_html_image, layout_mixed_paragraph}`、`md_base/images.rs` 占位失败原因；`preview/html/mod.rs` 导出 `ImageSpec as HtmlImageSpec`；`preview/md_image/remote.rs` 抽出 `RemoteState`/`poll`。
  - 测试：`reading_base::tests` 6 项（截图门禁 + 公式/Mermaid 无障碍 + 选择复制 + 代码/表格 Action + frontmatter + 脚注/任务/lightbox/横滚）；`md_base::tests` 新增滚动裁剪与远程注入；既有集成 `code_block`/`diagrams_images`/`list_markers`/`math_block`/`w4_content`/`w5_table_lightbox` 在新路径全过；旧预览专属测试（shadow/table_tests/math inline_tests/gif）切旧路径前 `harness.frame()` 刷新无障碍树。
  - 全门禁 passed：fmt / clippy -D warnings / `cargo test --workspace --no-fail-fast`（lib 446 passed + 集成全过）/ check-size / check-secrets。

## 下一步：W3 翻译 + 缩略图切换

1. 先补 W2 遗留微交互（可放 W3 首批）：链接 hover 下划线（旧预览 `inline_text::paint::link_hot`）、代码/表格胶囊按钮自身 hover 底色（`BlockUiState` 可加逐按钮 hover 或 overlay 处理）。
2. 翻译视图（`translate/translate_view.rs`）切基座：段落/行内等复用 `md_base` 布局与 `paint_doc`/覆盖层；对照/仅译文与脚注索引口径对齐；保留内部回退开关。
3. 缩略图卡片（`gallery/thumb/`）切基座：用 `LayoutCache` + `still`/缩放参数排版与绘制（阅读/缩略图同一基座，无第二套）。
4. 每批门禁未过不进下一批：fmt/clippy/test/check-size/check-secrets；W3 稳定后再 W4 编辑收编（整页编辑态/显示开关）与 W5 清理/结构守卫/报告。

## 已确认口径（红线，不重议）

- 解析/渲染/排版唯一基座：阅读/翻译/编辑/缩略图只是覆盖层，不再另起排版；禁止 `md_base` 排版直接读 `aimio-md` AST；禁止模式层自算坐标/行盒/折行/列宽/块间距。
- 编辑激活 = 整页所有块同时处于编辑态；编辑真源保留 `RichDoc`（ADR-0013 核心继续有效）；显示符号是全局设置参数（默认隐藏，设置 › 外观）。
- 源码编辑器/分栏源码侧不纳入基座（ADR-0011）；迁移期旧路径只接受致命修复，新块/样式只加基座；每批门禁未过不进下一批。
- 原文只由「保存」写回；不新增 crate、不改 `third_party/cpui`、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送；安装版在所有者验收合格后主动构建。

## 关键证据 / 注意

- 测试命令（PowerShell）：`cargo test --workspace --locked`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`scripts/check-secrets`。
- 双路径截图诊断（改基座绘制后必跑）：`cargo test -p aimio-app --lib workspace::reading_base::tests::base_matches_legacy_reading_screenshots -- --nocapture`；可选 `AIMIO_W2_CASE=complex` 等只在旧诊断版有效，正式测试失败时打印 row 计数。
- 影子高度对比：`cargo test -p aimio-app --lib md_base::shadow_tests -- --nocapture`。
- 2026-12-20 命中：`Harness::with` 构造时会按默认设置渲染首帧（新路径）；旧路径专属测试把 `app.base_reading.enabled=false` 后须先 `harness.frame()` 再等元素，否则 `find` 会命中构造帧的新路径无障碍树。
- 2026-12-20 命中：整页单 canvas 绘制时，`ui::icons::paint` 会按画布局部坐标做像素取整；文档基座图标用 `ui::icons::paint_doc`（不取整，复刻预览独立画布的亚像素落位）；app 控件图标用 `paint`，cpui 控件（frontmatter 按钮）用 `Item::NativeIcon`（`Painter::icon`）。
- 2026-12-20 命中：overlay 的 Svg 图片 canvas 不能用主题 motion 判 `pointer_events_none`（测试主题 motion=0 会点不动）；点击可用性只看页面是否只读/锁定。
- 2026-12-20 命中：纵向滚动页内的横向滚动代理（`ui.scroll().flex_row()`）需放在交互热点之前声明（下层收手势/滚动条，热点层可点）；偏移经 `ReadingBase.scroll_x` 进 `UiState` 与块级缓存键，重排裁剪由 `md_base/scroll_clip.rs` 完成（只动完全落在 `ScrollRegion` 内的项，且同步平移 `leaves`）。
- 收尾后自测合格可主动 commit（不推送）；安装版构建须所有者验收合格后主动执行。
