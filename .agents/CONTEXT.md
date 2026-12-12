# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-12（会话主题：**Q-075 三轮返工——快照抓窗退役，离屏渲染回读（参 rune offscreen 思路）**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。最新发布仍为 `v0.1.3`（2026-12-09）。
- **看板**：Q-075 行已补记三轮返工（离屏抓帧 / 快照窗屏外停靠 / `thumb_shot_win32` 退役），
  **所有者已验收通过**（贴图方案 / 窗口拉伸丝滑 / 内存占用均认可）；Backlog 里「主窗最小化时
  快照窗露出」随离屏方案**结构性消除**（LRU 总量控制仍留）。**全部已提交**。
- **遗留手验**：Q-031（另存落盘）、Q-039（免费源限流）、v0.1.3 三项不变；快照暗色主题观感
  （切主题按 RebuildKey.dark 生成另一套键）仍待所有者顺手目测。
- **安装包**：`dist/aimio-0.1.3-setup.exe` 已用最新构建重出（2026-12-12，含快照 v3）。

## 本轮主线（所有者：抓窗不自动退出 + 启动窗影响体验，指 rune 项目研究移植）

- 所有者报：后台抓取的窗口不自动退出；且抓取要弹窗，影响使用感。点名
  `F:\Warehouse\Github\rune`（AI 协作 UI 框架）里「不启动前台就能后台抓截图」的工具让研究移植。
- **rune 的机制**：自研 wgpu 渲染栈，headless 模式渲染到 offscreen 纹理 → GPU staging 回读
  像素 → 写 PNG，根本不创建可见窗（`crates/rune/src/tooling/`）。
- **研究结论：gpui 官方已内置同款能力**——gpui-fast Windows 后端（D3D11）的
  `Window::render_to_image()`（离屏 target + staging 回读，注释明言窗口无需可见），
  被 `test-support` feature 门控（纯编译门，运行时行为不变）。**开 feature 即用，零魔改**。
- 落地为快照管线 **v3**：抓帧 PrintWindow → `render_to_image`；快照窗 = 屏内 bounds 创建 +
  build 阶段 `SetWindowPos(-20000)` 停靠屏幕外的 `WS_EX_TOOLWINDOW` PopUp——任务栏 /
  Alt-Tab / 屏幕**三不出现**，常驻复用零打扰（「不自动退出」随之消解）；
  `thumb_shot_win32.rs`（PrintWindow / EnumWindows / HWND_BOTTOM 置底，219 行）整体删除；
  windows-sys 依赖缩到只剩停靠挪窗两项 feature。

## 快照管线现状（ADR-0013 三轮形态）

- **触发**：`rescan_workspaces` 落地 → 整树全量入队（启动 / 添加工作区 / 保存汇于此）；
  进目录缺失 `enqueue(…, front=true)` 插队首。重扫全量入队是刻意设计：worker 取出时按
  内容哈希 `lookup` 跳过已有。
- **并行**：`PARALLEL=3` 路屏外 PopUp 渲染窗（常驻复用），worker 锁内原子「弹出队首 /
  队列空则复位 busy」；编码落盘在 background executor；双帧稳定检测不变（对
  `render_to_image` 输出像素比较）。
- **坑（本轮新增 ◆）**：
  - ◆ **初始 bounds 必须屏内合法**：gpui-fast Windows fork 的 `initial_placement` 只认
    「中心点落在显示器上」的 bounds，屏外坐标回退 `default_bounds()`（窗尺寸创建即错，
    快照变 1536×1095）。正确顺序：屏内创建（SetWindowPlacement 在 WM_CREATE 内先跑）→
    build 闭包整体挪走（用户 SetWindowPos 不会被系统回拉）。
  - ◆ **`Window::window_handle()` 固有方法遮蔽 trait 同名方法**：取原生 HWND 须
    `HasWindowHandle::window_handle(window)` 显式消歧；raw-window-handle 0.6 用
    `WindowHandle::as_raw()`（`HasRawWindowHandle` 已弃用）。
  - ◆ **隐藏窗（show:false）不可行**：Win32 只给可见窗投递 WM_PAINT，paint 不跑 scene
    不更新；官方 offscreen 模式也是 show:true + 屏外/遮挡。
- **其余不变**：JPEG q75 4:2:0（`jpeg-encoder`）、版本掺键（v2→v3，孤儿清理迁移）、
  base=文档目录、文件夹卡前纸贴第一份子文档快照、内容哈希 (mtime,len) 会话缓存。

## 真机验证（本轮，全通过）

- 窗枚举：3 快照窗 `rect=(-20000,…)` + `WS_EX_TOOLWINDOW`，主窗在屏内正常坐标；
  主窗最小化（-32000）时抓取照常推进（旧方案的对齐挪窗问题结构性消失）。
- 快照尺寸 520×624 恢复（2× 超采样）；全量收敛（429 张，~28MB）；ArcMD README 快照
  logo / 徽章组 / 推荐卡 / 底部截图全渲染（离屏质量与 PrintWindow 等价）。
- 门禁：test 121 / clippy 0 / check-size（1 项既有提醒）/ check-secrets 通过。

## 下一步

1. v0.2.0 立项空位；发布前用最新构建重出 setup。
2. Backlog：快照缓存 LRU/上限细化（现为 600 文件数上限 + Once 清理）。
3. 文档债：`pages.md`、README 滞后；`briefs/` 89>30（check-size 提醒项，待所有者清理）；
   `tmp/` 测量脚本留存供复用（新增 `arcmd-v3-check.jpg` 验证样本）。
