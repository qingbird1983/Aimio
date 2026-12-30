# 工作上下文交接卡

- 更新：2026-12-31 · 会话主题：**审计 45 全部 44 条发现修复（Q-247~Q-250，实现完成、待所有者验收）** · 当前分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（未升）**；仓库 `qingbird1983/Aimio`（public）。
- 上轮基线：`ac5ff59`（调研 45 审计报告落盘，6 Must / 12 Should / 2 Nice + 24 附录）。
- 本轮（2026-12-31）：按[调研 45](docs/design/research/45-ponytail-audit-2026-12-30.md) 全部条目完成修复，看板登记为 **Q-247（Must 6）/ Q-248（翻译/文档域）/ Q-249（图片/缩略/预览域）/ Q-250（CLI/编辑器/配置/工作区域）**，均已实现完成、待所有者验收；未重建安装版、未 push、未建分支。
- Q-246 仍保留给图片批注（未立项，未占用本轮编号）。

## 本轮实现事实（Q-247~Q-250）

- **Q-247 Must 6**：`write_escaped` 补转义 `^`；`split_dialect` 首个失败闭合候选即停（线性化）+ mark-less 对象（`~$x$~`）不配对保字面；窗口化排版全选/选区：`query::selection_text`/`document_range_hit` 接 `&RichDoc`，离屏估算占位块回退 `document::block_plain_text`（应用层 overlay/context_menu 调用同步）；翻译投影跳过独占 `<br>` 段、`split_units` 按 importer 同口径剥离 callout 头行；CLI `dispatch` 统一 `guard_output_not_source`（除 `edit --in-place`）；编辑器 `LineIndex` 存 `ends`（CRLF 行尾不含 `\r`）、`prev_boundary/next_boundary` 跨 `\r\n`、`delete_key` 中间态整体删除、Enter/粘贴沿用 `preferred_newline`。
- **Q-248 翻译/文档**：`formatting_tag`/import 认 `<sub>/<sup>` 并置 sub/sup（同步 `semantic_normalize` 测试与语义注释）；SSE `finish_reason` 按值判定 + 错误文本 200 字截断；免费源 `split_long` 切点空白抽 Keep、`matching_close` 嵌套括号/转义/行内代码、短路引用拒 `]`；`view.rs` 表格形状校验回退原表、`export_text` 纯注释判定与 callout 标题导出；`is_local_endpoint` 大小写/userinfo；Microsoft `decode_html` 实体窗口 32 字符；frontmatter 预扫闭合（`...` 不闭合）；图片 scheme 统一 `is_data_url/is_remote_url`（含 decode/cache/typeset）；更新远程图大写 scheme、IPv6 `::/96`/`::ffff:0:0/96`、`240/4`、缓存清理 10 分钟节流。
- **Q-249 图片/缩略/预览**：宫格 `TASK_BITMAP_BYTES`（256×288×4）/`MAX_BYTES` 32MiB；缩略 `rasterize_doc` 接 `ui.waker()` 并 `ctx.set_waker`、`RemoteRetry.ready_at` 退避/250ms 节流、retry 独立预算且让位 `DocPending`、`set_remote_image` true 置 pending、`RemoteImages.frame_now` 由主窗 `set_frame_now` 驱动；`remote::observe` 按本帧 wanted 替换；右键菜单 `ImageContext` 快照 `content`（`open_image_content`）；大图解码新增 `media/image/decode/scaled.rs`（PNG 逐行流式降采样、JPEG DCT scale-to-fit；`aimio-markdown` 直接依赖 `zune-jpeg 0.5.17`，`LOCAL_IMAGE_MAX_BYTES` 统一 64MiB）；`save_image_as` 后台线程+`write_atomic`+`SavePayload`（Send 化）；`cpui_bitmap` 像素 Arc LRU 缓存（24 条/96MB，切文档清）；GIF `stored_width` 首帧像素宽；译文视图 `ReadingBase` 开 deferred 且 `md_base::local::poll` 收割两宿主；`image_menu_data` 路径归一；预览占位图不登记空媒体槽 + `media_chrome` 无按钮不画环；复制/远程另存 `load_for_actions` 长边 2560 高清解码。
- **Q-250 CLI/编辑器/配置/工作区**：配置 `ConfigError::MissingVersion`（缺 version 但含新字段拒绝，保留纯 v1 迁移）、BOM 剥离、`ProxyMode` 宽容枚举、非括号多冒号代理拒绝；原子写临时名 `.aimio-{pid}-{seq}.aimio-tmp`；主页最近条目 5s TTL + 配置签名缓存；`same_file_identity` 后才允许纯大小写两步 rename；保留设备名查首段；batch 内层 `output` 显式拒绝；schema/COMMAND_DOCS/HELP_OPTS 同步 `batch --summary`、`help --command`；`find` 改 `GuiOnly`（`docs/design/ui/action-standards.md` 矩阵同步）；`--paragraph-spacing` 非负解析；宫格/列表排序键统一 `display_name`；`outdent` 选区坐标累计删除量映射；`redact_proxy_address` 无 scheme 打码；`set_layout` 恒 `keep_anchor`、Source↔Preview 预置对侧滚动/锚点（`byte_to_block_anchor`）、`EditorState::pin_scroll`；删除 `encode_content_png` / `workspace_entry_from_listing` / `plan_tasks`（gallery README 同步）。
- **拆分守门禁**：`decode.rs` 拆出 `decode/scaled.rs`（decode.rs 583 行）；`free/markup.rs` 新测试拆出 `free/markup/extra_tests.rs`（markup.rs 591 行）。`Cargo.lock` 仅 `zune-jpeg 0.5.15→0.5.17` + aimio-markdown 依赖项（手工保留 fontconfig 原版本；`--locked` 通过）；依赖准入表补 `zune-jpeg` 行。
- 新 pitfall `P-077`：审计 45 修复期三个坑（`phase23_guard` 禁 `scroll_to` 子串与 `scroll_top` 冲突；`app.message` 被 notice 每帧 take，异步测试等文件/状态不等消息；离屏 Context no-op waker/帧时钟需主窗注入）。

## 下一轮（按优先级）

1. 待所有者实机验收 Q-247~Q-250；验收合格后按惯例重建安装版（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio.iss`，0.1.3 不升）。Q-247~Q-250 验收后移入已完成表。
2. Q-246 图片批注待所有者决定是否立项；Q-241 遗留 `![[...]]`/`<details>/<summary>`、笔记方言 B2~B8、D2 定义维护入口待裁决；`links.rs::toggle_task_at` 外部修改清空活文档。
3. push / 发布未做（需所有者明确要求）。

## 未决问题

- Q-246 批注模型/压平与导出范围待所有者确认立项。
- Q-241 遗留待所有者裁决：`![[...]]`、`<details>/<summary>`；笔记方言 B2~B8；D2 定义维护入口。

## 自验（本轮）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace --no-fail-fast` **1510 passed / 0 failed / 1 ignored**（退出码 0）。
- **passed**：`scripts/check-size`（全部通过，仅既有活文档软上限 WARN）；`scripts/check-secrets`（1310 文件 × 8+3 模式通过）。
- **passed（自动行为）**：每条发现均补/更新回归测试（见 CHANGELOG 与 git diff），覆盖核心解析/文档/翻译/图片/配置/CLI/编辑器/应用 Harness；全量测试含结构守卫、Phase-23 守卫、dependency_guard。
- **not run**：所有者实机验收、安装版重建、`shot` 目测、push / 发布。
