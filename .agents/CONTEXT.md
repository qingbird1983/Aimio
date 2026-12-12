# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-12（会话主题：**Q-075 复测返工——文件夹卡快照 + 泵卡死修复 + 主动全量并行抓取 + gpui-kit 0.13**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。最新发布仍为 `v0.1.3`（2026-12-09）。
- **看板**：Q-075 行已补记二轮返工（文件夹卡接快照 / 泵 generating 卡死修复 / 主动全量抓取 /
  gpui-kit 0.12→0.13）；Backlog 不变（快照生成期主窗最小化露出、LRU 总量控制）。**全部已提交**。
- **遗留手验**：Q-031（另存落盘）、Q-039（免费源限流）、v0.1.3 三项不变；新增：**暗色主题下的
  快照观感**（切主题会按 RebuildKey.dark 重新入队生成另一套键，需目测）。
- **安装包**：`dist/` 仍为 Q-075 一轮的 0.1.3 setup（本轮未重出；发布前需用最新构建重出）。

## 本轮主线（所有者复测报两点 → 返工中发现启动崩溃 → 依赖升级）

- 所有者报：① 宫格文件夹卡纸张内容还是老渲染（文本微缩）② 抓取窗口卡死不动。
- **根因三个**：文件夹卡根本没接快照（`ensure_gallery` 对 `is_dir` 直接 `None`）；泵循环退出不复位
  `generating` → 首批之后所有入队被当「正在生成」丢弃（快照全灭，`revision` 也不再动）；
  快照窗生成完永不关闭/不再对齐，主窗移位后从底下露出停在原地。
- **所有者同时定调**：快照要**后台主动全量抓取**——「不等用户点，工作区添加后马上抓，串行改并行」。
- 返工中途真机发现**启动即崩**：gpui-base 0.12 `inline_flow::hanging_len` 折行按字节切进
  中文字符 panic（#4307）——被全量抓取暴露（启动即装载所有文档），0.12 版跑到的「102 张收敛」
  实为崩溃时刻进度。升级 gpui-kit 0.13 修复（upstream 带回归测试）。

## 快照管线现状（ADR-0013 二轮形态）

- **触发**：`rescan_workspaces` 落地 → `thumb_shot::enqueue_workspace` 整树全量入队（启动 /
  添加工作区 / 保存文档都汇于此）；进目录缺失走 `enqueue(…, front=true)` 插队首。每次重扫全量
  入队是刻意设计：worker 取出时按内容哈希 `lookup` 跳过已有（真机：二次启动零重生成）。
- **并行**：`PARALLEL=3` 路渲染窗（标题 `Aimio Snapshot #N`，`busy[slot]` 与窗一一绑定）；
  worker 锁内原子「弹出队首 / 队列空则复位 busy」；PNG 编码+落盘在 background executor；
  队列清空时把全部快照窗重新对齐主窗置底（防主窗移位后遗留露出）。
- **性能**：`content_hash` 加 (mtime,len) 会话缓存（宫格每次重建全节点 lookup 不再全量重读盘）；
  真机吞吐约 1 张/秒级，10 工作区 429 张文档全部生成后收敛，全程无感（3 窗齐对主窗遮挡）。
- **编码**：快照存 **JPEG q75 + 4:2:0**（`jpeg-encoder` crate，纯 Rust；扩展名 `.jpg`）。PNG 对
  文字+背景帧压不动（429 张 51.7MB）；image 内置 JPEG 编码器固定 4:4:4 也压不动（与 PNG 相当）；
  4:2:0 后 28.6MB（**-44%**），贴卡片有 1:2 下采样，色度减半与 q75 伪影不可见（真机抽查）。
- **版本掺键**：快照文件名 `<hash>-v<N>-{l|d}.jpg` 掺 `SNAPSHOT_VERSION`（v2）。渲染管线变化时
  +1，旧文件由孤儿清理迁出、全量自然重生成——**v2 修复快照窗 base bug**（误传文档完整路径当
  相对路径基准，`base.join("docs/x.png")` 拼出死路径，本地相对图全挂、仅远程徽章幸存；ArcMD
  README 实测 logo/大截图恢复渲染）。该 bug 从 Q-075 首版就存在，当时验收样本只有远程徽章。
- **文件夹卡**：前纸贴第一份子文档的首页快照（`Card.front_snapshot`），无快照兜底文本微缩；
  直接子项无 md 的文件夹（如 `crates/`）合理留白。

## 坑与注意（新增标 ◆）

- ◆ **泵退出必须复位 busy 标志且与取队原子**：复位与 enqueue 补位要同一把锁，否则新文档
  挤进缝隙就永远没人处理（本轮主 bug 的变体还会以「部分生成后全灭」形式出现）。
- ◆ **快照窗标题不得以 "Aimio" 结尾**：`find_main_window` 靠该后缀认主窗；并行路标题带 `#N`。
- ◆ **gpui-kit 0.13 `open_window` 返回 `Task<Result<..>>`**（异步开窗，drop 即取消）：await 后
  解构；build 闭包必须 `move`（'static）；smol 原生 Task 没有 `.map`，await 后再处理 Result；
  boot.rs / examples 旧 `.expect` 模式已全部改 `spawn + await + panic`。
- ◆ **gpui-kit 0.12 折行切断多字节字符 panic**（#4307）：已升 0.13；再遇「启动即崩、
  panic 指向 gpui inline_flow」先查依赖版本。
- ◆ **本机 sccache 对部分 crate 必崩**（exit 0xfffffffe，重启 server 无效）：构建一律
  `RUSTC_WRAPPER="" cargo …`；见 "sccache … didn't exit successfully" 直接归因环境。
- ◆ **手动删单张快照不会立即补**：缺失在「入队时刻」才被发现（切目录 / rescan / 保存触发），
  属设计内——缓存缺失只退化为兜底，不值得为它常驻监听。
- 旧坑仍有效：快照窗必须设标题（EnumWindows 锚点）、img 必须 `ImageSource::from(PathBuf)`、
  PrintWindow 归 `Win32_Storage_Xps`、像素对账是验收标准（所有者明令）、gpui 1× 渲染 /
  CUA factor 0.904、渲染链禁 `entity.read(cx)`、flush 挂全局入口（P-032）、闭包 move。

## 下一步

1. v0.2.0 立项空位（「文档渲染细节补完」已并入快照方案）；发布前用最新构建重出 setup。
2. Backlog：主窗最小化暂停泵（最小化时 GetWindowRect 是 -32000，对齐会把快照窗挪出屏幕）、
   快照缓存 LRU/上限（现为 600 文件数上限 + Once 清理）。
3. 文档债：`pages.md`、README 滞后；`briefs/` 89>30（check-size 提醒项，待所有者清理）；
   `tmp/` 测量脚本留存供复用。
