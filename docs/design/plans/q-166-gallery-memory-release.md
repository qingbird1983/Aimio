# 方案：Q-166 宫格内存归还与峰值收敛

- 状态：已验收（2026-12-21 所有者实机验证通过：回主页内存降到初开软件状态）
- 日期：2026-12-21
- 关联：[Q-158 缩略图按需加载](q-158-gallery-thumb-on-demand.md) · [research/19 内存排查](../research/19-memory-image-audit-2026-12-17.md) · [AIMIO-MD-SNAPSHOT](../../../third_party/cpui/AIMIO-MD-SNAPSHOT.md)
- 何时读：改 `ThumbStore` 预算/缓存、离开宫格后的释放逻辑，或升级 `third_party/cpui` 快照前

## 1. 背景（2026-12-21 实测）

所有者实机观察：宫格加载缩略图后进程内存升至约 30 MB，回主页后不回落。离屏 Harness 用真实工作区
（仓库根目录）复测：

| 阶段 | private commit | 活跃堆 | 工作集 |
|---|---:|---:|---:|
| 单独主页基线 | 7.6 MB | 5.7 MB | 16.7 MB |
| 宫格缩略图加载完 | 23.7 MB | 15.5 MB | 34.6 MB |
| 回主页 3s 后 | 19.7 MB | 11.0 MB | 31.2 MB |
| 3s 后再清 cpui 字体形状缓存 | 13.0 MB | 6.7 MB | 23.8 MB |

结论：无泄漏（10 次进出循环增长 0.4 MB，`mem_probe cycle` PASS）。回不来的是：

1. **Windows 堆/工作集保留**：缩略缓存已清（`ThumbStore::clear_all`，docs=0），释放的页仍留在进程工作集/堆段，任务管理器“内存”不回落；
2. **cpui 主 `FontSystem` 形状/行/词缓存**：缩略图塑造的行常驻两代缓存，实测约 4.2 MB，应用层无公开清理入口；
3. **转场离屏 target**：`SNAPSHOT_TARGET` 保留 2s（Q-158，约 4 MB），自行释放；
4. **峰值偏高**：`ThumbDoc` 同时保留 `aimio_md::Document` 与 `RichDoc`（重复源码 + AST）；缩略缓存预算估算只按 `source.len()*3`，实测严重低估（9 篇文档估算 301 KB、实际活跃堆约 4~5 MB），大目录按 12 MB 预算实际可放大到数十 MB。

## 2. 改动（A+C，所有者 2026-12-21 批准；不改 `third_party/cpui`）

### A. 缩略缓存去重复与预算校准（app）

- `ThumbDoc` 不再保留 `aimio_md::Document`：导入 `RichDoc` 后即丢弃原 AST/源码副本，只保留 `RichDoc` + `LayoutCache`（+ 估算用 `source_len`）。
- 统一估算系数 `DOC_ESTIMATE_FACTOR = 8`：`bytes = source_len * 8 + DOC_FIXED_BYTES`；`dir_tasks` 的最坏估算同步改为 `PREFIX_BYTES * 8 + DOC_FIXED_BYTES`（两处同口径，避免“任务估算 ≤ 预算、落库超预算反复淘汰重排”）。`MAX_BYTES` 12 MiB 不变，单目录最多约 23 篇大文档；小文档目录不受影响。
- 空文档仍按失败条目缓存（`None`），渲染行为不变。

### C. 离开宫格后的工作集回收（app，新增 `gallery/memory.rs`）

- 帧首检测“上一帧在宫格、本帧不在宫格”，进入离开后的空闲计时；重新进入宫格取消；非 Windows 空实现。
- 离开宫格 2.5s 后触发一次 Windows 工作集回收（`SetProcessWorkingSetSize(GetCurrentProcess(), -1, -1)`），不重复。
- 不清理 cpui 主字体系统缓存（B 不做：不改 `third_party/cpui`）；不改变缩略图/转场/文档显示行为。

## 3. 测试与自验

- app 单测：`gallery::thumb::state_tests` 覆盖预算估算与去 `Document` 后渲染；`gallery::memory` 覆盖离开宫格 2.5s 后触发一次工作集回收、不重复、回宫格取消。
- 内存复测：`mem_probe` 同目录往返（含空闲 3s）前后对比 private/ws，对照基线。
- 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`、`scripts/check-size`、`scripts/check-secrets`。

## 4. 边界与已知取舍

- C 的 `SetProcessWorkingSetSize` 只回收工作集，不降低 private commit；重新进入宫格可能有短暂软缺页（毫秒级）。
- cpui 主字体系统形状缓存（实测约 4.2 MB）仍常驻（B 不做，不改 `third_party/cpui`）。
- 缩略图目录超过预算的卡片仍停在骨架（沿用 Q-158 已知边界：后续滚动按需再排记 backlog）；校准后触发更早。

## 5. 实测证据（2026-12-21，release 离屏 Harness，仓库根目录）

- A（同目录宫格加载完）：private commit 23.5 → 22.3 MB，活跃堆约 −1 MB（9 篇文档；`ThumbDoc` 不再留 `Document`）。
- C（宫格 → 侧栏主页，pump 帧时钟）：回主页 200ms 工作集 35.25 MB → 2.6s 后 2.56 MB、3.6s 仍 2.64 MB；private commit 20.49 MB 不变；单独主页基线 ws 16.73 MB / private 7.68 MB。
- `mem_probe cycle` 10 次进出增长 0.39 MB（限值 2.5 MB，PASS）。
- 单测：`gallery::memory` 2 条、`gallery::thumb` 15 条；全仓 `cargo test --workspace --locked --offline` 全绿（app lib 332）。
