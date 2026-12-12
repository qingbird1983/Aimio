# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-12（会话主题：**Q-075 三轮返工（离屏抓帧）+ Q-076 缓存目录治理**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。最新发布仍为 `v0.1.3`（2026-12-09）。
- **看板**：Q-075 完成并经所有者验收（亮暗两主题）；Q-076 缓存治理完成（见下）。
  Backlog：快照缓存 LRU 细化按体积（现为 600 文件数上限，每入队生效）。
- **遗留手验**：Q-031（另存落盘）、Q-039（免费源限流）、v0.1.3 三项不变。
- **安装包**：`dist/aimio-0.1.3-setup.exe` 为 Q-075 v3 时代的构建（**不含 Q-076**，发布前重出）。

## Q-076 缓存目录治理（本轮主线，所有者提出「目录乱 + 移除工作区缓存残留」）

- **布局**：`cache/` 只留四个分类子目录——`translation/`（译文缓存）、`thumbs/`（宫格快照）、
  `remote-images/`（远程图）、`models/`（models-dev.json）。启动迁移（`document::migrate_cache_layout`，
  boot 里跑一次，幂等）：根下散落的 `<16hex>.json`（旧译文缓存）搬进 translation/、
  models-dev.json 搬进 models/。真机：52 译文缓存 + 模型目录全部归位，根零散落。
- **移除工作区连带清缓存**：`remove_workspace` → `document::purge_workspace_cache(root, entries)`
  ——同步摘根（`thumb_shot::remove_root`）→ 逐文档删译文缓存（路径哈希键）+ 快照（内容哈希键，
  亮暗/版本通配，顺带出队）。磁盘用户文档不动；remote-images 无键关联由自身 LRU 管。
- **竞态三道闸**（真机逐轮复现后堵死，缺一不可）：① 同步摘根——异步重扫落地前在途 worker
  的校验拿旧集合；② purge 出队——已排队未取出的任务当场作废；③ **写盘后复查自删**——
  落盘前校验与 write_atomic 之间隔着秒级 settle + 后台 JPEG 编码，purge 落在中间会被
  原样写回。归属校验为 `!roots.is_empty() && 不在任何根下`（空集合=未扫描不判定，防启动误伤）。
- **嵌套语义**（测试踩过）：测试工作区曾放在 `F:\Warehouse\Aimio\tmp` 下——它同时属于
  Aimio 仓库工作区（根在文档库），移除子工作区后父区重扫会把文件重新入队——**语义正确**，
  非残留。真机验证必须用独立路径。
- **治理**：译文缓存 500 文件上限（迁移时 prune，mtime 最旧先删）；thumbs 上限从 Once
  改为每次入队生效（亮暗双键 429+429>600 时 Once 首轮清完就没人管——真机发生过）。
- **连带改动**：`aimio_config::write_atomic` 自动建父目录（子目录布局首次写入兜底）；
  save 测试「不可写」场景改为目标被同名目录占用（父目录不存在已合法）。

## 快照管线现状（Q-075 v3，已验收）

- 屏外 PopUp 窗（-20000 停靠、WS_EX_TOOLWINDOW、focus:false）+ `Window::render_to_image`
  离屏回读（`test-support` feature 门，运行时无差异）；PrintWindow/EnumWindows 已退役。
- 坑：初始 bounds 必须屏内（gpui-fast initial_placement 会回退屏外 bounds 的尺寸），
  build 闭包里 SetWindowPos 挪走（首帧前）；`Window::window_handle()` 固有方法遮蔽 trait
  同名，须 `HasWindowHandle::window_handle(window)` 消歧；raw-window-handle 0.6 用
  `WindowHandle::as_raw()`。
- 模块拆分：`thumb_shot.rs`（队列/泵/渲染窗，523 行）+ `thumb_shot_store.rs`（文件命名/
  内容哈希/lookup/目录治理，133 行）；thumb_shot 对外 re-export lookup/content_hash。

## 真机验证（Q-076，passed）

- 迁移：cache 根四子目录、52+1 文件全归位、幂等（二次启动无变化）。
- 移除清理：独立路径工作区（3 文档，暗键已抓）移除后快照/译文缓存零残留、+8s 不复活、
  config 干净；对照工作区（ArcMD）亮暗键完好；调试日志逐层确认 purge Ok + 无重写回。
- 门禁：test 122（含新增 purge 单测）/ clippy 0 / check-size / check-secrets 通过。
- 调试日志（q076-debug eprintln）已全部移除后再提交。

## 下一步

1. v0.2.0 立项空位；发布前用最新构建重出 setup（现 dist 缺 Q-076）。
2. Backlog：快照缓存按体积的 LRU（现为文件数上限）；`briefs/` 89>30（所有者清理）。
3. `pages.md`、README 文档债不变。
