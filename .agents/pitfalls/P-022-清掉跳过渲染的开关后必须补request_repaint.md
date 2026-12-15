# P-022 清掉「跳过真实渲染」的开关后必须补 request_repaint,否则白屏挂到下一次输入

- 场景:宫格 Snapshot 转场(`gallery/transition.rs`)——动画期间 `render_active()` 为真,
  `main_column` 跳过真实元素树渲染,主区画双位图;动画结束帧清掉 `running`。
- 现象/机制:结束帧里本帧早前 `render_active` 还为真(当时 `running` 仍是 Some),主区已被
  跳过;`render_over` 清 `running` 后在 `ui.request_repaint()` **之前** return——该帧主区既无
  宫格也无位图,露出窗口清屏色(白),且**没有任何东西调度下一帧**(帧有正常绘制、无人请求
  repaint → cpui 不再来帧)。白屏持续到下一次鼠标/键盘事件;指针恰好悬停主区时退化为一记白闪。
- 修复 / 预防:
  1. 收尾分支清状态后**必须补 `ui.request_repaint()`**,让下一帧渲染真实视图
     (`transition.rs` 的 `progress >= 1.0` 分支)。
  2. 一般化:凡「某开关为真时跳过真实渲染」的 immediate-mode 模式,**清开关的那一帧**
     就是主区空帧——清完必须请求重绘;同帧内顺序无法补救(声明顺序已过),只能下一帧。
  3. **harness 测不到这类问题**:`cpui-test` 的 `Harness::advance` 在循环 break 后无条件
     `self.now = end; self.frame()` 补一帧,等于替用户「动了一下鼠标」,白屏被掩盖。repaint
     链路 bug 只能在实机观测(所有者目测)或靠代码审查确认收尾分支的 repaint 调用存在。
- 参考:`crates/aimio-app/src/gallery/transition.rs`(发现 26/29,research/13)、
  cpui 仓库 `crates/cpui-test/src/harness.rs`(advance 语义;路径见 `local/paths.md`)。
- 发生日期:2026-12-15(审计 13 发现,同日修复)。
