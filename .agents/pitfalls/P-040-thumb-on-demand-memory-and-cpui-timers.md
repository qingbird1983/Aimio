# P-040 内存优化要按「作用域」清缓存；cpui 定时唤醒只在本帧生效

## 现象

Q-158 前安装版 Aimio-MD 静止在宫格页私有提交 33.8 MB（plinth 9.0 MB）：缩略图预取整个工作区
（128 篇 AST）+ 辅助渲染缓存 TTL 续命不释放 + 转场离屏 target（3.86 MB 像素 + 独立 FontSystem）
永久驻留 + models.dev 目录启动即常驻（10,184 模型约 9 MB，解析峰值 31 MB）。

## 原因

- 缓存生命周期没有绑定「当前激活目录」：预取跨目录/跨工作区、可见卡渲染刷新 `last_used_at` 让
  TTL 永不触发、`AUX` 清空条件要求 `docs.is_empty()` 在可见卡存在时不成立。
- `gallery/snapshot.rs` 的 `SNAPSHOT_TARGET` 线程局部缓存的 `Offscreen` 只存不释放。
- cpui `ui.request_repaint_after(delay)` 是**本帧请求**（下一帧不续约即丢失）：只在 capture 帧预约
  一次 2 s 清理，会在后续动画帧把 wake 覆盖掉，静止后不会再有帧执行释放。
- 缩略淡入若用离屏 `SnapshotApp` 自己的 `ui.elapsed()`（离屏 Context 从 0 开始），转场旧画面会拍到
  骨架/透明层；快照沿用主画面 `elapsed` 才一致。
- 文件夹卡前纸原先递归 mtime 排序、`papers` 收 3 份文档；背层本来只画固定草图条，根本不需要额外文档。

## 修复/做法

- 缩略缓存只属当前宫格目录（根文档→文件夹卡前纸有序队列，骨架→后台解析→180 ms 淡入）；
  切目录/离开宫格原地 `clear_all`（文档 + 辅助缓存 + generation 取消在途）。
- 文件夹卡只取直接子项当前排序第一份 `.md`（与扫描树同源），`Card.front + Card.layers`；
  背层用卡片路径哈希 + 层序号的固定草图；删除 `folder_docs` 递归缓存。
- 模型目录进入设置→模型页才后台加载，`poll` 在非现场释放；离屏自检不读真实用户缓存。
- 离屏 target 每帧（`view_source`）在仍驻留时续约 2 s 回收，且 capture 后预约一次；`release_idle_target`
  在帧首按真实 `Instant` 闲置判定释放。
- 自检截图/`perf_gallery` 等待后台与淡入完成后再截图/测稳态帧（`shot` 对 gallery 默认等 1 s）；
  `examples/mem_probe.rs` 用独立子进程 + 私有提交做压力对照，循环比较前后半段中位数防分配器波动误判。

## 预防

- 新增缓存先定**作用域**（当前目录/当前文档/会话）与**拆掉作用域时的清理点**；预算只作兜底。
- 用 cpui 定时器做空闲释放：凡依赖「之后还会有一帧」的逻辑，要么每帧续约，要么在确认的最后一帧
  预约；单次 `request_repaint_after` 不等于持久定时器。
- 涉及帧时钟的视觉状态在离屏快照/测试里必须复用主画面时钟；`reduce_motion` 直显终态。
- 内存结论按私有提交（Private/PagefileUsage）比较，离屏 Harness 数字只作同构对照；真实窗口验收仍需
  同构建同场景与 plinth 同屏比较。
