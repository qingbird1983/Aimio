# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-12（会话主题：**Q-077 快照 v4（阅读宽渲染 + 下采样存盘）；反色暗键方案评估后否决**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。最新发布仍为 `v0.1.3`（2026-12-09）。
- **看板**：Q-075/Q-076 完成并验收；Q-077 快照 v4 完成（见下）。
  Backlog：快照缓存 LRU 细化按体积（现为 600 文件数上限，每入队生效）。
- **遗留手验**：Q-031（另存落盘）、Q-039（免费源限流）、v0.1.3 三项不变。
- **安装包**：`dist/aimio-0.1.3-setup.exe` 为 Q-075 v3 时代的构建（**不含 Q-076/Q-077**，发布前重出）。

## Q-077 快照 v4（本轮主线，所有者指出「窄列换行看起来假」）

- **改动**：快照渲染窗从卡片尺寸（520×624 逻辑）改为**正常阅读宽度** 820×984
  （宽 = `body_width::STANDARD` 单源，高按卡片 5:6 配套）；存盘前 Lanczos3 下采样到
  520×624 物理（卡片 2×，`thumb_shot_store::SNAPSHOT_W/H`）。换行密度与真实阅读窗
  一致——所有者以「正常阅读窗截图 + 两种压缩方式」样本对照确认过方向。
- **体积与内容量**：内容量 +58%（984/624），下采样后体积持平（均值 ~49KB/张，
  亮暗各 87 张全部 520×624）。版本掺键 v3→v4，旧缓存孤儿清理全量重生成，v3 零残留。
- **反色暗键否决**（所有者两轮指示）：曾按「存一张反色、暗色免抓取」实现到插件链层
  （RenderEnv 主题覆盖通道贯通 HTML 标题/公式/mermaid/frontmatter），所有者指出
  文档内嵌图片会被一起反色、效果必差——**全部回退**，暗色仍按主题分键抓取（切主题
  自动重抓，v3 机制不变）。真机已验证暗色下 820 宽窗抓链正常（改配置重启触发全量暗键）。
- **代码落点**：`thumb_shot.rs`（READ_W/READ_H、save_snapshot 内 resize）、
  `thumb_shot_store.rs`（SNAPSHOT_W/H、SNAPSHOT_VERSION=4）。队列/归属校验/purge
  三道竞态闸零改动。

## 真机验证（Q-077，passed）

- 门禁：test 122 / clippy 0 / check-size / check-secrets 全绿。
- 迁移：v4 亮暗各 87 张全尺寸 520×624；v3 文件 0 残留；体积 min 9 / avg 49 / max 87 KB。
- 观感：亮色 ArcMD 宫格（logo/徽章/宽列正文）与暗色 Trove 宫格（表格/代码块/小节层级）
  贴图正常，排版结构与所有者样本（整屏缩小）一致。
- 用户配置零污染（theme 字段测试后还原 light，`config matches backup` 口径）。

## 快照管线现状（v4，ADR-0013 四轮修订已补）

- 屏外 PopUp 窗 + `render_to_image` 离屏回读（v3 遗产，未动）；渲染窗 820×984，
  初始 bounds 屏内 (100,100) + build 闭包 SetWindowPos(-20000)。
- 坑登记：初始 bounds 必须屏内（gpui-fast initial_placement 回退屏外 bounds）；
  `HasWindowHandle::window_handle(window)` 显式消歧；`WindowHandle::as_raw()`。
- 模块：`thumb_shot.rs`（队列/泵/渲染窗）+ `thumb_shot_store.rs`（命名/哈希/治理/尺寸）。

## 下一步

1. v0.2.0 立项空位；发布前用最新构建重出 setup（现 dist 缺 Q-076/Q-077）。
2. Backlog：快照缓存按体积的 LRU（现为文件数上限）；`briefs/` 89>30（所有者清理）。
3. `pages.md`、README 文档债不变。
