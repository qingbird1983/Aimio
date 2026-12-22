# P-058-cpui 聚焦超大编辑画布会把滚动拉回顶部

## 现象

编辑页滚动到文档中部/底部，框选文字后：
- 点选区浮动工具栏里的任意按钮（格式/转换等），文档跳回头部；
- 右键菜单里点任意命令（例如「复制」不改文档也跳），文档跳回头部；
- 右键菜单按 Esc/点外部关闭时同样可能跳。

只在滚动后出现；文档顶部时无感知。

## 根因

1. cpui `Ui::focus(&canvas)` 会触发 `request_focus` → `reveal_focus` → `reveal_plan`。
   编辑画布是整篇文档高的超大 widget，`offset_to_reveal` 对「比视口还大」的目标按
   **首端对齐**（`delta = at - (start + MARGIN)`，clamp 到 0），于是聚焦会把滚动归到 ~page_top。
2. 工具栏按钮是非聚焦 canvas，按下帧 cpui 因 `focus_claimed == false` 在 build 末尾清焦点；
   下一帧覆盖层 `refocus` 再 `ui.focus(&canvas)` → 触发上面的 top 对齐。
3. 右键菜单 `ui::menu_system::context` 打开后把焦点放到菜单行；关闭时 `close_menu` 通过
   `ui.focus(&return_focus)` 把焦点还给编辑画布 → 在**同一帧**就触发 reveal 归顶，
   迟一帧的 `refocus` 捕获到的滚动值已经是顶部 40px。

## 修复

- `richtext/mod.rs`：处理 `refocus` 时先记 `scroll_to = Some(当前 offset)` 再 `ui.focus(&canvas)`；
  `scroll_to` 在下一趟布局由已有 restore 分支 `set_scroll_offset` 恢复。
- `richtext/context_menu.rs`：菜单从开到关（选中命令、Esc、外部点击）的帧里设置
  `scroll_to = Some(view_offset)`，因为 `close_menu` 的回焦 reveal 就发生在该帧，必须同帧挂钩。
- `richtext/input.rs`：`scroll_caret_into_view` 真正滚动时清掉 `scroll_to`，防止旧的恢复值压过
  `after_edit` 的光标跟随滚动。
- 回归：`richtext/tests_regressions.rs::toolbar_click_keeps_scroll_offset_when_document_scrolled`
  （滚动到 2218px 后分别点工具栏加粗、右键菜单复制，偏移保持不变）。

## 预防

- 任何覆盖层/菜单/浮层在关闭后回焦编辑画布，都要假定 `ui.focus(超长 canvas)` 会把滚动拉回顶部：
  要么保持滚动偏移（`scroll_to`/锚点）并在回焦同帧记录，要么避免对它调用 `ui.focus`。
- 后续新增右键命令、选区工具栏按钮、弹层按钮或文件/对话框回焦路径，回归测试都要在**已滚动到
  底部**的页面上点击并断言 `view_offset` 不变；只在顶部测试抓不到。
- 编辑页 `refocus` 的处理顺序：`refocus` 在 `input::handle_input` 之后、`scroll_caret_into_view`
  之前；新增滚动逻辑时保留「follow 滚动优先于 refocus 恢复」的语义。
