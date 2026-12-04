# P-013 自绘设置页的 GPUI 类型细节与模块拆分

## 现象（2026-12-05，Q-017）

自绘设置页首轮编译一次报 45 个错误，集中在几类"看起来对、类型不对"的地方；
随后 `check-size` 又拦下两个超 600 行的文件（668 / 631）。

## 根因

1. `Styled::w() / h() / min_h()` 收 `Length`，`f32` 不实现 `From<f32>` → 必须 `px(...)`。
2. `cx.subscribe(&entity, ...)` 的回调是 **4 参数** `|this, entity, event, cx|`，不是 3 参数；
   写反会把 `this` 推断成 `Entity<...>`（报"没有 config / mirror 字段"）。
3. `.on_click()` / `.hover()` 在 `Stateful<E>` 上，需 `use gpui_kit::StatefulInteractiveElement as _`；
   只导入 `InteractiveElement as _` 不够。
4. 返回 `impl IntoElement` 的辅助函数不能继续 `.child()` 链式调用——要返回具体 `Div`。
5. `component::Input` 没有 `.placeholder()`；别照 HTML 习惯写。
6. `base::Popover::trigger_with` 是 `FnOnce`、`content` 是 `Fn`（可多次调用），同一个捕获
   变量要 clone 两份，否则报 use of moved value。
7. `segmented<T>` 若 T 是 `SharedString`（非 `Copy`），泛型 bound 用 `Clone + PartialEq`，
   闭包内 `value.clone()`，不能 `*value`。
8. 自绘 UI 增长快：两个文件同时超 600 行硬上限。

## 修复

- 尺寸统一 `px(...)`；订阅回调补齐 4 参数；补齐 `StatefulInteractiveElement` 导入。
- 卡片返回 `Div`（去掉无必要的 `.id()`），不返回 `impl IntoElement`。
- 下拉的 `current` 在 trigger / content 各 clone 一份（`current_trigger`）。
- 拆分：`settings_values.rs`（常量 + 值转换）、`setting_dropdown` 移入 `settings_widgets.rs`；
  `settings_view.rs` 用 `pub(crate) use crate::settings_values::*;` 保持外部 import 路径不变，
  避免大范围改调用点。

## 预防

- 写 gpui 自绘控件前先看同仓库已通过的 `title_bar.rs` / `translate_group.rs`，
  照抄其 import 与闭包签名，不凭记忆。
- 新开自绘模块先估行数：超过 400 行就规划拆文件边界（控件 / 下拉 / 值转换各一份）。
- 收尾必跑 `bash scripts/check-size`；硬门禁不能靠"就多几十行"通融。
