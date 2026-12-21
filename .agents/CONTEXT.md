# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Q-167 宫格布局过渡整体提速一倍（k=1200/c=60）+ Q-168 窗口控制悬停滞后修复** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4 已完成，M4d 已由所有者实机验收通过并已构建安装版（2026-12-21）。
- **Q-166 ✅ 2026-12-21 所有者实机验收通过（回主页内存降到初开软件状态）**：
  - 结论：回主页内存不降不是泄漏（重复进出无累积，`mem_probe cycle` growth 0.4 MB）；是 Windows 堆/工作集保留 + cpui 主字体系统形状缓存（约 4.2 MB 常驻，B 不做）+ 转场离屏 target 2 s 保留 + 缩略峰值估算偏低。
  - A（已实现）：`ThumbDoc` 导入 `RichDoc` 后丢弃 `aimio_md::Document`；`DOC_ESTIMATE_FACTOR=8` 统一任务/落库估算（`estimate_doc_bytes`），`MAX_BYTES` 仍 12 MiB，单目录大文档上限约 23 篇。
  - C（已实现）：新增 `crates/aimio-app/src/gallery/memory.rs`（`App.gallery_memory`），离开宫格（含回主页/资料库概览）2.5 s 后调用一次 Windows `SetProcessWorkingSetSize(-1,-1)`；重进宫格取消；非 Windows 空实现。
  - B（不做）：所有者明确不改 `third_party/cpui`；主字体系统形状缓存清理不实现。
  - 实测（release 离屏 Harness，仓库根目录）：A 宫格加载 private 23.5→22.3 MB；C 回主页 200 ms 工作集 35.25 MB→2.6 s 后 2.56 MB（private 20.49 MB 不变）；单独主页基线 ws 16.73 / private 7.68 MB。
  - 测试：`gallery::memory` 2 条、`gallery::thumb::state::tests::cached_entry_uses_calibrated_byte_estimate`；全仓测试/clippy/fmt 全绿（app lib 332）。
  - 验收后已重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,006,683 B，0.1.0 未升）。
  - 文档：新增 [Q-166 方案](../../docs/design/plans/q-166-gallery-memory-release.md)；同步 roadmap、CHANGELOG、`architecture/02-app-modules`、app `README.md`/`AGENTS.md`。
- **Q-167 进行中（2026-12-21，实现完成，待所有者实机确认手感）**：
  - `ui/motion/layout.rs::LayoutSpec` 当前 `k=1200`、`c=60`、滞后带 24px：先 `c 40→30`，再按所有者要求整体提速一倍（k 是弹簧刚度，时间尺度 ∝ 1/√k，快一倍需 k×4；c 随 √k 同倍放大保持 ζ≈0.866）。同步 `gallery/layout.rs` 注释、`examples/motion_lab.rs` 默认值/滑杆范围、`architecture/03-motion-library.md`；单测 `default_spec_matches_owner_tuned_values` 改 1200/60。
- **Q-168 进行中（2026-12-21，AI 自测通过，待所有者实机验收）**：
  - 根因：cpui 普通容器（row/column）hot 变化不会自动再画一帧；自绘控件用 `ui.local` 缓存 hovered 后本帧仍画旧值，指针停到相邻按钮时停在旧高亮（窗口按钮最明显）。
  - 修复：新增 `ui/components.rs::{hover_shown, hover_commit}`（提交变化时 `ui.request_repaint()` 补一帧），替换窗口控制、面包屑段、宫格悬停按钮、lightbox 按钮、设置下拉行、provider 选择行；回归 `tests/window_controls.rs::window_control_hover_follows_pointer`（最小→最大→关闭只亮目标）。
