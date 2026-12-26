# Phase-24 · Q-204-I 编辑器光标平滑游走（glide）

- 何时读：做编辑器光标/选区平滑、或继续迁移 `motion::glide` 时。
- 状态：实现完成、待所有者实机验收（2026-12-27）。
- 范围：roadmap §3.1 Q-204 余项「编辑器光标与选区手柄接 `motion::glide`」——富文本编辑页光标与源码编辑器光标接入共享 `motion::glide` 出口。

## 1 目标

编辑光标（富文本页与源码编辑器）的绘制位置接 `motion::glide`：键盘/点击改变光标目标时，光标竖条沿弹簧连续追到新位置，可打断、可反向，`reduce_motion`（`theme.motion == 0`）直达目标。IME 定位与预编辑文本光标保持即时；选区矩形不接（多行选区无单一滑动端点）。

## 2 实现

- `richtext/overlay.rs`：`caret_rect` 改为 `pub(crate) fn caret_anchor(...)`（当前逻辑下落点，仍由 `query::caret_rect` 计算）；`paint_caret` 新增 `anchor: CoreRect`（即时）与 `shown: (f32, f32)`（平滑）参数：`p.ime_caret` 用即时 anchor，绘制的光标竖条用 shown。
- `richtext/mod.rs`：画布声明前计算光标坐标——`focused` 时 `motion::glide(ui, "richtext-caret-x", anchor.x)` / `motion::glide(ui, "richtext-caret-y", anchor.y)`；失焦时 `motion::snap_glide` 对齐（重新聚焦不飞入）。
- `editor/view/paint.rs`：`width_of` 拆出 `width_with(measure, cell, text)`（同一测量口径）；新增 `pub(crate) fn caret_target(raw, caret, view, measure) -> (f32, f32)`，返回与 `Layout::caret_x` 一致的逻辑坐标；`paint_editor` 增 `caret: Option<(f32, f32)>` 参数；`paint_caret` 增 `smooth: Option<(f32, f32)>`：有平滑值用平滑坐标，preedit 非空时光标即时落在 `cx + w`、`ime_x = cx + w`；`p.ime_caret` 始终用即时 `(ime_x, cy)`。
- `editor/view/mod.rs`：`children_with_response` 闭包内、画布声明前，由 `ui.font_system().measure(face, s)` 构造与画布同口径的 measure，算 `caret_target` 后按上一帧聚焦记录选择 `motion::glide(ui, "source-caret-x"/"source-caret-y", …)` 或 `motion::snap_glide`；画布绘制传入结果。
- `app.rs` / `app_init.rs`：`source_editor.focused` 每帧开头清零、输入处理后写回（绘制期恒为 false，平滑分支不可达），新增 `editor_was_focused` 记录清零前的上一帧值供绘制期判断；`editor_response` 存的是滚动容器响应，不代表画布聚焦，不能替代。
- `ui/motion/mod.rs`：新增 `glide_tracks_the_target_and_snaps_without_motion` 单测（`Setup::motion(true)` 首帧/中间帧/settle 与默认 motion 0 直达）。
- `tests/source_editor.rs`：新增 `caret_column`（空文档全空格行中按列统计竖条像素）与 `visible_caret_x`（等待可见相位）；`source_caret_glides_between_columns_and_snaps_without_motion`：`Setup::motion(true)` 下点行号区落 0 列、按 End，16ms 步进采样断言出现中间列坐标，继续推进落到行末；默认 `Setup`（motion 0）下同样操作立即落在行末。

## 3 行为与边界

- 首次见键 `ui.spring` 即落目标（不滑入）；键位切换/按键目标瞬变后由弹簧追上，可连续改目标。
- 失焦/重新聚焦：失焦帧走 `snap_glide` 对齐当前锚点；重新聚焦后从当前光标位置出发。
- 富文本侧 `app.rich_editor.focused` 非每帧重置（由输入置位），绘制期可直接用于判断；源码侧改读 `editor_was_focused`。
- 预编辑（IME composing）文本与 `p.ime_caret` 位置保持即时，不滞后。
- 选区矩形不接 glide（`paint_selection` 保持即时）。
- 光标闪烁由坐标缓存与相位重绘控制，不改变闪烁语义。

## 4 自验（2026-12-27）

- `cargo test -p aimio-app --lib ui::motion`：11 passed（含新 glide 单测）。
- `cargo test -p aimio-app --test source_editor`：11 passed（含新 `source_caret_glides_between_columns_and_snaps_without_motion`）。
- `cargo test -p aimio-app --lib editor::` 20 passed；`--lib richtext::` 80 passed；`--lib ui::menu_system` 7 passed。
- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0。
- `cargo test --workspace --locked --offline --no-fail-fast`：107 targets，1253 passed / 0 failed / 1 ignored（`tmp\q204i-test.log`）。
- `scripts/check-size` 通过（2 项既有提醒：briefs 82>30、tmp 270>20）；`scripts/check-secrets` 通过（375 文件）。

## 5 未覆盖 / 后续

- 分段/tab/列表选中高亮：官方分段/tab 自带滑条不重复接入；剩余列表选中（侧栏文件树）与选区手柄/Q-204 余项后续批次。
- 侧滑面板组件（SideSheet）接 `motion::panel` + `slot`（无使用场景，评估后顺延）。
- 组件阶梯逐项评估（设置页原生控件 / 弹层按钮）。
- 静帧 `shot` 不适用（仅过渡帧坐标平滑，末帧外观与改前一致）；实机目测待所有者验收。
- 安装版未重建（沿用所有者暂不构建的要求）；0.1.0 未升。
