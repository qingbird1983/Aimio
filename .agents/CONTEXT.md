# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-158 模型目录懒加载 + 宫格缩略图按目录按需加载**——实施完成，AI 自检 passed，待所有者实机验收）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9 已验收；Phase-8 核心切片已验收；Q-155~Q-157 已验收。
- **Q-158 模型目录懒加载 + 宫格缩略图按目录按需加载（2026-12-18 实施完成，待所有者实机验收）**：
  - 模型目录：`App::new` 不再读 `models-dev.json`（原常驻约 9 MB / 解析峰值约 31 MB）；`render_models`
    触发 `ensure_catalog_loaded` 后台读本地缓存（复用 `Slot::Catalog` 通道）；`settings_probe::poll` 在非
    「设置→模型」时释放（`catalog_loaded` 复位）；`boot::offscreen` 将目录视为已处理=空，不读真实缓存。
  - 缩略图：`ThumbStore` 绑定当前宫格目录（仅资料库内容层 + 宫格视图）；任务顺序 = 根文档（当前排序）→
    文件夹卡前纸（直接子项当前排序第一份 `.md`）；单篇 64 KiB 前缀、≤128 篇/12 MiB 预算；不再同步解析，
    未就绪画固定骨架（`thumb/skeleton.rs`），就绪 180ms 交叉淡入（`ui.elapsed` 帧时钟；快照沿用主画面
    时钟；`reduce_motion` 直接显示）；切目录/离开宫格 `clear_all`（文档 + CodeSession/Math/Mermaid/Remote/
    ImageCache，generation 取消在途）；删 TTL 续命/递归工作区预取。
  - 文件夹卡：`Card.front: Option<FolderDoc>` + `Card.layers`（直接 .md 数 ≤3）；背层白卡/假横线草图为纯
    装饰（种子 = 卡片路径哈希 + 层序号）；删 `folder_docs_from_walk`/`collect_folder_docs`/`app.folder_docs`。
  - 转场离屏 target：`SNAPSHOT_TARGET` 记最后使用时刻；`view_source` 帧首按真实时间 ≥2 s 释放，每帧
    `schedule_release_if_retained` 续约 `request_repaint_after`（cpui 定时唤醒仅本帧生效）；连续导航复用。
  - 工具/自检：`examples/mem_probe.rs`（独立子进程测私有提交/工作集）、`shot` 宫格页默认等 1000ms、
    `perf_gallery` 先等后台与淡入完成再测稳态。
  - 验证：`cargo xtask selfcheck --shots --perf` 全通过（fmt/clippy/check/test/check-size/check-secrets；
    长文 p95 1.7 ms；宫格 steady p50 11.3 / p95 12.5 / max 12.7 ms < 16.7；9 页离屏图 + Aimio-MD 宫格
    截图目测真实缩略图/文件夹前纸正常）。新增/改写测试见方案 §6。
  - 内存压力（release `mem_probe -- --all <Aimio-MD 工作区>`）：empty 6.93 MB；Aimio-MD 根
    宫格 14.89 MB（+7.96；优化前同款离屏对照 36.0–36.8 → 约 −21 MB）；cycle（40+40 文档 × 10 次进出）
    前/后半中位 growth 0.66 MB（限值 2.5，PASS），离开宫格后 17.44 MB。离屏绝对值≠安装版，真实窗口
    与 plinth 对照待所有者验收。
  - 文档：方案 [plans/q-158-gallery-thumb-on-demand.md](docs/design/plans/q-158-gallery-thumb-on-demand.md)
    §6；`gallery-cards.md` §3.1/§3.3、`q-145` 已标注被取代、architecture/02、roadmap 看板/决策日志、
    CHANGELOG、pitfalls P-040。

## 下一步（新会话从这里开工）

1. **待所有者实机验收 Q-158**：安装版/开发版实机对照（静止宫格私有提交 vs plinth；进目录骨架→根文档先→
   文件夹卡后淡入；切目录/离开宫格清空重载；进设置→模型页首次后台加载目录、离开回落）。验收合格后按
   规则主动构建安装版（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
   `dist\aimio-md-0.1.0-setup.exe`；0.1.0 默认不升，升版须所有者通知）。本轮**未**构建安装版。
2. 悬挂项（延续）：Phase-8 布局视觉精修/50k 性能实测/阶段报告；图片覆盖精修另行开版；权限门禁/只读模式
   延后至知识库阶段；多格式查看与显示格式弹窗分类列表；Q-098 CI/更新通道。
