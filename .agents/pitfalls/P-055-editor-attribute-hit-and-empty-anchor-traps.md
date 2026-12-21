# P-055-编辑页属性块桥接基座的四类陷阱

## 现象

Phase-13 M2（Q-176/Q-177）把属性块编辑接到基座 `typeset`/`scene`/`query` 时连续踩到同类问题：

1. 宽表/不折行代码横向滚动：叠加 `scroll().flex_row()` 代理容器后，表格单元格点击被容器吞掉。
2. 代码卡语言胶囊（或 callout 头）点开后，下一帧顶部条输入框失焦/被抢回画布焦点。
3. 空表格单元格与 Enter 新拆出的空段落无法落光标/显示光标；空段落每帧被
   `query::caret::normalize_caret` 拉回第一段（续写文字落到前段）。
4. frontmatter 展开态只画源码框时，折叠按钮消失（按钮命中在摘要行上），无法收起。

## 根因

- 编辑页覆盖层只允许消费 `Scene.hits` 与核心 `query`；用额外容器/自算几何承载滚动或命中会截断
  基座命中链。
- 顶部条面板与画布共用焦点：动作处理末尾统一 `ui.focus(canvas)` + `refocus=true`，把刚取得焦点
  的输入框抢走。
- 基座映射以 `LaidBlock.spans` 为真源：无文本的空叶没有模型 span，`offset_for_model` /
  `locate_display` 直接失败；`normalize_caret` 回落 `initial_pos` 导致光标跨块跳回。
- 展开态换了一套布局（源码卡片）却没保留带折叠按钮的摘要行。

## 修复

- 横滚：`richtext/blocks.rs` 读 `Input.scroll_x` / Shift+滚轮，在 `ScrollRegion` 命中内更新
  `UiState.scroll_x`；核心 `typeset::scroll_clip::apply_lines` 同步平移查询几何（不叠代理容器）。
- 焦点：动作按钮若打开持续面板/顶部条（`CodeLanguage`/`CalloutEdit`），`blocks::render_hits` 与
  右键菜单分支不得把焦点还给画布。
- 空叶锚点：表格空单元格用 `typeset::inline::empty_anchor_line` + `blocks_table` 编辑态占位行；
  空段落用 `typeset::blocks::layout_empty_paragraph` 编辑态零宽锚点行（高度=正文行高，阅读态不变）。
- frontmatter：`layout_frontmatter_block` 编辑展开 = 摘要行（保留按钮）+ 源码框；阅读展开仍键值卡。
- 选项 overlay 顺序：`blocks::render_hits` 先于 `context_menu::render`（结构守卫断言）。

## 预防

- 编辑页新交互只加在「核心排版/查询输出 + app 覆盖层消费」两端；禁止自造布局/几何/滚动容器
  （结构守卫 `richtext_uses_base_scene_and_has_no_self_layout`）。
- 任何会改变文本/块几何的显示态先进 `typeset`（`DisplayOptions.editing`/`UiState`），无 span 的
  空叶必须补锚点行，并保证阅读态不生成。
- 回归：核心 `tests/m2_code_table.rs`、`tests/m2_containers.rs`、`tests/m3_editing_flow.rs`；
  app `richtext::tests::{m2a,m2b,m3}`。

##（如复发）再次发生记录

- 2026-12-22 M3 回归再次撞到空段落无锚点：由 `tests_m3.rs` 分隔线输入规则暴露，按上法修复并补
  核心 `m3_editing_flow::empty_paragraph_keeps_caret_hit_and_editing_anchor`。
