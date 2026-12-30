# 工作上下文交接卡

- 更新：2026-12-30 · 会话主题：**Q-245 预览图片交互、查看器升级与预览右键菜单（已验收、合入 main、安装版已重建）** · 当前分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（未升）**；仓库 `qingbird1983/Aimio`（public）。
- `main`：`218f03e`（Q-244 验收文档）→ `35584ba`（Q-245 实现）→ `24c9d73`（交接文档）→ `c3ee50f`（所有者复核修订：普通图仅双击放大；查看器胶囊/工具条/旋转面板改深色玻璃底）→ `67b4b8c`（修订交接文档）→ 本轮验收文档提交。
- 所有者 2026-12-30 实机验收 Q-245 通过（「验收通过」）；安装版已重建：`dist\aimio-0.1.3-setup.exe` 8,652,798 B（2026-12-30 21:38:59，版本号 0.1.3 未升；release 产物 `target\release\aimio.exe` 21:38:48）。未 push、未建分支。
- Q-245 批注已拆 Q-246（本轮未做，待所有者决定是否立项）。

## Q-245 实现事实（已落地，提交 `35584ba`）

- 核心 `aimio-markdown`：`media/image/viewer.rs` 增 `Orientation`（旋转/翻转几何 + 单测）；新 `media/image/transform.rs`（`transform_rgba` 纯函数 RGBA 旋转/翻转）、`media/image/encode.rs`（`encode_rgba_png` / `encode_content_png`，直连 `png` 0.18，已在 Cargo.lock）；新 `semantic/gallery.rs`（`ImageGalleryItem`/`image_gallery`/`gallery_index`，与 `normalize_layout` 同源覆盖块图/行内/链接图/HTML/表格，跳过空/未解析）；`document::image_markdown`；`query::document_range_hit`（已排块全文全选范围）与 `query::hit_is_control` 纳入图片命中；`Item::Image`/`HitPayload::ImageLightbox` 携带 `url/raw_alt/title/link`；预览图片槽在 `style.still=false` 时也登记且 `finish_block_chrome` 在预览也生成按钮几何。
- 工作区 `aimio-workspace`：新 `image_menu.rs`（`ImageMenuData`/`image_menu_data`：相对/绝对路径、默认另存名、复制 Markdown 文本，纯计算+单测；data URL 默认 `image.png`，Windows 路径用原生分隔符）。
- app `aimio-app`：
  - `preview/lightbox/` 拆为 `mod.rs`（状态/打开入口/图集上下文）、`render.rs`（顶层 `ui.overlay(Place::Fill)` 渲染帧、缩放/平移/旋转/键盘/切页/后台上限补解码）、`toolbar.rs`（顶部胶囊 + 底部工具条 + 旋转翻转五项面板 + `on_toolbar` 命中带）、`gallery.rs`（本地/data/远程切页加载线程 + `load_remote_image_raw`）、`tests.rs`。
  - 滚轮隔离根因：查看器改顶层 overlay 层；`w5_table_lightbox` 改为真实 `reading_scroll_offset()` 断言（原 a11y rect 是假阳性）。
  - 缩放 10%~800% 绝对比例（复用 `viewer::{fit_scale,clamp_scale,wheel_scale,zoom_around,clamp_pan,image_rect}`；fit 只缩不放）；图集循环翻页/顶部 `文件名 · alt`（Mermaid `Mermaid · label`）/计数；工具条含翻页、−/比例/+/适应、旋转与翻转、打开源文件、关闭（禁用置灰）；顶部胶囊/底部工具条/旋转面板用深色玻璃底 `tokens::lightbox_panel()`（68% 黑 + 1px `fg.alpha(0.18)` 边），图片放大到 800% 铺满窗口时仍压在图片之上且文字可读（像素测试锁）；Mermaid 白底 `tokens::lightbox_diagram_bg()` + 12px 留白；双击遮罩守卫用 `overlay.clicks() < 2`。
  - 预览悬停：`ReadingBase.media_hover` 由上一帧几何 `query::media_hover_at` 计算→`UiState.media_hover`；共享 `preview/media_chrome.rs`（自 `richtext/overlay.rs` 移出）经 `PaintConfig.media_chrome` 在 `paint_ops` 之后绘制；`ActionKind::MediaZoom`/`CodeZoom` 预览走 `open_media_zoom_gallery`（图片带图集、图表打开矢量查看器）。链接图左键/双击 `click_link`；**普通图仅双击打开查看器（单击不动作；键盘 Enter/Space 仍可激活）**，悬停放大按钮/右键「放大查看」亦开。
  - 预览右键菜单：`reading_base/context_menu.rs`（打开时快照上下文：空白/选区/图片；`ui::menu_system::context` 挂阅读画布；空白=全选，选区=复制/复制为纯文本/全选，图片=放大查看/打开链接(仅链接图)/复制图片/复制更多▸(相对·绝对·Markdown)/另存为…/在文件夹中显示/用默认应用打开；非图片 Action 按钮上不弹；`Ctrl+A` 改 `document_range_hit` 全文全选）；`PreviewAction` 定义在 `preview/image_actions.rs`（`reading_base` 只重导出，守结构守卫）。
  - 图片动作 `preview/image_actions.rs`：`copy_image_async`/`poll_image_copy`（后台 PNG 编码 + `ui.copy_image(ClipboardImage::from_png)` + toast）、`prompt_image_save_as`/`save_image_as`（`FileAction::SaveImage` 对话框，本地源复制原字节、远程/data 写 PNG；取消清 pending）；`app.rs` 帧首 `poll_image_copy`；`panes.rs`/`translate_base.rs` take/restore `app.menu` 并执行 `map.preview_action`。
  - 测试钩子（`lib.rs::Offscreen`）：`reading_scroll_offset()`、`message()`；`background_pending` 纳入 `preview_image_copy` 与 `lightbox.loading()`。i18n 新键在 `zh-CN/en-US preview.ftl`。
