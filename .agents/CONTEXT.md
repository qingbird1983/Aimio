# 本轮工作交接（薄入口）

- 日期：2027-01-01 · 会话主题：**Phase-29 M4 验收后修复：双击展开/收叠源码卡不跳 + fold 动效** · 分支 `phase-29-unified-source-truth`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.4（已发布；本轮未升级版本）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- Phase-29 方案、设计稿 00、ADR-0026 已定稿；M1 已落地 `SourceMap`/统一 `SourceSelection`/`SourceDisplay`/`MarkerTransient` 骨架及 `editing` 几何分支迁移。
- M2 本轮提交：
  1. `f12ed79` `aimio-editor::TextDoc` 统一文本内核（文本/LineIndex/选区/文本补丁撤销历史/合并分组）；`TextPatch` 改名避开旧 `TextEdit`。
  2. `7085f4e` `aimio-markdown::query` 源码查询（`hit_source`、`caret_rect_for_source`、`selection_rects_for_source`、`selection_text_source`、`double_click_expand_target`、`SourceExpandKind`）；`aimio-config::Config.editor_expand_kinds`（缺省 ALL + serde 缺字段回退 ALL）。
  3. `1ce06a2` App/源码页接入 `TextDoc`：`App.text` 为唯一可变文本；源码页选区/输入/删除/缩进/查找替换/撤销重做/拖拽经 `TextDoc`；富编辑写回改最小差异补丁 `TextEdit`。
  4. `782898e` 统一块级源码展开层与编辑页双击路由：`LayoutGroup.source`、`source_box::layout_block_source`、全文绝对行号、`SourceDisplay.expanded` 唯一展开真源、双击展开经 `double_click_expand_target` + `config.editor_expand_kinds` 门控。
  5. `b88600d` 设置页「双击展开源码块」目标类型复选弹窗（10 类 `SourceExpandKind`，修改即写盘）。
  6. `3794b64` 统一块级源码卡收拢与源码卡直写 `TextDoc`：
     - 全部顶层块（段落/标题/列表/引用/代码/表格/公式/图片/HTML/Mermaid/frontmatter）共用一张块下源码卡：`LaidBlock.source_card: Option<SourceCardMap>`（卡正文 `text_range` ↔ 整篇源字节 `source_range`）；删除独立 `<img>` 标签卡、Mermaid 内联源码区与 `layout_block_source_chrome`，`MediaSourceToggle` 一律块级（payload 空）；HTML 块不再有每图源码按钮，媒体槽只保留自身缩放按钮。
     - `query::{source_card_hit, source_card_caret_rect, source_card_selection_rects, in_source_card}`；源码卡命中只认 `source_card` 行，模型 `hit_editable_pos` 排除源码卡区域；源码卡内双击/三击正常选词/选块。
     - `aimio-editor::source_box` 改为选区钳制在块源区间的纯计算 `TextEdit` 构造器（`insert_edit`/`backspace_edit`/`delete_edit`/`delete_selection_edit`/`move_horizontal`/`move_line_edge`/`word_selection`/`clamp_selection`），删除旧 `SourceContext`/`source_context`/`source_*` parse 式 API。
     - App 源码卡焦点态（`RichEditorState.source_focus/source_drag_anchor/source_drag_origin`）：`richtext/input_source.rs` 统一经 `App.text.apply(TextEdit)` 提交，再由 `aimio-markdown::document::reparse_preserving_ids` 重建派生 `RichDoc` 并用 `RichEditor::adopt_doc` 保留顶层块 id/子块位置 id，同步 `synced_text`/aria/`App.editor`/dirty。点击/拖选/双击选词/IME/退格/删除/Enter/Tab/撤销重做/Home·End/复制剪切粘贴全部走 `TextDoc`；`Escape` 收起并把模型光标移到块外；打开源码卡不改写模型选区。
     - HTML 渲染表格单元格原地编辑仍保留：模型光标落在 HTML 等源码型块时，`input_source::active_target` 同样把编辑直接送 `TextDoc` 源字节，不再走模型块字段事务。
     - 测试：`phase29_block_source`（全块类 `SourceCardMap` 映射、`reparse_preserving_ids` 块身份保持、全文行号）；`richtext::tests_phase29`（Mermaid/公式统一卡直写 `TextDoc` + 撤销、双击展开门控）；旧 Phase-22 专用源码卡断言按统一卡口径迁移。
  7. `3093c15` 渲染区手势总表冲突清理（2026-12-31）：
     - 渲染区双击统一走 `double_click_expand_target`（含可编辑文本块），删除 `apply_pointer_word` 双击/三击选词选块回退；源码卡内双击/三击选词/选块保留。
     - 单击公式渲染体（行内与块级）不再弹浮层；删除块公式浮层 `MathTarget::Block`/`open_block`/`block_math_at`/`block_math_anchor`/`leave_block_math`（`inline_edit.rs` 只剩行内公式锚定浮层）；行内公式仅在右键「编辑公式」或对象选区按 Enter 打开。Block 公式编辑走统一源码卡（双击展开）。
     - 键盘进入媒体块不再自动展开源码卡（删 `open_media_source_if_folded`）；键盘进入折叠代码块仍自动展开（`apply_move` 保留 `code_collapsed.remove`）。
     - 清理 `richtext-block-math-label` 文案键（中/英）；旧测试迁移为统一卡/对象选区 Enter/非连续点击口径（测试重放同点点击改为 `Harness::advance` 超过双击阈值）。
  8. 本轮标记显隐区间化（2026-12-31，待收尾提交）：
     - 新增 `query::marker_reveal_ranges(doc, caret)`（`query/markers.rs`，经 `query/source.rs` 重导出）：光标所在行内样式/链接/行内代码元素 → 整篇源字节范围；块级前缀 reveal（标题 `# `、引用 `>`、列表标记/任务框、代码围栏首行）。
     - `SourceMap::to_source_range`：模型显示区间 → 整篇源字节区间，终点取前一个内容段末端（不跨过闭标记），供标记范围判断。
     - typeset 统一走源区间显隐：`Ctx` 持有 `doc` + `transient`；`Ctx::marker_visible` 只认 `SourceDisplay.marker_pins` 与 `MarkerTransient.reveal_ranges`（`MarkVisibility::Shown` 仍全显）；行内 `reveal_flags` 由元素源范围与可见区间相交驱动；标题前缀/引用 `>`/列表 marker/任务框/代码围栏 pill 同口径；预览 `Hidden` 也吃 `marker_pins`。
     - 删除 `BlockUiState.caret`（不再允许编辑页按块光标重算标记）；编辑页 `render.rs` 每帧用显示选区光标构造 `MarkerTransient`（`show_markup` + 聚焦 + 非源码卡焦点）；`source_card` 缓存尾部改哈希 `marker_pins`/`reveal_ranges`；`SourceDisplay.shift_edits` 接线到正文同步差异（`sync_rich_to_app`）、源码页 `editor_replace`/`editor_replace_batch`、源码卡 `commit`。
     - 测试：`phase29_markers.rs`（reveal 区间覆盖行内+块级前缀、`marker_pins` 在隐藏预览与编辑 Smart reveal 同文本/同高度/tops、无关 pin 不显标记）；`m1a_show_markup.rs` 改为 `marker_reveal_ranges` 驱动；`phase22_html_source.rs` 去除 `UiState.caret`。
  9. 过渡源码展开状态清理（2026-12-31，待收尾提交）：
     - 删除编辑页 `RichEditorState.source_open/source_fading/source_media`、`blocks::media_reveals`/`source_target_valid`、`ReadingBase.source_target`、`UiState.source_reveal`/`BlockUiState.source_reveal/source_media`/`source_open_block`/`source_open_media`/`source_card_editable`；展开唯一真源 = `SourceDisplay.expanded`（阅读页与编辑页同源），同帧切换/收起，不再有展开/渐退动画帧。
     - `media_card::layout_source_card` 去掉 `reveal` 参数与进度裁剪；`source_active` 焦点环由 `ui_state` 对展开块+活动源码焦点判定。
     - 测试：`common::display_for_ui` 仅兼容 `frontmatter_open`；旧 `source_reveal` 用例改传显式 `SourceDisplay { expanded: Some(id), .. }`；删除 `removing_html_image_clears_out_of_range_source_media`（过渡目标槽已不存在）。现状仍无展开/收起动画（按需再议）。
  10. M2 收尾（2026-12-31，提交 `1714f84`）：
     - 源码卡 IME 预编辑：`overlay::preedit_state`（自 `render.rs` 迁入覆盖层，原 `render.rs::preedit_state`）在 `source_focus` 时把预编辑插入临时源文本并 `reparse_preserving_ids` 重建临时派生文档（块 id/展开态保持）交给基座排版，`source_underline`/`source_caret_pos` 供覆盖层画预编辑下划线并把光标放在预编辑末尾；不写 `TextDoc`、不入撤销；提交仍走 `input_source::insert`。`source_card_hit` 仍只命中卡内行内区域（卡 padding 不落焦点）。
     - 撤销重做 pin 平移：`aimio_editor::diff_bounds`（自 app `bridge.rs` 迁入 `aimio-editor::text_doc`）；`App::shift_pins_after` 在 `TextDoc::undo/redo` 后按前后最小差异调用 `display.shift_edits`；接入源码页 `EditorCommand::Undo/Redo` 与源码卡 `input_source::undo/redo`。
     - typeset 合成标记补齐 `sub`/`sup`（`~`/`^`；`RevealFlags`/`RunState` 增两字段，`inline_spans` 消费），与 `marker_reveal_ranges`/`marker_pins` 同口径。
     - 测试：`phase29_markers::sub_and_sup_markers_reveal_by_source_range`；`tests_phase29` 增源码卡双击选词/三击选块、源码卡 IME 预编辑、源码卡撤销重做平移 pin；`editor::commands::tests::undo_and_redo_shift_marker_pins`；`text_doc_tests::diff_bounds_finds_minimal_utf8_replacement`。
  11. 不可编辑对象选中态 + 手动固定标记 UI 入口（2026-12-31，所有者定样式/手势，待收尾提交）：
     - 选中态：`RichEditorState.selected_block: Option<BlockId>`（`focus_reset`/`blur`/`close_source` 清除）；`input/keys.rs` 按下不可编辑区（`hit_at` 无命中）按 `query::block_at` 设块选中，可编辑落光标/源码卡命中/双击展开/键入/导航/Esc 清除；`overlay::paint_selected_ring` 画整块 1px `accent` 像素对齐圆角发丝焦点环（`TYPOGRAPHY.code.radius`，与媒体/代码悬停环同口径，不改布局）。
     - 固定标记：`SourceDisplay::{has_pin_for, pin_reveal_ranges, unpin_reveal_ranges}`（相交/端点相接、去重、空区间忽略）；`RichEditorState.menu_pin: Option<Vec<Range<usize>>>`；`context_menu::open_context` 经 `hit_editable_pos` 取右键可编辑位置 → `query::marker_reveal_ranges`；右键菜单「固定显示标记/取消固定标记」（`richtext-marker-pin/unpin`）→ `RichCommand::ToggleMarkerPin` 改 `app.display.marker_pins`（不改文档/dirty，仅重排）；`context_menu::render` 透传 `CpuiText` engine。不可编辑对象/空白处不显示该项。
     - 测试：`tests_phase29::{clicking_non_editable_block_selects_it_and_double_click_expands, context_menu_pins_and_unpins_markers}`；`typeset::display::tests::marker_pins_toggle_and_match_by_overlap`。
     - 所有者 2026-12-31 验收通过；M2 验收态（`d89e0e4`）在独立临时 worktree（构建后已清理）构建安装版（版本 0.1.4 不升）：`dist/aimio-0.1.4-setup.exe` 8,837,506 B（2026-12-31 23:48:59，`sha256:94b32099b6f67f7d1c341601e06e0b1358e4f7a0ba854a41e4504f233cd1d4b7`）；`target/release/aimio.exe` 同步为验收态（23:48:53，24,295,424 B）。
  12. M3-1 增量重解析（2026-12-31，待收尾提交）：
     - `document/reparse.rs`：新增 `ReparsePlan { changed, full, block, old_range }`、`plan_reparse(doc, old_range, insert)`、`reparse_blocks(old, source, plan)`；局部仅段落/标题/代码块（且 `children` 空），段落/标题增删换行直接 `full`；`try_reparse_block` 用局部 `import` + 校验（单块且 `source` 覆盖局部全文、同块类/标题级别/代码语言）→ 接受，否则自动回退 `reparse_document`。
     - `document/source_map/splice.rs`（新子模块，`source_map.rs` 末尾重导出）：`splice_incremental`（去旧块叶 + 后续块叶按 delta 平移 + 局部叶按 id 映射并加块起止偏移）、`remap_ids`（整篇 fresh→final id 重映射）、`complete_empty_leaves`（`remap::add_empty_leaves` 改 `pub(super)`）。
     - 整篇路径 `reparse_preserving_ids` 改单次 `import` + `reassign`（有旧块继承旧 id、新增块用 `max_id+1` 起分配、children 数量相同才递归继承；记录 fresh→final 映射）→ `remap_ids(fresh.source_map)`，不再经 `refresh` 二次 import。`shortcut:` 未变块按值 clone（O(块数) 拷贝换免重解析）。
     - app：`input_source::sync_derived_doc` 与 `overlay::preedit_state` 改 `diff_bounds` → `plan_reparse` → `reparse_blocks`；`structure_guard` 断言同步改 `plan_reparse`/`reparse_blocks`。
     - 测试：`crates/aimio-markdown/tests/phase29_reparse.rs` 4 条（段落局部+后续块 source/SourceMap、结构敏感回退、代码块插行、300 步随机编辑与全量对拍 export/semantic_hash/块 kind+source/`to_source`/`from_source`）。

  13. M3-2 正文编辑接 `TextDoc`、删第二副本（2027-01-01，待收尾提交）：
      - `TextEdit`/`diff_bounds` 迁至 `aimio-markdown::document::text_edit`（`aimio-editor` 重导出）；`TextDoc` 撤销步改顺序补丁层（`layers: Vec<Vec<Patch>>`，同 kind + 选区首尾相接合并为一步，undo 逆层序复原、redo 正层序重放，undo/redo 后 `merge_blocked` 断组）。
      - `RichEditor` 成为派生规划器：`planner`/`planner_from_source` 关闭自身历史；`apply` 产出最小 `TextEdit` 入 `pending_edits` 并采用规划器 `doc_after`（保留块身份）；`take_pending_edits`；`adopt_doc` 清空待提交队列。
      - App 统一提交：`with_editor` 成功后 `commit_editor_edits`（待提交队列逐条 `TextDoc::apply` + `display.shift_edits` + dirty/aria/选区同步）；`after_edit`、`insert_text`、`find::replace_current/replace_all`、`flush_rich_to_reading`、`input_source::sync_derived_doc` 均接统一路径；`rebuild_derived_doc` 为撤销/重做/源码编辑后的派生重建（diff_bounds → plan_reparse → reparse_blocks → adopt_doc）；`history_step` 走 `TextDoc::undo/redo` + pin 平移 + 重建，快捷键/右键菜单/`can_undo`/`can_redo` 统一改读 `TextDoc`。
      - 删 `App.editor` 字段与全部读写（改 `app.text.text()`）；删 `sync_rich_to_app`；`ensure_rich_session` 更名 `ensure_derived_doc`（只从 `TextDoc` 导入派生文档，长文档后台线程用 `planner_from_source`）；`handle_input` 末尾在非源码卡焦点时 `sync_selection_from_editor`，断开连续键入分组。
      - 守卫：`structure_guard::unified_source_truth_has_no_second_editor_copy` 禁止 `sync_rich_to_app`/`ensure_rich_session`/`App.editor` 与 richtext 内 `RichEditor::from_source/new`、`.history.`、`editor.export/undo/redo` 回潮。
      - 测试：`text_doc_tests::{typing_after_undo_or_redo_starts_new_step, typing_merges_non_append_rules_into_one_step}`；app lib 446 全过、全量 workspace 测试通过。
  14. M3-3 删除旧 `RichEditor` 接口、markdown 测试迁规划器口径（2027-01-01，待收尾提交）：
      - `document/history` 改名 `document/planner`（删 `store.rs`/`session.rs`）；`RichEditor` 改名 `EditPlanner`（纯规划器：派生 `RichDoc` + 选区 + 待定样式 + `pending_edits`）；删 `History`/`MAX_HISTORY_*`、`from_source`/`planner`/`planner_from_source`/`reload`/`export`/`undo`/`redo`/`edit_source_block`/`release_editing_session`；新增 `from_markdown` 构造与只读 `source()`。
      - 全仓 `EditPlanner` 替换；app `RichEditorState`/字段名保留但类型改 `EditPlanner`，`release_document_page` 直接 `select_caret(doc.start_pos())` 回收选区/待定样式。
      - markdown 测试迁移：`editor.export()` → `source()`；`edit_source_block` 测试经 `tests/common::PlannerSourceBlockExt::apply_source_block`（`set_source_block` + `EditPlanner::apply`）；删/迁 undo/redo/history 断言（单步命令改断言 `take_pending_edits()` 数量与 `EditKind`，依赖撤销前置状态处重建规划器；历史合并/IME 不合并/100 步上限由 `aimio-editor::text_doc_tests` 覆盖）；`fuzz` 去掉撤销全链段。
      - 守卫：新增 `crates/aimio-markdown/tests/phase29_guard.rs`（禁旧 `RichEditor`/`History`/历史与源码块事务接口回潮）；app `structure_guard::unified_source_truth_has_no_second_editor_copy` 更新为禁 `EditPlanner::from_source`/`edit_source_block`/`.history.`/`editor.export/undo/redo`。
      - 测试：`text_doc_tests::ime_commits_are_never_merged_and_history_caps_at_limit`；全量 workspace 测试、fmt、clippy `-D warnings`、check-size、check-secrets 通过。

  15. M4 分栏右栏选区同步 + 守卫 + 收尾（2027-01-01，待所有者实机验收后构建安装版）：
      - `panes::reading_body` 改为以 `app.text.selection()` 为阅读选区输入传给 `render_document`（不再借用 `editor.selection`）；帧末选区变化时 `app.text.set_selection` 并写 `editor.selection`；分栏（`Layout::Split`）选区变化时设 `source_editor.refocus=true`、`follow=true`、`preferred_x=None`（焦点归左栏源码编辑器并滚入光标行）。
      - `app.rs::ui_inner` 帧首：非解锁编辑页且无 `source_focus` 时把 `text.selection()` 同步到 `EditPlanner.selection`（源码页/分栏左栏点击驱动选区，右栏同帧读 `text.selection` 高亮跟随）；解锁编辑页内仍由 `handle_input`/`with_editor` 维护，避免覆盖页内对象/公式浮层选区（修复 4 个编辑页回归测试）。
      - 守卫：app `structure_guard::phase29_unified_selection_and_display_guards`（`ReadingBase` 禁持选区字段、阅读页唯一选区接线、分栏 refocus/follow 接线、禁 `source_open`/`source_fading`/`source_media`/`source_reveal`/`source_target:`/`expanded_blocks`/`MathTarget::Block`/`struct TextDoc`/`struct EditorState`、禁 editor/richtext/md_base 用 `chars().count()` 估算宽度）；markdown `phase29_guard` 补 `SourceDisplay.expanded: Option<BlockId>` 与 `MarkerTransient` 断言。
      - 测试：`split_source_sync_tests::split_right_preview_selection_syncs_to_left_source_editor`（右栏点击/拖选写唯一选区、焦点回左栏、`follow` 消费、左栏点击后右栏同段落区域像素随共享选区改变）；`reading_base::tests::base_selection_copy_and_double_click_work` 增断言 `text.selection == editor.selection`；全量 workspace 测试（app lib 447 passed）、fmt、clippy、check-size、check-secrets、`cargo test -p xtask` 通过。
      - P3 已定（所有者 2027-01-01 验收后明确取消折叠光标）：只读预览（锁定阅读页/分栏右栏）只画选区高亮，`selection.is_empty()` 时不绘制覆盖层；`selection.rs` 只承载选区高亮，`overlay.rs` 571 行；守卫禁止 `selection.rs` 出现 `caret_rect_for_source(`。

   16. 双击展开源码不跳 + 展开/收叠动效（2027-01-01，所有者验收后新要求）：
       - 视口稳定：`richtext/blocks.rs::keep_source_viewport`（`follow=false` + `viewport.pending_anchor = viewport.anchor`）接在 `close_source` 与 `toggle_source`（双击/源码按钮切换/Esc 收起均经此）；双击展开只向下增高源码卡，展开块及上方内容静止，不再被 press 遗留的 `follow` 滚到源码卡起点；下方块随新高度平移。
       - 动效：`UiState`/`BlockUiState.source_fold: Option<u16>`（0..=1000 展开进度；`None` 按 `SourceDisplay.expanded` 直接完全开合）进入块缓存键；`source_box::layout_block_source` 按进度算 `card_y = height + gap * p`、完整高度 `layout_source_card(..., open)` 动画帧只裁卡高/可见文本（不产 `SourceCardMap`/文本行/命中，按钮仅在 `btn_y + BTN <= 可见底` 时画），完整帧走原路径；`SourceDisplay.expanded` 仍唯一展开态。编辑页 `blocks::source_fold_progress`（`RichEditorState.source_folding` 活跃集）与阅读页 `reading_base::source_fold_progress`（`ReadingBase.source_folding`）由 `ui::motion::fold(("source-fold", id), open)` 驱动，首见目标键先 `motion::snap(…, 0.0)` 播放入场；旧块留在活跃集播完收起到 q==0 移除；完成后展开块不写 `Some`（走 display 完整路径）。`reset_doc`/`focus_reset` 清空活跃集。
       - 缓存：`BlockCacheKey`/`EstimateKey` 增按块 `expanded: bool`，`view_hash` 不再哈希 `SourceDisplay.expanded`（仍哈希 `marker_pins`/`transient`）；展开/收起只重排该块，其它块缓存与估算保持；动画帧仍按 `ui_signature` 变化只重排受影响块。
       - 守卫：app `phase29_unified_selection_and_display_guards` 断言 `blocks::source_fold_progress`/`render`/`reading_base` 接线与 `keep_source_viewport` 锚点/清 follow；markdown `phase29_guard` 断言 `BlockUiState.source_fold: Option<u16>` 与 `source_box` 读 `source_fold`/`display.is_expanded`。
       - 测试：`richtext::tests_phase29::{source_card_expand_and_collapse_animate_without_scrolling_viewport, double_click_expand_near_viewport_bottom_keeps_upper_content_still}`（motion=true；后者用超高代码块使源码卡落在视口外，断言展开/收起不滚动、块顶不动、后续块下移）；`reading_base::tests_source::base_media_source_toggle_expands_with_fold_animation`；核心 `audit36_markdown::source_card_fold_frames_clip_height_and_only_invalidate_expanded_block`（动画帧高度随进度递增、无编辑映射、展开只 miss 1 块）。

   17. 取消不可编辑对象单击选中环（2027-01-01，所有者要求：媒体自身已有悬停蓝环，整块环错位重叠且口径不同）：
       - 删除 `RichEditorState.selected_block` 字段及所有读写（`focus_reset`/`blur`/`close_source`/`toggle_source`/`keys.rs` 落光标/输入/按键清理）；删除 `richtext/overlay.rs::paint_selected_ring` 与 `render.rs` 绘制（连带清理 `overlay.rs` 的 `BlockId`/`Path`/`StrokeStyle` imports）；`keys.rs` 单击不可编辑区域改为无附加动作（仅清 `dragging`/`drag_origin`），媒体/代码自身悬停环照旧。
       - 守卫：app `structure_guard::phase29_unified_selection_and_display_guards` 禁词新增 `selected_block`/`paint_selected_ring`；测试改写为 `richtext::tests_phase29::clicking_non_editable_block_draws_no_ring_and_double_click_expands`（先点可编辑段落稳定聚焦、`move_to` 停稳 hover 后记录快照，单击不可编辑 HTML 块像素不变；双击仍展开统一源码卡）。
       - 文档同步：设计稿手势总表单击不可编辑区改「无附加动作/无整块焦点环（媒体悬停保留）」、删除选中态视觉条款、app 单击路由与验收条目同步；roadmap Phase-29 行更新。

