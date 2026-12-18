# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-163 审计 23 修复验收通过 + 安装版重建 + 全仓代码卫生静态检查登记**；分支 `main`）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~9、Q-154~Q-163 已验收。
- **`main`（本地，未推送；无 remote）**：审计 23 修复提交 `90958ae`（Q-163）；验收文档提交待本次收尾。
- **Q-163 已由所有者实机验收通过（2026-12-18）**；验收后已重建安装版
  `dist/aimio-md-0.1.0-setup.exe`（6,891,966 字节，0.1.0 未升；`cargo build --release -p aimio --locked` + ISCC）。
- roadmap Q-163 已移入「已完成 / 已验收」；`CHANGELOG.md` 已记录验收与安装包；`research/23` 更新记录已补。

## Q-163 交付内容（已验收）

- **Must（1-5）**：`ImageCache` 按 pass 管理活动集/陈旧条目（帧首 `begin_frame`）；远程图 `oversized`
  HashMap + 64 MiB LRU；Windows 路径前缀按分量忽略大小写（`workspace::strip_path_prefix`/`same_path`
  → `map_path` / `drop_path_prefix` / 缓存 flush / 删除警示）；扫描深度上限 `SCAN_MAX_DEPTH=64`；
  行内富文本 Ctrl+A 无既有选区也能全选。
- **Should（6-10）**：`normalize_config_paths` 纯字符串零 IO；宫格 `dir_tasks` 固定最坏估算无 stat；
  Mermaid flowchart `MAX_NODES=300`；行内文本选区按 canvas 身份隔离重复段落高亮；补齐回归测试。
- **Nice（11-13）**：`resolve_url` 支持 `?query`/`#fragment`；`EditorState::bump` 置 `follow` 覆盖菜单
  撤销/重做；删除菜单勾选列/`keep_open` 与 `RemoteImages.deferred`，拆出 `remote_tests.rs`。

## 全仓代码卫生静态检查（2026-12-18 补做）

- **死代码/废代码**：`cargo clippy --workspace --all-targets --locked -- -D warnings` 默认已零告警
  （rustc/clippy `dead_code` 强制）；全仓仅 7 处 `allow(dead_code)` 且均有人工说明（lexer 枚举配色穷尽/
  ConfigV1 迁移字段/ThumbStore 占位字段/测试公共模块/数学测试辅助）。专项脚本核对未发现完全未引用的
  pub API（5 个命中里 `dialog_request`/`choose_file_dialog`/`default_keymap`/`rail_*` 有集成测试或配置
  测试引用）。小候选：`math/inline_source::tokenize` 仅测试使用（已用 `cfg_attr` 标注）；
  `ConfigV1.version` 未读；`rail_glass`/`rail_opacity`/`rail_alpha`/`set_rail_opacity` 仅 config 测试引用。
- **重复代码（自定义归一化 8 行窗口扫描，258 文件，95 个窗口）**：主要簇——
  `workspace/panes.rs` vs `translate/translate_view.rs`（滚动跳跃补偿状态机 + 缓存 take/restore，约百行）；
  `preview/mermaid/{class,er}.rs` 节点布局循环（+ `mermaid/parse/{class,er}.rs` 成员解析）；
  `aimio-translate/free/{google,microsoft}.rs` provider 请求样板；
  `examples/{perf,perf_gallery}.rs` 采样/分位统计；`preview/{code,table}.rs` 复制反馈片段；
  `aimio-config` 旧/新默认结构（schema 字段，迁移所需，优先级低）。
- **复杂度/屎山信号（clippy pedantic 子集，默认门禁未启用）**：`too_many_lines` 64 处（>100 行）、
  `cognitive_complexity` 10 处、`redundant_clone` 71 处、`match_same_arms` 40 处、`needless_collect` 1 处；
  重点长函数：`mermaid/sequence.rs::sequence` 512 行/复杂度 52、`mermaid/flow/graph.rs` 416 行/复杂度 79、
  `math/tex/table.rs` 472 行、`gallery/mod.rs` 233 行、`gallery/layout.rs` 205 行、`preview/code.rs` 194 行、
  `boot.rs::offscreen` 213 行、`app.rs::new` 145 行。均登记 roadmap §3.1「代码卫生」backlog，待按 Q 分批清。
- **结论**：不是屎山级失控，但确有一批重复实现与长函数热点（非本轮修复范围）；未在本轮改动代码，
  仅登记 backlog，避免在验收批次里夹带高风险重构。

## 验证 / 门禁证据（分级）

- passed（Q-163 修复批次）：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked
  -- -D warnings`、`cargo test --workspace --locked`、`cargo xtask selfcheck --shots`、
  `scripts/check-size`（仅既有 briefs 66>30 提醒）、`scripts/check-secrets`。
- passed（验收后）：`cargo build --release -p aimio --locked`（3m02s）+ ISCC 成功（3.5s），安装包 6,891,966 字节。
- 静态检查（本轮）：默认 clippy 零告警；pedantic 子集仅作调查（未改代码，不进门禁）。

## 下一步（新会话从这里开工）

1. 待所有者决定是否开 Q 清理「代码卫生」backlog：优先 `panes`/`translate_view` 滚动状态机与缓存
   take-restore 共享 helper；其次 `mermaid class/er` 布局/解析去重；再处理 Test-only/未读配置字段与
   `redundant_clone` 提示。涉及重构先补/保行为测试，避免在验收稳定期内混入高风险改动。
2. 推送/tag/建分支/改仓库设置须所有者明确要求（当前仅本地 `main`，无 remote）。
3. 新功能/修复完成后按规则更新看板、CHANGELOG、本卡；Owner 验收通过后主动重建安装版
   （默认不升版本；`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`）。

## 已知边界 / 注意事项

- 图片缓存：条目上限 16 只约束陈旧条目；当前 pass 活动集可在 16 MiB 字节预算内超出（硬上限 128），
  字节预算满仍按 LRU 淘汰；新增 `ImageCache` 持有者若参与帧渲染也需帧首 `begin_frame`。
- 远程 oversized：`REMOTE_OVERSIZED_CACHE_BYTES = 64 MiB`；`deferred` 已删；在飞上限 4。
- 路径：`strip_path_prefix`/`same_path` Windows 忽略 ASCII 大小写并去 `\\?\`；`normalize_config_paths`
  纯字符串、不解析 symlink/subst；扫描深度 64。
- 代码卫生检查方法（可复跑）：`cargo clippy --workspace --all-targets --locked -- -W clippy::too_many_lines
  -W clippy::cognitive_complexity -W clippy::redundant_clone -W clippy::match_same_arms`；重复窗口用
  Python 归一化 8 行窗口扫描 `crates/ xtask/ examples/ aimio-md/`（排除 `third_party/ target/ tests/`）。
- pitfalls `P-045`（同帧缓存工作集）与 `P-046`（首帧/UI 线程禁隐式 FS IO）沿用。
- 门禁命令：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；
  `cargo test --workspace --locked`；`cargo xtask selfcheck --shots`；
  `& 'C:\Program Files\Git\bin\bash.exe' scripts/check-size` 与 `scripts/check-secrets`。
- 安装版构建路径：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`
  （本机 Inno Setup 6 的 `ISCC.exe`，可用 `Get-Command ISCC` 或安装器默认目录定位）。

## 偏差登记（按 standards/04 §5）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；解除条件：工具迁移或
  govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。
