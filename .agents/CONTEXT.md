# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Q-170 cpui 0.4.3 升级（自测通过，待实机验收）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4 已完成，M4d 已由所有者实机验收通过。
- **Q-166 ~ Q-169 均 ✅ 2026-12-21 所有者实机验收通过**：
  - **Q-166 宫格内存归还与峰值收敛**：`ThumbDoc` 导入 `RichDoc` 后丢弃 `aimio_md::Document`；`DOC_ESTIMATE_FACTOR=8` 统一任务/落库估算（`estimate_doc_bytes`）；新增 `gallery/memory.rs` 离开宫格 2.5s 后一次性 `SetProcessWorkingSetSize(-1,-1)`（重进宫格取消、非 Windows 空实现）。B（清 cpui 字体缓存）不做。方案 [q-166-gallery-memory-release](../../docs/design/plans/q-166-gallery-memory-release.md)。
  - **Q-167 布局过渡提速**：`ui/motion/layout.rs::LayoutSpec` 由 `k=300/c=40` 调为 `k=1200/c=60`（k 是弹簧刚度、时间尺度 ∝ 1/√k；快一倍 k×4、c×2 保持阻尼比 0.866）；滞后带 24px 不变。同步 `gallery/layout.rs` 注释、`examples/motion_lab.rs` 默认值/滑杆范围、`architecture/03-motion-library.md`。
  - **Q-168 悬停滞后修复**：cpui 普通 row/column 的 hot 变化不会自动再画一帧；新增 `ui/components.rs::{hover_shown, hover_commit}`（变化时 `ui.request_repaint()` 补帧），替换窗口控制、面包屑段、宫格悬停按钮、lightbox、设置下拉行、provider 选择行；回归 `tests/window_controls.rs`。
  - **Q-169 缩放内存累积修复**：`md_base::LayoutCache` 宽度变化（及缩放因子变化）时 `reset_layout_caches()` 清核心块、`MathCache`/`MermaidCache`、本地图片缓存（远端图保留），避免拖宽拖窄保留各宽度缓存；回归 `md_base::cache::tests::width_change_drops_layout_caches_instead_of_accumulating`。
  - 证据：全仓 `cargo test --workspace --locked --offline` 全绿（app lib 333 + `window_controls` 1）、`cargo clippy ... -D warnings`、`cargo fmt --check`、`check-size`、`check-secrets` 全绿；缩放探针（已删）纯文本活跃堆 58.18→2.86 MB、仓库根含图峰值 871→17.8 MB（稳态 12.24 MB）。
  - 验收后已重建安装版 `dist\aimio-md-0.1.0-setup.exe`（7,006,318 B，0.1.0 未升）。
- **Q-170 cpui 0.4.3 升级（2026-12-21 所有者确认升级；AI 自测通过，待所有者实机验收）**：`third_party/cpui/` 由 `v0.4.0` 替换为 `v0.4.3`（commit `1ae45c6`，0 本地源码补丁；快照保持 `members=["crates/*"]`、不含上游 `examples`/`tests`、LICENSE/NOTICE 解引用）；`Cargo.lock` 四 crate 0.4.0→0.4.3 + 11 个 unix-only 包（Windows 不编入）+ `tokio 1.54.2→1.54.1`。没有改应用源码（API 只增不改）。相对 0.4.0 净收益：字形缓存 2→4 MiB/代（随 DPI）、scaler 缓存 8→24、AVX2 mask、2×2 圆角覆盖、linear-sRGB 渐变、RGBA 双线性放大、ClearType 对比度监听、IME/触控板/toast/select 修复与 `FontPreload`/OpenType features 等新 API；0.4.1/0.4.2 的 DXGI 与 0.4.2 线性文本渲染已被 0.4.3 回滚不算收益。证据：`fmt`/`clippy -D warnings`/`test --workspace --locked --offline`（app lib 333 + 全部集成/核心）/`check-size`/`check-secrets`/`selfcheck --shots` 全绿；5 页与 0.4.0 基线像素差 0.001%~0.179%（max ≤11/255）。已同步 `AIMIO-MD-SNAPSHOT.md`、`THIRD-PARTY-NOTICES.md`、standards/02 附录 A、根 `Cargo.toml`、roadmap、CHANGELOG；调研见 [research/26](../../docs/design/research/26-cpui-0.4.3-upgrade-evaluation.md)。

## 下一步（按优先级，注明阻塞项）