3. 本轮新边界/可顺延：超大目录超过 128 篇/12 MiB 预算的卡片停在骨架（滚动按需再排可记 backlog）；
   文件夹卡不再显示子目录前纸（按所有者口径只取直接子项第一份）；首次进目录/切目录有明显骨架淡入
   （如所有者要更短/更快可调 180ms 或减少错峰）。

## 未决问题 / 已知边界

- Q-158 验收注意：`cargo test --workspace --locked` 首轮并行时既有 `layout::translation_refills_translated_text`
  因 5s 等待超时失败 1 次；单跑与随后 `selfcheck` 全量通过（既有并行竞态，非本轮引入，待后续查）。
- 离屏 `boot::offscreen` 将模型目录视为空且不加载（测试稳定）；真实模型目录懒加载行为由
  `settings_probe::poll` 单测覆盖，首次进入模型页后台读、离开释放。
- 既有：Q-156 formats 为空空树提示；外部单文档不进资料库；安装器需 UAC；cpui `ui.image` 转场首帧、
  目录停靠需窗宽 ≥1660、滚轮手感；审计 18 保留项（`==` O(N²)、API key 明文）。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **Q-158 改缩略/宫格前必读**：
  - 缩略缓存只属当前宫格目录；`prefetch::poll` 负责绑定/清空/有序任务（根文档→文件夹卡前纸）；`ThumbStore::render`
    只读缓存/画骨架或淡入，**禁止在 render 里同步解析**；切目录/离开宫格清空并 `generation` 取消在途。
  - 文件夹卡前纸 = 扫描树直接子项里当前排序第一份 `.md`（`GalleryEntry.front/layers`），不递归不读盘；
    背层用固定草图种子（卡片路径哈希+层序号），不依赖文档；`GalleryEntry::from` 是唯一派生点。
  - `ThumbLayer { state, params, now, animate }`：`now` 用主画面帧时钟（真实页 `ui.elapsed`，快照沿用
    `SnapshotState.now`）；`reduce_motion` 直接 progress=1；骨架/真实层始终成对声明保持节点数稳定。
  - cpui `request_repaint_after` 仅本帧生效：空闲释放/定时器需每帧续约（`snapshot::schedule_release_if_retained`）。
  - 自检/截图等待：`shot` gallery 页默认 `wait_ms=1000`；`perf_gallery` 先真实等待 600ms 再测稳态；
    `mem_probe` 子进程用私有提交比较，别在单进程里跨场景比。
- 模型目录：`App.catalog_loaded` 区分未加载/空；`settings_probe::poll` 非 Models 分区释放；offscreen 视为已处理=空；
  不要在 `App::new` 加回读缓存。
- **Phase-9（改源码编辑器必读）**：`Tab` 需 `ui.take_key(Key::Tab)`；`Escape` 走 `ui.clear_focus()`；滚动容器
  `rect()` 为 0（用 `scroll_metrics`/`available_width`）；文本真源 `App.editor` 走 `editor_replace`/`editor_external_change`；
  体量：`app.rs` 595/600、`architecture/02` 300/300（加行先压）、`model.rs` ~598、`thumb/state.rs` 366 已重写。
- **Q-156**：读侧栏/宫格前先 `workspace::filter::ensure_visible(app)`；失效事件 `scan_epoch`/`keep_new_dir`/当前目录；
  `formats` 空 → 空树提示。
- **Q-157**：顶栏左上固定动作只允许侧栏开关；添加文件夹只在资料库行尾 `+` 与 Ctrl+Shift+O。
- **Q-155/Q-154**：外部单文件只走 `boot::apply_startup` 文件分支与 `single_instance`；图片 `Raster.size` 原图、
  `ImageCache` 键含 `max_px`、lightbox 高清只认本地路径。
- cpui 隐式 ID（P-032）——条件兄弟元素改后续 ID，占位容器/浮层始终声明；`aimio-md` 树深 256；宽容枚举
  `aimio-config/src/lenient.rs`；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
- 门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked`、
  Git Bash `...\Git\bin\bash.exe` 跑 `scripts/check-size` / `check-secrets`、`cargo xtask selfcheck [--perf] [--shots]`。
- 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行；推送/发布/改设置
  须所有者明确要求。桌面 `Start-Aimio-Dev.bat`（先 cargo build；运行中 exe 锁二进制，重启前先关窗口）。
