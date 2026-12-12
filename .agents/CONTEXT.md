# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-12（会话主题：**Q-078 宫格缩放过场（进入宫格 / 文件夹进 / 出）**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。最新发布仍为 `v0.1.3`（2026-12-09）。
- **看板**：Q-075 / Q-076 / Q-077 完成并验收；**Q-078 完成并经所有者目测通过**
  （2026-12-12，评价「有一点感觉」，维持当前幅度；参数改动走 visual-baseline §7）。
  Backlog：快照缓存 LRU 细化按体积（现为 600 文件数上限）。
- **遗留手验**：Q-031（另存落盘）、Q-039（免费源限流）、v0.1.3 三项不变。
- **安装包**：`dist/aimio-0.1.3-setup.exe` 为 Q-075 v3 时代构建（**不含 Q-076/Q-077/Q-078**），发布前重出。

## Q-078 宫格缩放过场（本轮主线）

- **做法**：导航前抓上一帧主区快照（`Window::render_to_image` 整窗回读 → 按主区裁剪），
  过渡期把旧画面围绕锚点缩放淡出（前 36%），新宫格真实元素树只淡入（50% 全显）；
  参数与方向写进 [visual-baseline §7](../../docs/design/ui/visual-baseline.md)：
  - 进入宫格 = Switch：旧画面 0.97、主区中心；
  - 进子文件夹 = Enter：旧画面 1.12、被点卡片中心（卡片点击时把 bounds 中心传入）；
  - 返回上级 = Exit：旧画面 0.90、主区中心、圆角 18；
  - 260ms、ease-out-cubic，与侧栏/目录同节奏；快速连点按代次替换，动画结束释放位图。
- **代码落点**：`gallery_transition.rs`（Dir/between、stage、Snapshot::paint、capture、单测）；
  `gallery.rs`（main_area / begin_gallery_transition / render_gallery_body 叠层 / snapshot_layer、
  `open_gallery_*` 全带 window）；`gallery_card.rs`（文件夹点击传锚点）；调用点同步改签名
  （title_bar / sidebar / menu_actions / file_ops）。
- **坑（P-033）**：GPUI 的 `canvas` 自身**不消费 `.opacity()`**，快照层必须在外层包一个 div 承担透明度；
  `render_to_image` 回读 RGBA、`RenderImage` 要 BGRA（swap 0/2）；`paint_image(bounds=主区裁剪,
  image_bounds=缩放后目标)`。
- **降级**：抓帧失败 / 主区未知 → 不画快照层、直接切新宫格；不阻塞导航。

## 真机验证（Q-078）

- 抓帧成功（日志口径）：`area=(240,48) 1160×852`，`anchor` 为卡片中心；
- 临时把时长放大到 1.2s 截帧，确认「旧画面完整 + 新宫格淡入」的交叉过渡与旧画面淡出
  （240×312 卡片 / 空态文档两种旧画面各一组）；调回 260ms 后重新构建；
- 最终构建已拉起：`target\release\aimio.exe`（17:4x，打开 `tmp/samples`）；
- **所有者目测通过（2026-12-12）**：进入宫格 / 进文件夹 / 返回三处过场「有一点感觉」，
  先维持当前幅度；若日后要更明显的推近感，再调 `gallery_transition` 的缩放幅度或时长，
  结构不动。

## 上一轮结论（Q-077，仍有效）

- 快照渲染窗 820×984（`body_width::STANDARD`），存盘前 Lanczos3 下采样到 520×624；
  版本掺键 v4；反色暗键方案已否决（文档内嵌图片会被一起反色），暗色仍按主题分键抓取。
- 快照管线：屏外 PopUp 窗 + `render_to_image` 回读；初始 bounds 必须屏内（gpui-fast
  initial_placement 回退屏外 bounds）；`HasWindowHandle::window_handle` 显式消歧。

## 下一步

1. Q-078 已结单；v0.2.0 其余任务继续。安装包重出仍等发布轮。
2. v0.2.0 立项空位；发布前用最新构建重出 setup（现 dist 缺 Q-076/Q-077/Q-078）。
3. Backlog 不变：快照缓存按体积的 LRU；`briefs/` 89>30（所有者清理）。
