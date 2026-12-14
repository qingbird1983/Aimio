# P-012：cpui 对话框的取消只在声明当帧可问

## 现象

文件操作对话框（重命名 / 移动到 / 删除）点「取消」无效：面板闪一下又回来，只能点确认。
点遮罩同样退不出去。未保存确认点遮罩会直接执行挂起的切换（取消变成了确认）。
出现时期：2026-12-14，Q-104 修文件操作面板时。

## 根因

`Ui::dialog_dismissed(key)` 读的是 `ctx.dismissed`，而它在**每帧开始的 `reset_pass` 里清空**
（cpui `context.rs`）。cpui 文档写明「Ask after the dialog is declared」：Esc、遮罩点击、
alert 的取消按钮都在 `dialog_open` / 按钮点击的当帧 push，只有同一帧（dialog 声明之后）
读得到。

原写法在 dialog 声明**之前**问 dismissed（拿到上一帧，已清空 → 永远 false），再
`!is_dialog_open → open_dialog`：取消那一帧 dialog 已被 dismiss，下一帧又因 prompt 仍在
被重新打开，于是「取消无效」。点遮罩的未保存确认更糟：`is_dialog_open` 为 false 让流程
落到 `match proceed`，把挂起动作当成已确认执行。

另一处独立问题：移动到面板把目录列表套在 `ui.scroll().h_fill()` 里，dialog 列内高度
为 0，按钮点不到（看起来「无法操作」）；`ui.menu_item` 在菜单外也不响应点击
（`menu_released_on` 依赖菜单触发器的 `menu_held`）。

## 修复

- `shell/prompts.rs`：`render` 在 dialog 声明**之后**问 `dialog_dismissed`；三个分支的
  取消 / 提交各自 `close_dialog` 并返回 `None`（对话框数据不再挂回）。
- 移动到面板改为普通 ghost 按钮（去掉 scroll，dialog 面板自己会滚），补「取消」按钮。
- 删除面板从 `alert_dialog` 换成普通 `dialog` 自绘两按钮：alert 的遮罩点击按设计
  「do nothing」，普通 dialog 支持点遮罩关闭。
- `workspace/document.rs`：未保存 / 导出覆盖 / 清缓存的 dismissed 检查同样移到声明之后。
- 布局测试 `file_prompts_close_on_cancel_and_scrim` 锁住：取消关闭、点遮罩关闭、
  移动到真的移动文件、菜单里没有「在宫格中打开」。

## 预防

- 任何 cpui 对话框：**先声明，后问 dismissed**；不要在声明前用它做「是否已取消」的分支。
- 弹窗里的选项列表用普通按钮，不要用 `menu_item`（菜单项只在菜单上下文响应点击）。
- 见 `docs/design/ui/pages.md` 对话框系与 `standards/10`；新对话框照 `prompts.rs` 的
  `render` 骨架写。
