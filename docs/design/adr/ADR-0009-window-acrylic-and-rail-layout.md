# ADR-0009：窗口层 DWM 毛玻璃、侧栏双路径动画与正文三档宽

- 状态：生效
- 日期：2026-12-05
- 关联：[docs/design/ui/visual-baseline.md](../ui/visual-baseline.md) · [phase-2-visual-redo.md](../plans/phase-2-visual-redo.md)
- 取代：早期“仅半透明底色无真模糊”及“侧栏逐帧布局宽度动画”方案
- 何时读：修改窗口背景材质、侧栏收放动画或正文宽度档位前

## 背景

侧栏需支持可配置毛玻璃与不透明度，同时展开/收起侧栏时不能触发 10 万字 `TextView::measure_all` 逐帧全文重排（实测 debug 425ms/帧、release 52ms/帧）。

## 决策

1. **窗口层毛玻璃**：走 Windows DWM Acrylic（`WindowBackgroundAppearance::Blurred`），并在 `cx.defer` 中将 `gpui-component` `Root` 表面底色覆写为透明、由主区各自铺不透明底色，使半透明侧栏真实透出桌面模糊；按 `applied_glass` 去重调用 DWM。
2. **正文宽度三档与职责分离**：采用 quiet-md 口径三档（标准 820 / 较宽 1020 / 全宽），枚举存 `aimio-config`，像素常量留在 `aimio-app/src/body_width.rs`；仅作用于单栏阅读视图，加在 `TextView` 外层 `max_w + 居中`。
3. **侧栏弹簧与双路径收放（`RailMotion`）**：宽/窄过渡改用固定 id 的 `with_spring` 避免切页重播；单栏有限宽且窗口足够宽（正文宽度恒定）时走 `Synced`（占位跟弹簧同步推进），分栏/全宽/窄窗走 `Yielding`（占位一次到位 + 浮层底色先铺满 + 行内容滑入），杜绝逐帧全文重排。

## 理由

- 实测定位 `RootPlugin::style` 是遮挡 DWM 模糊的根因；双路径策略把长文档收放帧耗从 52ms 压回 ~7ms。

## 后果

- 积极：兼顾真实毛玻璃观感与长文档 60fps 流畅度。
- 代价：升级 `gpui-kit` 时需复核 `Root` 表面样式覆写与 `TextView` 布局行为是否变化。
