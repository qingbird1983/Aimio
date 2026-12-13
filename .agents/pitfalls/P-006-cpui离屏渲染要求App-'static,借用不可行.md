# P-006 · cpui 离屏渲染要求 App: 'static,窗口内借 App 做快照不可行

- 发现:2026-12-13(Q-088,转场快照)
- 环境:`cpui::Context::frame<A: App>`(`pub trait App: 'static`)+ 想在 `App::ui` 帧内借
  `&mut self` 渲染离屏快照

## 坑

转场要「导航前主区的位图」。第一反应是实现一个 `SnapshotApp { app: &mut App }` 包住真实
App 状态、在帧内用独立 `Context + Offscreen` 渲染——`App: 'static` 卡死:借用型包装结构
不满足 trait 约束,编译报 `lifetime bound not satisfied`。drag_out 的 Chip 之所以可行,
是因为它**自持数据**(一个 label 字符串),根本不借 App。

## 修法:窄状态克隆(零补丁、无 unsafe)

快照需要什么就克隆什么:宫格页的渲染只依赖 `cards`(Vec<Card>)+ 网格体宽——
帧首(`&mut App` 独占)把卡片克隆进全局 `Mutex<Option<SnapshotState>>` 槽,
零字段的一次性 `'static` App 在离屏帧里从槽里取出来,调**同一条渲染管线**
(`gallery::render_grid`)画进 Offscreen。要点:

1. 把网格渲染抽成对窄状态的纯函数(真实页与快照共用,视觉保真);
2. 全局槽**不跨帧持锁**:帧首写入、离屏帧内 take;
3. Offscreen 的 clear 色固定白,暗色主题在 SnapshotApp::ui 顶层铺 `theme.background`。

## 适用边界

窄状态克隆只覆盖「渲染函数可对数据子集重跑」的页面(宫格 ✓)。整窗快照(含文档视图/
侧栏)在当前 cpui API 下做不了;若将来需要,出路是给 cpui 打补丁加借用闭包版
`frame_with`(第 6 个补丁,research/02 §5 流程)。
