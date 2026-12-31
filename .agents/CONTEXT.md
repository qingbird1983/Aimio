# 本轮工作交接（薄入口）

- 日期：2026-12-31 · 会话主题：**Phase-29 M2：TextDoc 接入 App/源码页 + 统一块级源码展开层** · 分支 `phase-29-unified-source-truth`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.4（已发布；本轮未升级版本）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- Phase-29 方案、设计稿 00、ADR-0026 已定稿；M1 已落地 `SourceMap`/统一 `SourceSelection`/`SourceDisplay`/`MarkerTransient` 骨架及 `editing` 几何分支迁移。
- M2 本轮提交：
  1. `f12ed79` `aimio-editor::TextDoc` 统一文本内核（文本/LineIndex/选区/文本补丁撤销历史/合并分组）；`TextPatch` 改名避开旧 `TextEdit`。
  2. `7085f4e` `aimio-markdown::query` 源码查询（`hit_source`、`caret_rect_for_source`、`selection_rects_for_source`、`selection_text_source`、`double_click_expand_target`、`SourceExpandKind`）；`aimio-config::Config.editor_expand_kinds`（缺省 ALL + serde 缺字段回退 ALL）。
  3. `1ce06a2` App/源码页接入 `TextDoc`：
     - `App.text: TextDoc` 为唯一可变文本；`App.editor` 暂保留为只读同步快照（M3 删除）。
     - 源码页选区/输入/删除/缩进/查找替换全部/撤销重做/选区拖拽经 `TextDoc`；`source_editor: EditorState` 仅作视图态（layout/highlight/scroll/focus/IME）并用 `sync_text(&TextDoc)`/`ensure_layout(&TextDoc)`。
     - 富编辑会话 `sync_rich_to_app` 以公共前后缀最小差异补丁 `TextEdit` 写回 `TextDoc`（不再 `invalidate` 清史）；`ensure_rich_session`/`poll_session`/选区交接/保存/翻译防抖均改读 `TextDoc`。
     - 源码命令测试、查找测试、split 同步回归测试、富文本外部改写测试迁移到 `TextDoc`/新写回入口。
  4. `782898e` 统一块级源码展开层与编辑页双击路由：
     - `LayoutGroup.source: Range<usize>` 记录顶层块源码范围；`layout_group_top` 在 `SourceDisplay.expanded == Some(block)` 时追加统一块源码卡（`source_box::layout_block_source`，源码卡复用 `layout_source_card`，复制/关闭按钮，行号按整篇源文本绝对行号；frontmatter 收起专门源框并走统一卡；`LayoutFamily` 中媒体/HTML/Mermaid 暂走既有专门卡）。
     - 源码卡行号 gutter 与 `push_line_numbers` 在 `typeset/source_card.rs`；HTML/媒体/Mermaid 源卡也带行号；`source_box` 删除 `append_source_card`/`layout_editable_source`，仅保留媒体槽登记。
     - 编辑页 `SourceDisplay.expanded` 是唯一展开真源：`richtext/blocks.rs::media_reveals` 以 display 同步 `source_open/fading/source_media` 动画态；`toggle_source` 公开；点击展开块外部先关闭；双击非可编辑渲染块经 `double_click_expand_target` + `config.editor_expand_kinds` 门控切换展开；富编辑/文档替换后 `retain_expanded_block` 清理失效展开目标。
     - 新测试：`crates/aimio-markdown/tests/phase29_block_source.rs`（统一卡+绝对行号+预览/编辑几何一致、frontmatter 统一卡）；`crates/aimio-app/src/richtext/tests_phase29.rs`（双击展开/收起、`editor_expand_kinds` 门控）。
  5. `b88600d` 设置页接入：`settings/settings_expand.rs` 通用页「双击展开源码块」摘要按钮 + 目标类型复选弹窗（10 类 `SourceExpandKind`，修改即写盘），双语文案与设置测试 `settings/expand_tests.rs`。

## 边界与未完成（下一步）

- `RichEditor` 仍是过渡编辑规划器：富编辑自身保留 doc/history；源码卡内编辑（HTML/图片/Mermaid/公式等）仍走 `richtext/input_source.rs` + `SourceContext`/`RichEditor::edit_source_block`，不是直接编辑 `TextDoc`；普通块通用源码卡当前只读（frontmatter/definition 可编辑）。
- 统一展开层已覆盖任意顶层块的显示/行号/路由，但 HTML/图片/公式/Mermaid 仍用各自 `MediaSlot`/`block_source` 专门源码卡（共享 `layout_source_card`/`SourceDisplay`）；后续需按 M2 继续收拢为唯一块级源码卡并去掉专用媒体槽源码目标（`ReadingBase.source_target`/`source_media` 过渡态）。
- `MarkerVisibility`/`SourceDisplay.marker_pins`/`MarkerTransient.reveal_ranges` 尚未接入实际标记渲染/光标 reveal（编辑页 Smart 仍经 `BlockUiState.caret`）。
- `TextDoc.selection` 与 `RichEditor.selection` 在非布局切换期间仍双份；M4 统一会话选区与阅读页选区同步。
- `App.editor` 旧快照与 `EditorState` 旧游标/历史字段/API 仍供测试与过渡；M3 删除。

## 验证（本轮）

- **passed**：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（全部通过，无失败）、`scripts/check-size`（超限 0，活文档告警仍在）、`scripts/check-secrets`（1333 文件通过）。
- **not run**：安装包重建/UI 目测（本轮未改发布态与视觉基准，无版本号升级）。
