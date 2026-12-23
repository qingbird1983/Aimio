# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Q-198 修复审计 33 全部编号发现已完成（两批提交，门禁全绿），待所有者验收** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **审计 33 已落盘并全部修复（本会话完成）**：
  - 审计报告：[调研 33](docs/design/research/33-ponytail-audit-2026-12-24.md)（提交 `81070cc`，含 backlog §3.1 勘误）。
  - **批次 A 行为修复（`4a32afe`）**：审计 33 的 Must 1~3 + Should 4~7 + Nice 9~10 全部修复，
    新增回归测试 6 条（兄弟工作区前缀、缓存复用判定、注入升级/覆盖/清空、GIF 超界帧、LRU touch、
    同前）；全量测试 998 通过。
    - Must 1（Q-185 引入回归）：`remove_workspace` 改 `strip_path_prefix` 组件级前缀。
    - Must 2：注入式远程缓存切文档置换（`ReadingBase::clear_remote_images` 挂 switch_to/clear_document；
      `RichEditorState::clear` 整体重建天然清）+ `set_remote_image` 覆盖式 + 注入/服务条目按
      `ImageContent::covers`（存储位图宽）判可用，远程图变宽升级链路恢复。
    - Must 3：上一代复用判定改 `stored_width`（逻辑宽恒满足会错复用小位图）。
  - **批次 B 代码卫生（`f027f6e`，纯重构）**：五个贴顶/超长目标全拆——boot 338+266、
    transition 446+163、editor model 536+70、scene build 106+490+152、flow graph 93+578；
    `tex/table.rs lookup`（488 行纯查表）按「split by job」登记豁免（文件头注释）。
    实施中途由脚本自动转换引入的损坏（scene 四函数丢失/dispatch 破坏）已全部修复并经
    全量测试验证行为不变。
- 已知并行偶发（既有登记，与本轮无关）：`tests/layout.rs::translation_refills_translated_text`
  偶发 5s 超时、`w5_table_lightbox` 偶发文档未落地；单跑均通过。

## 证据 / 门禁

- 两批各自实跑全绿：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（992→998，
  0 失败）、Git Bash 版 `scripts/check-size`（通过，仅既有 briefs/tmp 提醒）、
  `scripts/check-secrets`（333 文件）。
- 提交链：`81070cc`（审计报告落盘）→ `4a32afe`（批次 A）→ `f027f6e`（批次 B）；均未推送。

## 下一步

- **待所有者验收 Q-198**（行为类交付按真实使用方式验证：多工作区移除、远程图文档浏览/拉宽、
  损坏 GIF 文档、最近访问排序回根转场、文末标题跳转）；验收通过后按惯例重建安装版（不升版本号）。
- backlog §3.1 代码卫生行已更新为剩余实数（200~450 行函数约 22 个），按「一个函数一提」
  后续分批，优先 `richtext/context_menu.rs render`（416）。

## 风险 / 待留意

- Must 2/3 改了媒体缓存判定口径（`ImageContent::covers`/`stored_width`）：拉宽窗口会触发更多
  重解码（正确行为）；远程图升级在旧内容不满足新宽度时有一帧占位再刷新，属预期。
- 图片不要再加 cpui 元素 `shadow`；缩略图路径不要在 UI 线程跑重 SVG 光栅（Q-196 既有口径不变）。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；`bash` 用 Git Bash 路径。
- 注：check-size 的 briefs（82>30）/tmp（224>20）为既有限制提醒，待沉淀清理。
