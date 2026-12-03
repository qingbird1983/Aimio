# P-001 · gpui-kit Windows 首次实码与真机实测的坑

- 日期：2026-12-04（Q-002 轮）
- 环境：gpui-kit 0.12（crates.io 版）/ Windows MSVC / Rust stable（1.100）/ DPI 150%

## 坑 1：release 全量编译 rustc 被杀

- 症状：`cargo build --release` 编 gpui-component 时进程消失，exit `0xfffffffe`，**无任何诊断输出**。
- 原因：全并行 opt-level=3 内存峰值过高（rustc 被系统强杀）；sccache wrapper 加剧并发内存压力。
- 解法：`RUSTC_WRAPPER= cargo build --release -j 2`。debug 版不受影响。
- 注意：管道（`| tail`）会吃掉真实 exit code，判成败要看 rustc 错误行或产物存在性。

## 坑 2：gpui-kit 的 gpui 重导出与 trait 引入

- 应用**不直接依赖 gpui**：`use gpui_kit::gpui::{...}`（kit 把 `::gpui::*` 并入根，且 `pub use crate as gpui`）。
- 方法找不到 = trait 没进作用域，高频四个：`AppContext`（`cx.new`）、`InteractiveElement`（`div().id`）、
  `Focusable`（`entity.focus_handle`）、`ActiveTheme`（`cx.theme()`）。

## 坑 3：ResizablePanel 上 `.overflow_hidden()` 裁掉拖拽手柄

- 手柄 absolute 定位在 panel 边缘（left/top: -4px），overflow_hidden 会裁掉它；
  overflow 要包在**外层普通 div** 上（gpui-kit examples/markdown 同款做法）。

## 坑 4：examples 专用依赖引发 unused dependency 警告

- cargo 1.88+ 对未被 lib 使用的 `[dependencies]` 发警告；只被 example 用的依赖挂 `[dev-dependencies]`，
  lib 真正使用后再挪回（gpui-kit/gpui-fps 现挂 loommd-app dev-deps，Q-005 挪回）。

## 坑 5：computer-use 实测 gpui 应用的手法（复用价值高）

- 绑定 `getApp({pid})` 后**先 getScreenshot 刷新帧缓存**再操作（进程重启后旧 frame id 会报错）。
- a11y 元素索引优于坐标：GPUI 应用 a11y 树可用（~31 元素），按钮可按 title 从 `elements()` 定位。
- 键入走 IME 必须**逐键 `pressKey`**（虚拟键码）；`typeText` 是直通字符不经过输入法。
  Win+Space 切输入法可生效；组字串特征是音节分隔符 `ni'ni'hao'` 带下划线。
- **IME 候选窗不在应用窗口里**：它在 TextInputHost（"Windows 输入体验"）的全屏透明层（cloaked，
  CUA 截不了）——用 PowerShell `CopyFromScreen` 全屏截图核实候选窗位置。
- CUA 拖拽（`left_click_drag`，strategy event）对 v_resizable 嵌套横 handle 实测可拖动；
  对 h_resizable 外层竖 handle 反复未触发（命中带计算 214~227 raster 全试过无效），疑合成事件
  与该 handle hitbox 的边缘 case——**勿再盲试坐标**，真机手感以所有者为准。
- 性能读数认 `gpui-fps` HUD 的 FRAME（帧耗时峰值，Window::draw 实测）；滚动停止后的
  INTERVAL/DROPS 是闲置数字，别当成滚动性能。
- **截图 id 每次 `get_window_state` 都会换新**：坐标类动作（click / scroll / drag）必须在同一 cell 内
  先取最新 state 再用它的 `screenshotId`；跨 cell 复用旧 id 会报 `unknown screenshotId`。
  `scroll` 还要求先调过 `get_window_state`，否则报 `call get_window_state before issuing coordinate input`。
- 批量滚动的写法：循环「`get_window_state`（不 emit 图）→ `scroll`」，最后 emit 一次截图读数——
  逐次 emit 会把上下文撑爆。
- 单次 `scrollY` 过大（如 50000）会被限幅；**滚到文档底部后继续注入滚动事件不会前进，且 HUD 的
  DROP 会虚高**——这是"无内容可滚"，不是渲染缺陷，别误判成卡死。
- gpui-kit `TextView` 不响应 `End` / `PageDown`（焦点不在滚动区），滚动一律用 `scroll` 注入。
