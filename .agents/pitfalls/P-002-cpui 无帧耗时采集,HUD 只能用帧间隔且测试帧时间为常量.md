# P-002-cpui 无帧耗时采集,HUD 只能用帧间隔且测试帧时间为常量

## 现象

为 Phase-1 做性能 HUD(替代原版 `gpui-fps`)时:

- `cpui::FrameOutput` 有 `drawn / repaint / damaged / wake`,但**没有任何耗时字段**,
  拿不到一帧里 UI 构建或绘制花了多久。
- `cpui-test` 的 `Harness::advance` 只在 `repaint || wake` 时推进时钟,且 `frame()` 用
  `self.now`(两次帧之间不变)。截图/测试里的帧间隔恒为 0ms。
- 若用「帧到帧间隔」当帧耗并照单全收,空闲窗口(几秒不重绘)会被记成数秒的「一帧」,
  读数彻底失真。

## 根因

cpui 是 CPU 渲染的 immediate-mode 框架,帧调度以「有变化才画」为原则;它没有 gpui 的
`FrameTimingCollector` 这类探针。测试 harness 的时钟由测试显式推进,不模拟真实 vsync。

## 修复

`crates/aimio-app/src/hud.rs`:

- 以 `ui.input().time` 的帧间隔近似帧耗;`ms <= 0` 或 `ms > 100ms` 的间隔不计入样本
  (0 = 同一时刻重绘;>100ms = 空闲或长间断)。
- 关闭 HUD 时清空样本与上一帧时间,重新打开从零采样。
- 不启动定时重绘线程:HUD 只在窗口本身重绘时更新,避免把 HUD 自身算进测量。
- 截图自检:`shot --page <page>+fps` 走 `hud.demo()` 灌一段固定样本(`boot::offscreen`),
  否则测试里永远显示 `--`。

## 预防

- 在 cpui 上做任何性能/流畅度读数前,先确认数据源是「真实帧间隔」还是「绘制耗时」;
  两者不等价,不能混着写进结论。
- 布局截图只能证明「渲染成了」,不能证明「读数正确」;读数逻辑用单测锁
  (`hud::tests::only_active_frames_become_samples` / `stats_report_mean_p95_and_drop_rate`)。
- 需要真正的帧耗分布时,得先给 cpui 上游加接口(或在窗口层自测),不要在应用层硬猜。
