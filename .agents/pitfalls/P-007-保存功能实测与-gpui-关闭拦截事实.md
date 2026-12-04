# P-007-保存功能实测与-gpui-关闭拦截事实

- 日期：2026-12-04（Q-009 保存轮）
- 环境：`loommd-app` / gpui-kit 0.12 / Windows / release 真机（computer-use 自动化 + 字节核对）

## 坑 1：保存必须取编辑器当前值，不能用防抖后的 `source`

- 现象：预览同步有 200ms 防抖（P-003 坑 1），`App::source` 落后于编辑器。
- 根因：若保存写 `source`，"打完字立刻 Ctrl+S"会丢掉最后 200ms 的输入——静默丢数据。
- 修复：`save()` 读 `editor_state.value()`，并在写盘前 `apply_source` 一次把派生视图 flush 到最新。
- 预防：任何"落盘 / 导出"路径都要问一句"取的是编辑器值还是派生值"。

## 坑 2：未保存判定按内容比对，不按事件计数

- 现象：编辑器的 `observe` 会因选区 / 焦点变化触发（P-004），计数法会把"只是点了下鼠标"判成脏。
- 修复：`dirty = 编辑器值 != 磁盘基线`；基线在读入与每次保存成功后更新。
- 实测：干净文档上按 `Ctrl+A` / `Home` / `Shift+End` / `Ctrl+End` 连续操作，标题与状态栏都不出现未保存标记。
- 附带：读取失败（`Document::Failed`）与未打开文档都不可保存——否则等于用空内容覆盖原文件。

## 坑 3：gpui 的关闭拦截与"确认后关闭"

- `window.on_window_should_close(cx, |window, cx| -> bool)`：返回 `false` 阻止关闭；回调里拿得到 `&mut Window` 与 `&mut App`。
- 确认后要真的关掉用 `window.remove_window()`——它**不会**再次触发 `on_should_close`（平台关闭请求才会触发），
  所以"保存后关闭 / 不保存关闭"可以直接调；反之若在回调里返回 `true` 就没法再拦。
- `Window` 上还有 `platform_window.on_close`（原生销毁时也会 `remove_window`），与本路径互不干扰。

## 坑 4：AlertDialog 自定义 footer 后，默认按钮与回调都不再生效

- `AlertDialog::footer(DialogFooter::new()...)` 一旦设置，`build_surface` 就跳过默认的 OK / Cancel 页脚，
  `on_ok` / `on_cancel` 不会被调用。
- 自定义按钮要自己收尾：`window.close_dialog(cx)`（`WindowExt`），需要关窗时再 `window.remove_window()`。
- 默认焦点落在页脚第一个按钮——把「取消」放第一位即得到"安全默认"（实测焦点确实在取消上）。
- builder 闭包可能在对话框层重建时**再跑一次**，别在里面建实体、别做重活（gpui-kit 文档明示）。

## 坑 5：全局快捷键的三段式

- `gpui_kit::actions!([Save])` 定义动作 → 在 `run()` 的 App 上下文里 `cx.bind_keys([KeyBinding::new("ctrl-s", Save, None)])`
  → 根元素 `.on_action(cx.listener(|this, _: &Save, _, cx| ...))`。
- 实测编辑器聚焦时 `Ctrl+S` 正常触发（gpui-component 未占用 `ctrl-s`），且不抢焦点。

## 坑 6：CRLF 文档不会被编辑器归一化

- `InputBaseState::default_value` 走 `normalize_input`，它**只对单行输入**去掉 `\n\r\t`；多行 Editor 原样进 Rope。
- 实测：CRLF 文档打开后不判脏；保存后 `od -c` 逐字节保留 `\r\n`，也不追加结尾换行。

## 坑 7：computer-use 的两个坑（本轮实测）

- `activate_window` 可能带出一次点击：本轮它点到了「翻译全文」与「仅译文」，真实消耗了一次 DeepSeek 翻译。
  → 验证无关功能时先看清当前状态，必要时用键盘路径（`press_key` / `type_text`）代替坐标点击。
- a11y 的 `element_index` **每次快照都会变**（同一个「不保存」按钮先后是 22 与 26）：
  必须在最新快照里重新解析下标，不能跨轮复用。
- 点击关闭后立刻 `list_windows()` 仍会列出已关闭窗口，等 ~1 秒再查才准。