- 测试：新增 `crates/aimio-app/tests/q245_preview_image.rs` 6 条（悬停按钮/图集/顶部信息/键盘、普通图单击不动作+双击放大、缩放边界+旋转+打开源文件按钮+800% 顶部/工具条像素不被红图盖住、图片右键复制路径/Markdown/图片/另存、空白·选区菜单与 Ctrl+A 全文、链接图点击与右键菜单、Mermaid 白底+禁用旋转）；`w5_table_lightbox` 用双击打开、更新关闭按钮/800% 上限/真滚动偏移回归；`reading_base/tests.rs` 图片单击/双击断言同步；核心 `encode/transform/viewer/gallery`、workspace `image_menu` 单测。
- 文档：plan `docs/design/plans/q-245-preview-image-viewer-and-context-menu.md`、roadmap Q-245 行、`ui/visual-baseline.md` 图片行、`ui/pages.md` 新行、`CHANGELOG.md`；新 pitfall `P-076-q245-preview-viewer-guards.md`。
- 长期注意：Windows pwsh 下用 `C:\Program Files\Git\bin\bash.exe` 跑 `scripts/check-size`/`check-secrets`；安装版构建 = `cargo build --release -p aimio --locked` → Inno Setup 6 `ISCC.exe`（用户目录 `AppData\Local\Programs\Inno Setup 6\`）→ `installer\aimio.iss`；不要自动启动 Aimio GUI/桌面 bat；并发两份 `cargo test --workspace` 会互踩；文档禁写盘符绝对路径（check-secrets 会拦）；cpui 快照补丁 13 文件。

## 下一轮（按优先级）

1. 待所有者指定下一项工作（说「开始」即按指示规划/实施）。
2. Q-246 图片批注是否立项（Q-245 方案里保留 D4 工具条批注位预留）；Q-241 遗留 `![[...]]` 与 `<details>/<summary>` 待裁决；笔记方言 B2~B8；D2 定义维护入口取舍；`links.rs::toggle_task_at` 外部修改清空活文档。
3. push / 发布未做（需所有者明确要求）。

## 未决问题

- Q-246 批注模型/压平与导出范围待所有者确认立项。
- Q-241 遗留待所有者裁决：`![[...]]`、`<details>/<summary>`；笔记方言 B2~B8；D2 定义维护入口。

## 自验（本轮）

- **passed**：全量 `cargo test --workspace --no-fail-fast` **1467 passed / 0 failed / 1 ignored**（退出码 0，含结构守卫 16 项、新 `q245_preview_image` 6 条、`w5_table_lightbox` 3 条、workspace `image_menu` 3 条）。
- **passed**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`scripts/check-size`（全部通过，仅既有活文档软上限 WARN）、`scripts/check-secrets`（通过）。
- **passed（自动行为）**：q245_preview_image / w5_table_lightbox / 核心与工作区新增单测。
- **passed（实机验收）**：所有者 2026-12-30 确认「验收通过」（复核修订后：双击放大、查看器顶部胶囊/工具条在放大时不遮挡）。
- **passed（安装版）**：`cargo build --release -p aimio --locked`（release，4m00s）+ Inno Setup 6 `ISCC.exe installer\aimio.iss`（4.422s）→ `dist\aimio-0.1.3-setup.exe` 8,652,798 B（2026-12-30 21:38:59；ProductVersion 0.1.3，未升）。
- **not run**：`shot` 亮暗主题自查；push / tag / 发布（未获明确要求）。
