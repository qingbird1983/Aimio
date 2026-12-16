# P-030 宫格转场旧画面捕获别在 press 时被重复作废

- 现象：点文件夹卡切目录时明显卡顿，逐帧基准里一次点击出现 4~5 次 `capture`（每次 ~18ms）；
  且每次进入目录卡片内容「闪一下」。
- 根因 1：`transition::poll` 在帧首 `take()` 掉 `intent`；同帧后续布局 pass / 按住帧的
  `press()` 再登记同一意图时，用 `intent.as_ref()` 比对 `same` 得到 false，把刚捕获的 `armed`
  清掉 → 每个 pass/帧重新离屏捕获。修复：`State.armed_identity` 记住已捕获的（方向+视图键+目标），
  `press` 同时比对它；`start/poll/cancel` 清理。
- 根因 2：目录导航原走 `Target::Snapshot` 双位图（旧页+新页），离屏快照与实时页在悬停/字体/滚动
  状态上有差异，动画结束切回实时页「闪一下」；且第二次离屏捕获多一截延迟。修复：目录导航改
  `Target::Live`（只旧画面淡出盖在实时新页上），打开文档保持 Live；Snapshot 路径保留给未来场景。
- 根因 3（性能）：每次 `Offscreen::new` 冷建 renderer/字形图集，首次捕获 ~18ms；改为线程内复用
  持久 `Offscreen`，并用 `Offscreen::with_fonts(document_fonts())` 保持与窗口字体一致。
- 验证：`perf_gallery -- <dir> --enter <folder>`；`gallery::transition::tests::armed_identity_survives_repeated_same_press`。
- 记录日期：2026-12-16。
