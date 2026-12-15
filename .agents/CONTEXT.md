# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-5 i18n Fluent 迁移 + 删除 aimio-i18n**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3/4 已验收。
- **Phase-5 代码完成，待所有者实机验收**：
  - **i18n Fluent**：文案唯一真源 `crates/aimio-app/locales/{zh-CN,en-US}/app.ftl`（390 条）；
    `boot::run` 与 `offscreen` 都 `i18n::translations().install()`，首帧 `ui.set_language`；
    代码统一 `cpui::t!("Id", name = value)`；设置页语言列表来自 `languages()`。
  - **逻辑层解耦**：`ProviderError` 去 `message(locale)`（结构化 + 英文 Display，
    UI 用 `i18n::provider_error`）；译文未译提示改 token（`UNTRANSLATED_TOKEN` /
    `TRANSLATE_THIS_TOKEN`，UI `localize_row` 替换）；`FreeSource::display_name`。
  - **`aimio-i18n` crate 删除**：workspace 成员、三个依赖方、文档表均已清；
    源码 grep `aimio_i18n` 为 0。`App.locale` 仅保留给宫格「语言变化 → 重建」缓存键。
  - **主题**：`config.theme` 增加 System（默认）；`Options::themes` + `Appearance`；
    设置页三档；`reduce_motion` 同时作用于两套；阅读明暗取 `ui.theme().is_dark()`。
- 测试：`translations_are_complete` + `tests/i18n.rs`（独立进程语言切换）；
  `cargo test --workspace --locked`、fmt、clippy `-D warnings` 全绿。
- Phase-5 报告：[specs/phase-5/report.md](../docs/design/specs/phase-5/report.md)。
- 已建每日 09:00 定时任务「cpui 新版本检查」：发现 crates.io 新版本时报告，不改 main。

## 上一轮完成了什么(3~5 条)

- 全量 `Text` 枚举 → `t!("Id")`；一次性生成 `.ftl` 后删 zh/en 文案表。
- `aimio-translate` 去文案依赖：错误结构化、视图 token、免费源品牌名；删 crate 与 Cargo 依赖。
- 设置页语言列表/切换改官方 `languages()` / `ui.set_language`；配置语言只保存 tag 映射。
- 清理 locale 死参数（`CodeCtx.locale`、md_image/mermaid/sidebar/窗口标题等）；
  helper 的 `label: &str` 放宽到 `impl Display`。
- 门禁全绿：workspace check/clippy/test；新增 `tests/i18n.rs` 语言切换用例。

## 下一步(下会话从这里开工)

1. **请所有者实机验收 Phase-5**：
   - 设置 › 通用 › 界面语言切 English，再切回中文：应用与框架文案应同帧一致，重启保持。
   - 设置 › 外观 › 主题「跟随系统」，切 Windows 亮/暗；再试亮色/暗色固定。
   - 系统文本缩放 150%：阅读区表格、页边距、设置页长英文是否截断。
   - 「减少动效」开关：主题过渡与阅读滚动动画都应关闭。
2. 验收通过后 roadmap Phase-5 移「已完成」；未通过项按 Q 修。
3. 滚轮滑行偏涩（cpui 125ms glide 无惯性尾）backlog 仍在，需所有者决定是否改上游。
4. 收尾常规：重写 CONTEXT、门禁 + `check-size`/`check-secrets`
   （Windows 用 `C:\Program Files\Git\bin\bash.exe`）。

## 未决问题

- 后台线程取文案的时点：设置页探测在后台线程调 `provider_error`，按错误产生时的语言
  渲染；显示时若已切语言仍是旧文案（概率低，已知限制）。
- 阅读固定像素（页边距/表格行高）不随系统文本缩放；150% 下裁切风险待实机看。
- 滚轮滑行手感：应用层 offset 已连续；cpui 内置 glide 约 125ms、无惯性尾。
- 译文行高估计首次滚动可能有偏差，终点校正/实测回填会收敛。
- 已知限制不变(roadmap §3.1):SVG/Mermaid/LaTeX 子集外、脚注多段、公式选中复制等。
- 发布外部条件:Q-098、CI 触发策略顺延;`.github/workflows/ci.yml` 未配。
- 框架/环境:cpui `ui.image` 转场首帧不渲染;目录停靠需窗口宽 ≥1660;`models.dev` 首次
  缓存为空;Switch 场景树行 press 不可达;每包 README 缺 app 与顶层入口。
- 本地目录既有提醒:`briefs/` 100(所有者自管)、`tmp/` 待清。

## 偏差登记(按 standards/04 §5 自毁式流程)

- 豁免:govern verify 残留断言报 .zcode 目录;理由:ZCode 工具本地产物(gitignore 已拦);
  解除条件:工具目录迁移或 govern 支持偏差登记;复查:2027-01-12。
- 不做:GPUI 特供 FPS HUD;Q-076 旧缓存布局迁移。

## 关键提醒(坑/规范变更/易错点)

- **改文案只改 `.ftl`**：`crates/aimio-app/locales/<tag>/app.ftl` 是唯一真源；不要再建
  枚举文案表或字符串常量。改完必须跑 `translations_are_complete`（`check()` 校验语法/
  缺键/变量一致性）。代码里用 `cpui::t!`，参数用 Fluent 变量（数字直接传，别再
  `.to_string()`）。
- **离屏入口必须装 catalog**：`boot::offscreen` 已 `install()`；新增离屏/测试入口不要绕过，
  否则界面文案显示消息 id。
- **语言切换**：只调 `ui.set_language(tag)` + 写 `config.language`；`app.locale` 只给
  宫格缓存键用，不参与取文案。
- **滚动容器结构**:不要把 `ui.scroll()` 套在居中/限宽容器里(官方 layout §9);滚动容器
  必须占满 pane,内容在内部限宽。
- **译文视图**:`RowWindow` + 阅读滚动容器;不要退回 `ui.list` 行内渲染表格。
- **cpui 依赖**:`Cargo.toml` 绝对 path 只在本机成立。推送远端前按 ADR-0007 vendor 快照
  (`third_party/cpui`);cpui HEAD `d4bfe12` 未推远端，crates.io 0.3.0 缺
  `focus_ring`/`open_context_menu_at`。
- **P-022**:清掉「跳过真实渲染」的开关后必须补 `request_repaint`;滚动条/动画手感只有
  实机目测。
- **看板防流水账**:路线图只记「要实现什么 + 完成情况/去向」。
- **体量**:源文件 600 行上限;设计稿 ≤500 行/篇;账本 ≤300 行/篇;合同 ≤300 行。
- **分层红线**:cpui 只在 `aimio-app`;网络只在 `aimio-translate`/`aimio-update`;
  HTTP 全仓唯一 ureq;禁 tokio。
- **许可**:plinth 适配保留 Apache-2.0 声明;Winc GPL 只读;`THIRD-PARTY-NOTICES.md` 入口。
- **收尾三件套**:重写 CONTEXT + 沉淀 pitfalls + `check-size`/`check-secrets`;提交授权:
  自测合格后主动 commit,推送/分支/PR/发布须所有者明确要求。
