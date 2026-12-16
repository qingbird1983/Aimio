# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**审计 16 全仓健康审查 + 全部 20 项修复**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1~7 完成;**Q-142 待所有者实机复验**(ArcMD README 正文
  显示/打开卡顿/列表比例,见下「未决问题」);**Q-143 审计 16 修复已完成(AI 自检 passed)**。
- 审计报告:`docs/design/research/16-ponytail-audit-2026-12-16.md`(四路并行深审+逐条实证;验证上轮
  1556061 的 20 项修复中 19 项真实落地)。
- 本轮修复(全部 20 项 + 低危备忘,详见 CHANGELOG「审计 16 全部 20 项修复」与 Q-143 行):
  - **Must×3**:缩略远程图会话内存无界(→`RemoteImages` 64MB 字节预算 + oversized 槽 + tick-LRU);
    转场接棒 intent 被帧首 poll 静默丢弃(→`pending_handoff` 接棒槽;cpui `pressed()` 是 held 语义,
    释放帧不再重登记);「导出到」可静默覆盖原文(→`export_now` 拒绝 target==document_path + i18n 文案)。
  - **Should×13** 要点:mermaid 折行/TeX 长段落 O(n²)→线性/段落缓存;worker panic→catch_unwind 转失败;
    面包屑每帧 2+N 次 canonicalize→`(path, workspaces)` 键缓存;缩略单块预算(`CodeCtx.max_code_lines=24`
    /`max_table_rows=12`);行内 HTML 入 HtmlCache(穿参链 md_inline→html/table);SSRF 校验去 `cfg!(test)`
    后门改注入 + 保留段补齐;`ImageCache` 挂 App/ThumbStore(不再依附 ui locals 声明位置);代理 host
    字符白名单 + userinfo 白名单(userinfo 是既有合法形态 socks5h://user:pass@…,勿删);远程图下载在飞
    上限 4(`Arc<AtomicUsize>` 线程侧自减);mtime 校验每秒节流 + 快照只收集首屏行;layout 转场断言单帧化;
    lexer 4 槽负缓存 + angle/link/interp 行级负缓存(只在「行内无收尾字符」全行事实上置位)。
  - **Nice×4 + 备忘**:SVG polyline 预算前置/CSS 规则上限 500/类成员上限 200;SSE 错误样本截断;
    清扫下探一层子目录;重命名不双扩展;跨 crate 去重(`apply_proxy` 单一真源在 update、`CancelToken`
    下沉 config、`read_json_limited` 合并、`folder_docs_from_walk` 合一);remove_workspace 清译文缓存;
    microsoft 按 escape 后长度分批;`node_has_image` 传真 dark;缓存键 String→u64 哈希;aria 样本截断
    (`md_view::quoted_head`);DNS rebinding 注释记录在案。
- 新增回归测试 16 个(路径:`remote_image_tests`/`openai_tests`/`transition.rs`/`layout.rs`/
  `thumb/state.rs`/`mermaid/layout.rs`/`inline_tests.rs`/`highlight/mod.rs`/`svg/tests.rs`/
  `atomic.rs`/`config/proxy.rs`/`translate_export.rs`/`file_ops.rs`)。

## 上轮完成了什么(3~5 条)

- 审计 16:四路并行深审(缩略新代码/渲染管线未查区/网络链路/app 外围),20 项编号发现 + 8 项低危备忘,
  全部逐条实证后落盘 research/16 并提交(058a6cb)。
- 全部 20 项 + 备忘修复完成;新增回归测试 16 个。
- 门禁:workspace 全量测试(约 480 个)/fmt/clippy -D warnings/check-size/check-secrets 全通过。

## 下一步(下会话从这里开工)

1. **Q-142 实机复验**(仍未做):ArcMD README 打开/缩略正文/列表比例/点击图片区;通过后关行。
2. **Q-143 建议实机目测一次**:转场方向/锚点(真实鼠标连点)、面包屑、宫格滚动流畅度——修复有回归
   测试与 AI 自检,但转场视觉类按 standards/10 建议所有者目测。
3. 债务清点:roadmap §3 backlog;`briefs/` 100 超软上限、`tmp/` 202 个(本地目录,所有者自定)。
4. 无待办 Phase;新工作从 backlog 或所有者指令领任务。

## 未决问题

- Q-142 的「带图片文档正文整段不显示」仍未复现(离屏 replay 多布局均正常);复验若再现请记录
  窗口布局/主题/时机。
- layout.rs 曾在全量并行首跑失败 1 次(间歇;已三连跑+二跑全过)。转场断言已单帧化,若仍偶发,
  下一步是 Harness 虚拟时钟。
- 既有框架限制续:cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、`Switch` 硬切;滚轮滑行
  手感;阅读固定像素不随系统文本缩放。
- 门禁提醒(`check-size` 非阻断):`briefs/` 100、`tmp/` 202,均属本地目录。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **审计修复的脆弱点**:`RemoteImages` 预算在 `insert_ready_with_budget`(测试可注入小预算);
  `apply_proxy` 现由 `aimio-update` 提供(translate 依赖 update,勿再复制);`CancelToken` 在
  `aimio-config`(两网络 crate 都 re-export);SSRF 校验经 `fetch_with_limit(..., &validate)` 注入,
  mock 测试传放行闭包、真拒绝路径在 `validate_public_url` 单测。
- **缩略模块**:逻辑都在 `gallery/thumb/`(`scale/state/render`);行数预算在 `CodeCtx.max_code_lines`
  /`max_table_rows`(正文恒 None);`ThumbStore.images` 是缩略本地图缓存(正文在 `App.image_cache`)。
- **缓存纪律**:新缓存一律「显式状态挂 App/会话结构」而不是 ui locals(转场捕获/列变会打空);
  键用 u64 内容哈希,不用 String(每帧 lookup 分配);段落/HTML 缓存同 HtmlCache 模式。
- **转场**:`pending_handoff` 槽必须在 poll 的 None 分支/reduce_motion/cancel_snapshot 清空;
  新增意图路径若绕过 poll 存槽,接棒会读到旧规格。
- **cpui 陷阱**(延续):disabled 不禁 selectable/canvas 命中(P-028);`children_with_response` +
  `.overflow_hidden()` 响应矩形高度归零(P-024);`overflow_hidden` 需显式 `.w/.h`(P-027);
  `rich_text` 对齐需 `.w_fill()`(P-019)。
- **配置 v7**:`FORMAT_VERSION = 7`;**改文案只改 `.ftl`**(本轮新增 `commands-export-target-is-source`),
  改完跑 `cargo test -p aimio-i18n`。
- **体量**:源文件 600 行上限;设计稿 ≤500 行/篇;账本 ≤300 行/篇(research/16 为 233 行)。
- **分层红线**:cpui 只在 `aimio-app`;网络只在 translate/update(HTTP 唯一 ureq);禁 tokio。
  **原文边界**:原文仅由「保存」写回(导出已加守卫;翻译只写缓存/派生文件)。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`(Git Bash 执行)。