1. **待所有者实机走查验收 Q-170**（中文 IME 输入、触控板滚动、125~150% DPI 文字、select 弹层/高亮、圆角/卡片渐变/预览图片/lightbox）；验收通过后重建安装版 `dist\aimio-md-0.1.0-setup.exe`（0.1.0 未升）。
2. **backlog 按所有者排期恢复**：属性块编辑重设计（基于基座 `Scene` 命中 + `query` + `RichDoc` 事务）；公式/图表细化；显示 Markdown 标记（`ModelMap::Synthetic`）；查找替换、链接面板、右键菜单、斜杠命令、选区工具栏、表格横滚、悬停按钮、图片 lightbox 等。
3. **其它后端域**：按 [03 清单](../../docs/design/specs/phase-12/03-app-backend-extraction-inventory.md) 与 ADR-0016 排期 P1 `aimio-workspace`、P2 `aimio-editor`、P3/P4。
4. **既有顺延**：迁移期门面 crate `crates/aimio-md`/`crates/aimio-richtext` 退役；设置页返回入口宽度、远程图/data URL 后台解码；缩略图超出预算目录滚动按需重排（Q-158 边界）。
5. **cpui 后续候选优化（独立排期，见 research/26 §6）**：`FontPreload` 后台预载字体、OpenType features（`tnum`/`zero`/连字）、`MotionEffects` 细化减少动态效果、`Ui::reveal` 替换自研淡出、`Slider::min_h`/`Switch::min_w/h` 扩热区、`CellSpan`/`cell_ascii_run`（未来改 Frame cell 时评估）。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一；严禁编辑器再自造渲染/排版/绘制/场景/几何。
- 第一轮可编辑范围：基础文本（段落/标题/列表项/引用正文，callout 内只读）+ MathBlock/Mermaid 源码框；属性块只读。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app；`semantic`~`scene`/`query`/`render`/`typeset` 不读 `parse` AST；app 零纯逻辑（ADR-0015/0016）。
- 不改 `third_party/cpui`（Q-166 再次确认）、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- cpui 升级走固定快照 + 0 本地补丁（Q-170 已升 `v0.4.3`）；快照替换流程/形态见 `third_party/cpui/AIMIO-MD-SNAPSHOT.md`；新 API 采纳前先按 research/26 评估。
- 内存口径：Q-166 C 只回收工作集（任务管理器“内存”），不降低 private commit；自由缩放由 Q-169 清宽度绑定缓存保证不累积。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size`；`& 'C:\Program Files\Git\bin\bash.exe' scripts/check-secrets`；`CARGO_NET_OFFLINE=true cargo xtask selfcheck --shots`（输出 `tmp/shots/selfcheck/`）。
- 守卫：app 源码禁止 `aimio_markdown::edit`/`EditLayout`/`DisplayBlock`/`EditEnv`/`edit::scene`/`edit::geometry`、旧自造排版符号、已删 `richtext/` 模块文件；核心 `src/edit/` 不得恢复；`richtext` 必须经 `md_base::scene`/`paint_ops`/`paint_media`/`query`。
- 测试基线：app lib 333（含 `gallery::memory` 2、`gallery::thumb` 15、`md_base::cache` 1）+ `structure_guard` 5 + `window_controls` 1；核心 lib 47 + 各集成测试全过。
- 注意：`LayoutCache` 宽度键是精确浮点，宽度/缩放变化必须清缓存（Q-169）；普通 row/column 自绘悬停必须走 `hover_shown`/`hover_commit`（Q-168）；`gallery/thumb/state.rs` 估算与落库共用 `estimate_doc_bytes`。
- 注意：cpui 0.4.3 净变化/回滚项见 [research/26](../../docs/design/research/26-cpui-0.4.3-upgrade-evaluation.md)；`0.4.1/0.4.2` 的 DXGI 与 `0.4.2` 线性文本渲染已被 `0.4.3` 回滚，不要按 changelog 误计净收益。
- 离屏截图：`--page wysiwyg` 自动解锁编辑页（大文档加 `--wait-ms 2500`），`--page preview` 对照；本地 `tmp/shots/` 不入库。
- PowerShell 5 无 `Set-Content -NoNewline`；中文文档改动用 edit/write 工具；`docs/architecture/02-app-modules.md` 为全量架构盘点，改区域职责须同步。
- 收尾后自测合格可主动 commit（英文 message、不推送）；安装版须所有者验收合格后主动执行。
