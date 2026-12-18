# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**全仓健康审计 23 + Q-163 修复全部 13 项**——AI 侧完成，待所有者验收；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-162 已验收。
- **`main`（本地，未推送；无 remote）**：最新审计提交 `4790078`（research/23）；本轮 Q-163 源码修复未提交
  （待收尾门禁复核后提交）。
- **Q-163（审计 23 修复）**：AI 侧 13 项已全部修复并补回归测试，roadmap §1.1 建行「进行中（待所有者验收）」；
  `CHANGELOG.md` Unreleased Fixed 已记；安装版未重建（按规则验收通过后再构建，0.1.0 未升）。

## Q-163 交付内容（全部 13 项）

- **Must（1-5）**：
  - 1 `ImageCache` 按渲染 pass 管理活动集/陈旧条目（`begin_frame`；`App::ui` 帧首驱动 App 与 ThumbStore）；
    一帧 >16 张本地图不再 LRU 淘汰瀑布/每帧全部重解码；字节预算仍严格生效。
  - 2 `RemoteImages.oversized` 改按 URL 独立 `HashMap` + 64 MiB 总预算 LRU（单张超限仍可独占）；
    同屏两张超预算远程图跨帧从内存绘制，不再互相覆盖/每帧同步重解码。
  - 3 Windows 路径前缀比较按分量 ASCII 大小写不敏感（`workspace::strip_path_prefix`/`same_path` →
    `map_path`、`drop_path_prefix`、缓存 flush 前判断、删除警示判断）；改名/移动/删除后状态正确跟随/清除。
  - 4 工作区扫描递归加 `SCAN_MAX_DEPTH = 64` 上限，超限跳过并置 `truncated`（防 2MiB 线程栈溢出杀进程）。
  - 5 行内富文本 Ctrl+A 在无既有选区且指针在段内时创建 `0..len` 选区；Ctrl+C 可复制。
- **Should（6-10）**：
  - 6 `normalize_config_paths` 改纯字符串规范化（统一分隔符/去 `\\?\`/相对路径接 cwd/Windows ASCII 折叠去重），
    首帧不做 `canonicalize`（映射网络盘、`//server/share` 不阻塞）。
  - 7 宫格 `dir_tasks` 去掉逐文件 `metadata`，按 `PREFIX_BYTES*2 + DOC_FIXED_BYTES` 固定最坏估算预算。
  - 8 Mermaid flowchart 补 `MAX_NODES=300` 上限（无边纯节点图返回 `TooManyNodes`）。
  - 9 行内文本选区高亮 `state::visible(owner, hash, len)` 校验 canvas id（在 paint 闭包用
    `p.response().id()`），重复内容段落不再同时高亮。
  - 10 以上路径均补回归测试（见下）；另补 11/12 测试。
- **Nice（11-13）**：
  - 11 `resolve_url` 正确解析仅 `?query` / `#fragment` 的相对重定向。
  - 12 `EditorState::bump` 置 `follow = true`，菜单撤销/重做也触发光标滚入视口。
  - 13 Lean：删除未使用菜单勾选列/`keep_open`/`any_check` 与只写不读 `RemoteImages.deferred`；拆出
    `preview/md_image/remote_tests.rs`（`remote.rs` 376 行）。

## 新增回归测试（永久保留）

- `preview::md_image::cache::tests::same_frame_more_than_cache_capacity_does_not_thrash`、
  `bytes_budget_still_evicts_within_one_frame`。
- `preview::md_image::remote::tests::two_oversized_remote_images_render_from_memory_across_frames`、
  `oversized_image_gets_its_own_slot`（更新）。
- `files::file_ops::tests::mixed_case_path_spelling_follows_rename_and_delete`（Windows）。
- `workspace::tests::deep_directory_tree_stops_at_depth_limit`、
  `normalize_config_paths_is_pure_and_folds_network_spellings`（Windows）。
- `preview::inline_text::tests::ctrl_a_selects_all_without_prior_selection`、
  `duplicate_paragraphs_highlight_only_the_selected_owner`。
- `gallery::thumb::prefetch::tests::dir_tasks_budget_uses_fixed_worst_case_without_stat`。
- `preview::mermaid::tests::flowchart_rejects_too_many_nodes_without_edges`。
- `aimio-update::remote_image::tests::local_and_private_addresses_are_not_public`（追加 ?query/#fragment）。
- `editor::model::tests::undo_and_redo_commands_request_caret_follow`。

## 验证 / 门禁证据（分级）

- passed：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked`（全绿，含新回归测试）、`cargo xtask selfcheck --shots`（9 图全 PASS，
  样本文档/自检图在 `tmp/`）、`scripts/check-size`（仅 briefs 66>30 既有提醒）、`scripts/check-secrets`
  （210 文件 × 8+2 模式）。
- not run：实机验收 / 真机 UI 操作 / 映射网络盘实测 / 远程真实服务器；安装版构建与 ISCC 未跑
  （待所有者验收通过后按规则执行 `cargo build --release -p aimio --locked` + `ISCC.exe installer\aimio-md.iss`）。

## 下一步（新会话从这里开工）

1. **待所有者验收 Q-163**。建议目测/抽验：文档含 >16 张图滚动是否不再闪/卡；两张超预算远程图同屏；
   混合大小写路径改名/移动/删除；深目录树不闪退；预览段内直接 Ctrl+A/C；重复段落只高亮一段；
   网络盘工作区启动不再白屏；宫格进目录不逐文件卡顿。
2. 验收通过后：回写 roadmap Q-163 状态与 CHANGELOG（已记 AI 侧）、重写 CONTEXT、按规则主动重建安装版
   （默认不升版本 `0.1.0`，产物 `dist/aimio-md-0.1.0-setup.exe`）。
3. 推送/tag/建分支/改仓库设置须所有者明确要求（当前仅本地 `main`，无 remote）。

## 已知边界 / 注意事项

- 图片缓存：条目上限 16 仅约束陈旧条目；当前 pass 活动集允许在 16MiB 字节预算内超出（硬上限 128），
  字节预算满时仍按 LRU 淘汰活动条目；`App::ui` 帧首必须调用两处 `begin_frame`（App 与 ThumbStore），
  新增其他 `ImageCache` 持有者若走渲染 pass 需同步。
- 远程 oversized：`REMOTE_OVERSIZED_CACHE_BYTES = 64 MiB`、`RemoteImages.budget` 字段测试可改；`deferred` 已删，
  在飞满 4 时该 URL 下帧缺失即再尝试。
- 路径：`workspace::strip_path_prefix` / `same_path` 仅 Windows 忽略 ASCII 大小写并去 `\\?\`；非 Windows 精确比较。
  `normalize_config_paths` 不再做 `canonicalize`，不再解析 symlink/subst 写法差异；配置路径归一已无 IO。
- 扫描深度上限 64（`SCAN_MAX_DEPTH`）；截断时置 `truncated` 但 UI 提示沿用既有树提示。
- 行内文本：`paint` 闭包内每帧克隆 `FontSystem` 一次（与 SVG lightbox 既有做法一致）；重复段落测试用快照像素差。
- 通知/工具：`.agents/pitfalls/P-045`（同帧缓存工作集）与 `P-046`（首帧/UI 线程禁隐式 FS IO）已补。
- 门禁：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；
  `cargo test --workspace --locked`；`cargo xtask selfcheck --shots`；
  `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`。
- 收尾已补 pitfalls、重写本卡；提交在门禁全连后主动执行（本轮待提交）；安装版在所有者验收后主动构建。

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
