# P-054-编辑页预编辑占位与双模式滚动锚点

## 现象

Q-172（2026-12-21）所有者实机反馈两个编辑页问题：
1. 光标处开始打字（中文输入法组合期间），光标后的文字不随输入向后让位，预编辑串直接叠在后文上。
2. 预览页滚动到文档中部点锁切编辑，页面跳回文档开头。

## 根因

1. IME `preedit` 只在覆盖层用 `p.text` 画在光标矩形处，基座排版输入仍是提交前的 `RichDoc`，预编辑没有占位宽度，后文自然不移动。
2. 模式切换时 `RichEditorState.clear()` 留下的 `scroll_reset` 在编辑页首帧无条件归零；更隐蔽的是，即使复制像素偏移也不准：阅读与编辑各持一套 `LayoutCache`，窗口化排版对未命中块的**估算高度**与实排高度不同（`estimate_group` 按字宽 0.9×字号估行数会偏大），同一像素 y 在两边对应不同段落，近文末还会被 `max_offset` 夹回。

## 修复

- 预编辑：`richtext::render` 在聚焦且有 `ui.input().preedit` 时，克隆 `RichEditor`（仅模型）插入预编辑（`EditKind::Ime`，同步 `pending_marks`）交给基座排版，覆盖层只在排版结果上画下划线与 `ime_caret`；真实文档/历史/投影不动。
- 滚动：核心新增 `query::scroll_anchor`（视口顶内容坐标 → 块 id + 块内偏移）与 `query::scroll_offset_for`（锚点 → 新排版内容坐标）；阅读页与编辑页各存当前锚点，`toggle_lock`/`set_layout` 双向传锚点，目标页首帧用自己的 `LaidDoc` 换算偏移并 clamp。`preview_scroll_reset` 改成恢复到 `app.preview_scroll`（0 = 换文档归零，编辑偏移 = 回切恢复）。

## 预防

- 编辑页任何「临时显示态」（预编辑、悬停、浮层）若会改变文本占位，应作为派生文档进入基座排版，不得在覆盖层叠画自算文字。
- 同一文档的两种模式/两个滚动容器不能只同步像素 offset：窗口化缓存状态不同，必须用内容锚点（块 + 块内偏移）恢复。
- 回归在 `crates/aimio-app/src/richtext/tests_regressions.rs`（预编辑后文让位、双向切换同块同偏移）。