- **Q-169 进行中（2026-12-21，AI 自测通过，待所有者实机验收）**：
  - 根因与 k/c 无关：`md_base::LayoutCache` 块缓存按精确宽度作键（每文档 4096 条）、本地图片按 `(url,max_px)` 无上限；缩略图宽度随窗口/弹簧连续变化，每次拖宽拖窄都积累旧宽度条目，直到离开宫格清缩略缓存才释放。
  - 修复：`LayoutCache` 记录 `last_width`，宽度变化（及缩放因子变化）时 `reset_layout_caches()` 清核心块、`MathCache`/`MermaidCache`、本地 `images`（远端图保留）；单测 `md_base::cache::tests::width_change_drops_layout_caches_instead_of_accumulating`。
  - 实测（临时全局分配器探针，已删）：纯文本 6 篇反复拖宽活跃堆 58.18 MB → 2.86 MB；仓库根目录（含图）峰值 871 MB → 17.8 MB，5 轮稳定在 12.24 MB。

## 下一步（按优先级，注明阻塞项）

1. **Q-167 / Q-168 / Q-169 所有者实机确认**：Q-167 看卡片缩放过渡速度（当前 k=1200 / c=60，较原 300/30 快约 2 倍）；Q-168 看窗口控制悬停是否跟随指针；Q-169 看宫格页反复拉宽拉窄内存是否稳定（应不再随缩放累积，离开宫格仍由 `gallery/memory.rs` 回收工作集）。确认后更新 roadmap、构建安装版。
2. **backlog 按所有者排期恢复**：属性块编辑重设计（基于基座 `Scene` 命中 + `query` + `RichDoc` 事务）；公式/图表细化；显示 Markdown 标记（`ModelMap::Synthetic`）；查找替换、链接面板、右键菜单、斜杠命令、选区工具栏、表格横滚、悬停按钮、图片 lightbox 等。
2. **其它后端域**：按 [03 清单](../../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 与 ADR-0016 排期 P1 `aimio-workspace`、P2 `aimio-editor`、P3/P4。
3. **既有顺延**：迁移期门面 crate `crates/aimio-md`/`crates/aimio-richtext` 退役；设置页返回入口宽度、远程图/data URL 后台解码；缩略图超出预算目录滚动按需重排（Q-158 边界）。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一；严禁编辑器再自造渲染/排版/绘制/场景/几何。
- 第一轮可编辑范围：基础文本（段落/标题/列表项/引用正文，callout 内只读）+ MathBlock/Mermaid 源码框；属性块只读。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset` 不读 `parse` AST；app 零纯逻辑（ADR-0015/0016）。
- 不改 `third_party/cpui`（Q-166 再次确认）、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- 内存口径：Q-166 C 只回收工作集（任务管理器“内存”），不降低 private commit；返回宫格可能有毫秒级软缺页。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-secrets`。
- 守卫：app 源码禁止 `aimio_markdown::edit`/`EditLayout`/`DisplayBlock`/`EditEnv`/`edit::scene`/`edit::geometry`、旧自造排版符号、已删 `richtext/` 模块文件；核心 `src/edit/` 不得恢复、`typeset/source_box.rs` 不得恢复 Image/HTML/frontmatter 源码框；`richtext` 必须经 `md_base::scene`/`paint_ops`/`paint_media`/`query`。
- 测试基线：app lib 332（含 `gallery::memory` 2 + `gallery::thumb` 15）+ `structure_guard` 5；核心 lib 47 + `dependency_guard` 6 + `m4_edit_display` 4 + `m3_image_pipeline` 6 + `scene_query_flow` 3 + `semantic_normalize` 22 + `typeset_flow` 3 + 其余；全仓 `cargo test --workspace` 全绿。
- `gallery/thumb/state.rs` 预算估算与落库计费必须同用 `estimate_doc_bytes`，否则任务估算 ≤ 预算但实际超预算会反复淘汰重排。
- `gallery/memory.rs` 的计时用帧时钟 `ui.elapsed()` + `request_repaint_after`；`#[cfg(test)] trims` 计数绕过 OS 调用，集成测试会走真实 OS 回收但无断言依赖。
- 离屏截图：`--page wysiwyg` 自动解锁编辑页（大文档加 `--wait-ms 2500`），`--page preview` 对照；本地 `tmp/shots/` 不入库。
- PowerShell 5 无 `Set-Content -NoNewline`；中文文档改动用 edit/write 工具；`docs/architecture/02-app-modules.md` 为全量架构盘点，改区域职责须同步。
- 收尾后自测合格可主动 commit（英文 message、不推送）；安装版须所有者验收合格后主动执行。