## 边界与未完成（下一步）

- M4 已获所有者验收通过（2027-01-01）；验收后依次：曾按要求补右栏折叠光标 → 所有者随即取消（已移除，只读预览只画选区高亮）；按要求修复双击展开上下乱跳（只向下展开、视口锚定不滚）并加展开/收叠 fold 动效；按要求取消不可编辑对象单击整块选中环（`selected_block`/`paint_selected_ring` 删除，媒体/代码自身悬停环保留）。安装版按最终状态重建（版本 0.1.4 不升）。发布需所有者明确要求。
- 安装版（2027-01-01 构建）：`dist/aimio-0.1.4-setup.exe` 8,842,034 B（2027-01-01 02:30:36，sha256 `a071ac4cc8db9d61371e9f1515d7a1d65c999f036928920cbb1e7b8c64328e26`）；`target/release/aimio.exe` 24,313,856 B（02:30:31）。
- 可选后续（未列入当前阶段）：`EditPlan`/规划函数改纯输出 `TextEdit`、正文 `EditPlanner::apply` 改用 `reparse_blocks` 统一派生；增量重解析局部块类扩展（列表/引用/表格等）；长文档性能验收（`cargo xtask bench` 已知 parse 超预算，markdown 1.0 限制）。
- 增量重解析当前局部覆盖仅段落/标题/代码块；表格/列表/引用/公式/HTML/frontmatter/图片块内编辑仍回退整篇（结果正确，后续按对拍扩展）。未变块按值 clone 未做结构共享（`shortcut:`）。
- 源码卡展开动效：动画帧（`source_fold` 0..999）不可编辑/不可命中、无头部按钮（卡高足够时显示复制/关闭按钮）；已完成展开（`None`/1000）走原完整路径。阅读页与编辑页各自持有动画活跃集（同帧独立键，视觉同步）；切页回来若展开块仍存在会按新页首次入场播放一次展开动效。`SourceDisplay` 展开切换瞬间骨架 display 变化走一次全量窗口循环（其它块块缓存命中，不再重排）。
- `EditPlanner`（原 `RichEditor`）规划器实例仍持派生 `RichDoc` + 规范选区 + 待定样式 + 待提交 `TextEdit` 队列，但无历史/导出接口（`document::mod` 不再导出 `History`/`MAX_HISTORY_*`）。撤销/重做后的派生重建走 `reparse` 的 id 映射（交换块按位置匹配可能对调 id，选区经源字节恢复不受影响）。
- 标记显隐当前覆盖：行内 bold/italic/delete/highlight/sub/sup/code/link（含表格单元格内）、标题 `# `、引用 `>`、列表 marker/任务框、代码围栏语言 pill；公式/Mermaid/HTML/frontmatter 仍以统一源码卡展开呈现，无独立行内标记层。
- 选中态口径：块级整块环（不细分块内子对象）；`query::block_at` 命中哪块就选哪块，块间空白清空选中。固定标记入口仅在编辑页渲染区可编辑文字处右键；源码卡内、预览/阅读页尚未提供固定入口。取消固定按“与候选区间相交”移除 pin（可能连带移除重叠的相邻固定）；undo/redo 与编辑区间相交时 pin 丢弃（不保留 pin 历史）。

## 验证（本轮）

- **passed**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（全部通过；app lib 450 passed；markdown `audit36_markdown` 新增 fold 动画帧/单块失效测试）、`scripts/check-size`、`scripts/check-secrets`、`cargo test -p xtask` 7 passed。
- **安装版**：本次（取消不可编辑对象单击选中环，含双击展开不跳 + 展开/收叠 fold 动效）已重建 `dist/aimio-0.1.4-setup.exe` 8,842,034 B（2027-01-01 02:30:36，`sha256:a071ac4cc8db9d61371e9f1515d7a1d65c999f036928920cbb1e7b8c64328e26`）；`target/release/aimio.exe` 24,313,856 B（02:30:31）；版本 0.1.4 不升。
