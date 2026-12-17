# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**Q-154 内存占用优化通过所有者实机验收并关行**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片已所有者实机验收。
- 2026-12-17 全部关闭的任务：Q-152 / Q-153 / Q-151 / Q-150 / Q-149 / Q-148 / Q-147 / Q-146 /
  Q-145 / Q-142 / Q-154 均已所有者实机验收。
- **Q-154（已验收关行）**：所有者反馈「优化的很好，目测内存减了一半还多，卡顿基本感觉不到了。通过」。
  - 图片按显示尺寸解码（`Raster` 保原图尺寸、`ScaleTo::{Width,Edge}`、8M 像素兜底、面积均值缩放、GIF 帧缩放）；
  - 本地非 SVG 位图后台解码（`cache.rs`，并发上限 2，未就绪占位，`waker` 唤醒）；SVG/data URL 仍同步；
  - `ImageCache` 键 `(来源, max_px)`、预算 16 MiB/16 条、单张超限独占；远程图预算 16 MiB 并按目标宽度缩；
  - lightbox 本地缩小图打开时后台补解码长边 ≤2560，关闭释放；矢量缩略图/预取/TTL 未动。
  - 离屏实测：宫格 cpui 根 76→34 MB；宫格带图 66→23 MB；README 预览 71→25 MB；宫格带图首帧
    373→151 ms（与纯文本持平）。证据：[research/19](docs/design/research/19-memory-image-audit-2026-12-17.md)；
    方案：[plans/q-154](docs/design/plans/q-154-image-memory.md)；坑：[P-036](.agents/pitfalls/P-036-image-memory-is-decoded-rgba-not-vector-thumbs.md)。
  - 顺带关闭 backlog「Q-145 缩略内存缓存机制效果验证」（已移出 roadmap §3.1）。
- 最近提交：`1da810c`（Q-154 实现 + 调研/方案/CHANGELOG）+ 本轮 docs 验收记录提交。

## 下一步（新会话从这里开工）

1. **无待验收任务**；等所有者指派下一轮方向。
2. **Phase-8 剩余**（待所有者安排）：布局/页面 UI 精修、50k 性能实测、阶段报告。
3. 若后续还想压低内存：下一嫌疑是转场快照常驻的第二套 `SNAPSHOT_TARGET` Offscreen + 独立字体系统，
   以及离开宫格后 `ThumbStore.images/remote` 不立即清（当前已按显示尺寸缩小，不再是主要占用）。
4. 悬挂项不变：图片覆盖精修另行开版；Phase-1 §10 卸载式清理阻塞到安装/发布阶段。
5. 审计 18 有意保留：`==` 未配对 O(N²)；API key 明文（DPAPI 产品决策）。

## 未决问题 / 已知边界

- Q-154 已知边界（方案 §3，已登记 roadmap §3.1 待办）：远程图/data URL 后台解码；非本地/动图 lightbox
  高清补解码（远程大图下载完成后的解码仍在 UI 线程；data URL 同步解码；lightbox 高清仅本地文件路径；
  GIF lightbox 不做高清补解码）。后期针对优化。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感；阅读固定
  像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **Q-154 图片管线（改图必读）**：
  - `Raster.size` 是**原图尺寸**（排版/lightbox 适配用），`bitmap.size()` 才是存储像素；内存统计用
    `ImageContent::bytes()`。
  - `ImageCache` 键含 `max_px`（显示逻辑宽 × `ui.scale_factor()`）；窗口/DPI/列宽变化会另开条目。
  - 后台 worker 只回传 `DecodedImage`（Send，无 Rc）；SVG 解析与 Rc 包装在 UI 线程。
  - 单测渲染本地非 SVG 位图须循环 `harness.frame()` + sleep 等后台线程（`harness.settle()` 不等图片解码）。
  - 并发槽位 `MAX_CONCURRENT_DECODES=2` 在 `cache.rs`；改大前先算瞬时解码内存。
  - lightbox 高清只认本地路径 `source`（`draw_content` 第 8 参）；GIF/远程/data URL 传 None。
  - 内存排查方法（P-036）：先算 `w*h*4`；同构建同窗口状态对比（最小化会修剪工作集）；离屏探针分场景。
- **历轮坑（仍有效）**：
  - cpui 隐式 ID（P-032）：`local_mut`/滚动/canvas 按隐式 ID 存；条件兄弟元素改后续 ID，
    占位容器/浮层始终声明；换文档 `set_scroll_offset(0)`。
  - `aimio-md` 树深上限 256（折叠为 `Other` 叶子，别给折叠叶子恢复递归）。
  - 宽容枚举统一 `aimio-config/src/lenient.rs`（`lenient_enum!` / `lenient_u8`）。
  - 选区翻译 payload 快照语义（`editor_commands.rs`）；`app.rs` 600 行贴线。
  - 宫格退避 `gallery_idle_rebuilds`；缩略前缀 64 KiB；ThumbStore `MAX_DOCS=128`/12 MiB/空闲 TTL。
  - 离屏截图：`cargo run -q -p aimio-app --example shot -- --page gallery --path ... --size WxH
    --out tmp/shots/x.png --wait-ms 300`（`--wait-ms` 才会推进帧让后台图落定）。
  - 离屏快捷键：`Harness::with(offscreen(...))` 不装 keymap（P-031），走 `common::open` 或
    `harness.ctx.set_keymap(aimio_app::default_keymap())`。
  - 配置 v7；改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n`。
  - 源文件 600 行上限；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
  - 门禁：`cargo fmt --all`、`cargo clippy --workspace --all-targets -- -D warnings`、
    `cargo test --workspace --locked`（偶发 flaky 单跑/复跑）、Git Bash `scripts/check-size` /
    `scripts/check-secrets`。
  - 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行，
    推送/发布/改设置须所有者明确要求。
  - 本机启动脚本在桌面 `Start-Aimio-Dev.bat`：会 `cargo build -p aimio` 再启动；
    运行中的 `aimio-md.exe` 会锁住二进制，重启前须先关窗口与脚本窗口。
