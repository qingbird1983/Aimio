# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-17（会话主题：**Q-154 内存占用排查与图片按显示尺寸解码实施（待所有者实机验收）**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片已所有者实机验收。
- 2026-12-17 上轮已验收：Q-152 / Q-145 / Q-142 / Q-153 全部通过并关行；上上轮末提交 `fafa0fa`
  （docs 验收记录），本轮 Q-154 见同批提交。
- **本轮 Q-154（进行中，AI 自测通过，待所有者实机验收）**：内存排查结论 = 130 MB 主因不是矢量缩略图
  （纯文本宫格只 +2.4 MB），而是图片按原始分辨率解码成 RGBA 常驻且 App/ThumbStore 各一份
  （cpui README 两张 2080×3000 PNG = 49.9 MB/份 × 2 ≈100 MB）；本地图片还在 UI 线程同步解码
  （宫格带图首帧比纯文本多 +223 ms）。对照 plinth：按显示尺寸渲染、只留可见图、有界 recent（文本行卡片）；
  Winc 同系按目标尺寸渲染、无宫格。
- 已实施：
  - `Raster { bitmap, size(原图尺寸) }`；`decode` 新增 `ScaleTo::{Width,Edge}`、8M 像素兜底、
    面积均值缩放、GIF 帧按同比例缩；`DecodedImage`（Send，不含 Rc）跨线程回传，UI 线程包 Rc。
  - `preview/md_image/cache.rs`（新）：`ImageCache` 键 `(来源, max_px)`、Pending/Ready 状态机、
    本地非 SVG 后台线程解码（并发上限 2）+ `waker` 唤醒、预算 16 MiB/16 条、单张超限独占一条；
    `clear_for` 保留。`render_*` 未就绪显示 `preview-image-loading` 占位；SVG / data URL 仍同步。
  - 远程图预算 64→16 MiB、按目标宽度缩；lightbox `Item` 增本地 `source`，缩小图打开时后台补解码
    长边 ≤2560，关闭释放；GIF/SVG/远程/data URL 不做高清补解码（已知边界见方案 §3）。
  - 宫格矢量缩略图、预取、TTL、布局过渡未动。
- 实测（离屏同进程探针，之后已删除 `examples/mem_probe.rs`）：宫格 cpui 根 76→34 MB；宫格带图
  66→23 MB；README 预览 71→25 MB；宫格带图首帧 373→151 ms（与纯文本持平）。证据与对照见
  [research/19](docs/design/research/19-memory-image-audit-2026-12-17.md) / [Q-154 方案](docs/design/plans/q-154-image-memory.md)。

## 本轮完成了什么（3~5 条）

- 排查判定（含现场三进程数据，纠正最小化状态偏差）+ 写入 research/19、roadmap Q-154 行、CHANGELOG。
- 实现 Q-154 图片按显示尺寸解码 / 后台解码 / 缓存收敛 / lightbox 高清按需，新增 `cache.rs`。
- 测试：解码缩放/像素封顶/GIF 缩放、缓存 LRU/预算独占/分键/clear_for/Pending 轮询；
  `cargo test --workspace`、`clippy -D warnings`、`fmt --check`、`check-size`、`check-secrets` 全通过。
- 离屏 `shot` 目测 README 预览与 cpui 宫格（gitignore 的 `tmp/shots/` 已清理）。
- 沉淀 [P-036](.agents/pitfalls/P-036-image-memory-is-decoded-rgba-not-vector-thumbs.md)。

## 下一步（新会话从这里开工）

1. **等所有者实机验收 Q-154**：用同一工作区看任务管理器内存（应显著回落，宫格/预览不再卡一下）；
   试 README.zh-CN.md 宫格缩略图、打开文档图片、lightbox 1x/3x 缩放与关闭。通过后把 roadmap Q-154 行
   移到「已完成/已验收」、CHANGELOG 状态词更新，并考虑把 backlog「Q-145 缩略内存缓存机制效果验证」
   顺手结掉（本轮已完成同类实测，需所有者点头）。
2. 若验收发现残留内存偏高：下一嫌疑是 `SNAPSHOT_TARGET` 常驻的第二套 `Offscreen` + 独立字体系统
   （转场后保留）和 `ThumbStore` 在离开宫格后不立即清 `images/remote`；按需做共享 FontSystem 或离宫清缓存。
3. Phase-8 剩余（待所有者安排）：布局/页面 UI 精修、50k 性能实测、阶段报告。
4. 悬挂项不变：图片覆盖精修另行开版；Phase-1 §10 卸载式清理阻塞到安装/发布阶段。
5. 审计 18 有意保留：`==` 未配对 O(N²)；API key 明文（DPAPI 产品决策）。

## 未决问题

- Q-154 待实机验收；远程大图下载完成后的解码仍在 UI 线程（已知边界，见方案 §3）。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感；阅读固定
  像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **Q-154 新坑（图片管线）**：
  - `Raster.size` 是**原图尺寸**（排版/lightbox 适配用），存储像素可能已缩小；不要拿 `bitmap.size()`
    当布局尺寸；新的内存统计用 `ImageContent::bytes()`。
  - `ImageCache` 键含 `max_px`（显示逻辑宽 × `ui.scale_factor()`）；改显示宽度/DPI 会另开条目。
  - 后台解码 worker 只能回传 `DecodedImage`（Send，无 Rc）；SVG 解析/包装 Rc 在 UI 线程。
  - 单测若渲染本地非 SVG 位图，须像 `gif.rs` 那样循环 `harness.frame()` + sleep 等后台线程落定；
    `harness.settle()` 不会等后台图片解码。
  - 并发上限 2 在 `cache.rs` 静态槽位；改大前先算一屏大图瞬时解码内存。
  - lightbox 高清只认本地路径 `source`（`draw_content` 第 8 参）；GIF/远程/data URL 传 None。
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
