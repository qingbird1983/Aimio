# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**审计 16 修复完成并实机验收通过(Q-143 关行)**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1~7 完成;**Q-143 审计 16 修复已所有者实机验收通过并关行**
  (提交 9577409);**Q-142 缩略图运行时仍列「进行中(待所有者实机复验)」**——ArcMD README 复验项
  (带图文档正文显示/打开/列表比例)未被明确确认,保持待复验。
- 审计报告:`docs/design/research/16-ponytail-audit-2026-12-16.md`;修复详情:CHANGELOG「审计 16 全部
  20 项修复」+ 看板 Q-143 行。新增回归测试 16 个。
- 无待办 Phase;无失败门禁。

## 上轮完成了什么(3~5 条)

- 审计 16 全部 20 项 + 低危备忘修复(缩略远程图内存预算、转场接棒槽、导出拒覆盖原文、O(n²) 折行/
  排版、worker panic 兜底、面包屑缓存、SSRF 可测试化、图片缓存挂显式状态、lexer 负缓存、跨 crate
  去重等);超限文件拆分回 600 行内。
- 所有者实机验收通过,看板 Q-143 移入已完成。

## 下一步(下会话从这里开工)

1. **Q-142 复验**(唯一悬挂项):ArcMD README 带图文档正文显示/打开卡顿/列表比例。所有者若已随本轮
   一并确认,直接把该行移入已完成;若正文空白复现,记录窗口布局/主题/时机再定位。
2. 债务清点:roadmap §3 backlog;`briefs/` 100 超软上限、`tmp/` 202 个(本地目录,所有者自定)。
3. layout.rs 偶发 flake 备忘:`translation_refills_translated_text` 在全量并行下偶发超时(本轮一次,
   此前也有);若再现,给 Harness 注入虚拟时钟。
4. 新工作从 roadmap §3 backlog 或所有者指令领任务。

## 未决问题

- Q-142(见上)。
- 既有框架限制续:cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、`Switch` 硬切;滚轮滑行
  手感(cpui glide 125ms);阅读固定像素不随系统文本缩放。
- 门禁提醒(`check-size` 非阻断):`briefs/` 100、`tmp/` 202,均属本地目录。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **审计修复的脆弱点**:`RemoteImages` 预算在 `insert_ready_with_budget`(测试可注入小预算);
  `apply_proxy` 由 `aimio-update` 提供(translate 依赖 update,勿再复制);`CancelToken` 在
  `aimio-config`(两网络 crate 都 re-export);SSRF 校验经 `fetch_with_limit(..., &validate)` 注入,
  mock 测试传放行闭包、真拒绝路径在 `validate_public_url` 单测;代理 userinfo(user:pass@host)是
  既有合法形态(白名单校验),勿当非法删。
- **缓存纪律**(本轮成规):新缓存一律「显式状态挂 App/会话结构」而不是 ui locals(转场捕获/列变
  会打空);键用 u64 内容哈希;段落缓存同 HtmlCache 模式(`MathCache.paragraph_*`)。
- **缩略模块**:逻辑在 `gallery/thumb/`;行数预算在 `CodeCtx.max_code_lines/max_table_rows`(正文恒
  None);缩略本地图缓存在 `ThumbStore.images`(正文在 `App.image_cache`)。
- **转场**:`pending_handoff` 槽须在 poll None 分支/reduce_motion/cancel_snapshot 清空;新意图路径若
  绕过 poll 存槽,接棒会读到旧规格。测试在 `gallery/transition_tests.rs`。
- **cpui 陷阱**(延续):disabled 不禁 selectable/canvas 命中(P-028);`children_with_response` +
  `.overflow_hidden()` 响应矩形高度归零(P-024);`overflow_hidden` 需显式 `.w/.h`(P-027);
  `rich_text` 对齐需 `.w_fill()`(P-019)。
- **拆分先例**(600 行上限):测试模块走 `#[cfg(test)] #[path = "xxx_tests.rs"] mod tests;`;
  同名目录模块(`md_view/` 存在时)的子模块要么放目录内要么 `#[path]` 显式指向;跨模块 impl 可放
  语义归属文件(阅读偏好推导在 document_theme.rs)。
- **配置 v7**:`FORMAT_VERSION = 7`;**改文案只改 `.ftl`**(`commands-export-target-is-source` 为
  本轮新增),改完跑 `cargo test -p aimio-i18n`。
- **体量**:源文件 600 行上限;设计稿 ≤500 行/篇;账本 ≤300 行/篇。
- **分层红线**:cpui 只在 `aimio-app`;网络只在 translate/update(HTTP 唯一 ureq);禁 tokio。
  **原文边界**:原文仅由「保存」写回(导出已有守卫)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Git Bash 执行)。
