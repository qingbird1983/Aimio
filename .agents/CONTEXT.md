# 工作上下文交接卡

> 模板文件:每轮会话收尾**整体重写**本卡(覆盖式,不追加),≤ 150 行(规则见 `.agents/README.md`)。

- 更新:2026-12-16(会话主题:**Phase-5 完成并验收：i18n crate + 文字档位/图标规则**)

## 当前状态(对照 roadmap 看板)

- 治理级别:T2(标准)· 模板版本:v2.1。Phase-1/2/3/4/5 已验收。
- **Phase-5 已完成，所有者 2026-12-16 实机验收通过**：
  - **i18n 自建 crate**：`crates/aimio-i18n`（格式对齐 Winc/plinth）：
    `locales/{zh-CN,en-US}/{common,menu,workspace,editor,preview,settings,commands,errors}.ftl`；
    `t!` 无参返回 `&'static str`、带参返回 `String`，动态 id 用 `tr`；id 统一
    `<区域>-kebab-case`；`Locale` / `LocaleChoice`（auto / 固定语言）驱动切换。
  - **cpui 桥接**：关闭 cpui `i18n` feature；启动 `Options::locale`、运行时
    `ui.set_locale` 与 `aimio_i18n::set_locale` 同步；`app/src/i18n.rs` 只留语言应用与
    provider 错误映射。`App.locale` 仅给宫格「语言变化 → 重建」缓存键。
  - **逻辑层解耦**：`ProviderError` 结构化（英文 Display，UI 取 `errors-*`）；
    译文未译提示用 token（UI `localize_row` 替换）；`FreeSource::display_name`。
  - **主题**：`config.theme` 增加 System（默认）；`Options::themes` + `Appearance`；
    设置页三档；`reduce_motion` 同时作用于两套；阅读明暗取 `ui.theme().is_dark()`。
- 测试：`cargo test -p aimio-i18n`（两语言 id/变量、切换）+ app `tests/i18n.rs`；
  `cargo test --workspace --locked`、fmt、clippy `-D warnings` 全绿。
- **文字档位与颜色**（`docs/design/ui/typography.md` §1/§3）：四档字号
  （大标题 20 / 次标题 17 / 正文·小标题 13 / 说明 11）；颜色两档 `foreground`
  （标题与正文同档，靠字号分层）> `muted_foreground`（说明）。cpui 控件默认正文档。
- **图标规则**（`docs/design/ui/icon-system.md` §2）：默认浅灰、悬停/选中加深；
  icon-only 按钮、自绘侧栏开关/三点、设置页导航、文件树、侧栏「设置」与「返回」一致。
- Phase-5 报告：[specs/phase-5/report.md](../docs/design/specs/phase-5/report.md)。
- 已建每日 09:00 定时任务「cpui 新版本检查」：发现 crates.io 新版本时报告，不改 main。

## 上一轮完成了什么(3~5 条)

- 新建 `crates/aimio-i18n`（Fluent catalog，`t!`/`tr`、`Locale`/`LocaleChoice`、
  区域文件、`##` 分组、平台/复数），替换上一轮 cpui Fluent 方案。
- 旧文案按区域拆成 8 个文件，id 全部改为 `<区域>-kebab`；调用点统一 `t!`/`tr`。
- `aimio-config` 语言字段改 `LocaleChoice`（默认 auto）；设置页列表与切换、离屏固定中文。
- cpui `i18n` feature 关闭；启动/运行时通过 `Options::locale` / `ui.set_locale` 桥接。
- 门禁全绿：workspace check/clippy/test；crate 测试守住两语言 id/变量一致。

## 下一步(下会话从这里开工)

1. 下一阶段按 roadmap 规划推进；Phase-5 已移看板「已完成」。
2. 滚轮滑行偏涩（cpui 125ms glide 无惯性尾）backlog 仍在，需所有者决定是否改上游。
3. 收尾常规：重写 CONTEXT、门禁 + `check-size`/`check-secrets`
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

- **改文案只改 `.ftl`**：`crates/aimio-i18n/locales/<tag>/<区域>.ftl` 是唯一真源；
  不要建第二套文案表。id 用 `<区域>-kebab-case`，区域文件头用 `##` 分组。
  改完必须跑 `cargo test -p aimio-i18n`（语法、两语言 id/变量一致）。代码里用
  `aimio_i18n::t!`（无参返回 `&str`，带参返回 `String`），动态 id 用
  `aimio_i18n::tr(id)`。
- **语言切换**：`LocaleChoice` 存配置（`auto`/tag）；切换时
  `aimio_i18n::set_locale` + `ui.set_locale`（cpui 框架文案）一起做；
  `app.locale` 只给宫格缓存键用。
- **离屏测试固定中文**：`boot::offscreen` 的 Config 显式 `Fixed(ZhCn)`，避免随机器系统
  语言漂移；新增离屏入口保持这一约定。
- **离屏入口必须装 catalog**：`boot::offscreen` 已 `install()`；新增离屏/测试入口不要绕过，
  否则界面文案显示消息 id。
- **滚动容器结构**:不要把 `ui.scroll()` 套在居中/限宽容器里(官方 layout §9);滚动容器
  必须占满 pane,内容在内部限宽。
- **译文视图**:`RowWindow` + 阅读滚动容器;不要退回 `ui.list` 行内渲染表格。
- **文字档位**:界面文字四档（`docs/design/ui/typography.md` §1/§3）：大标题 20 /
  次标题 17 / 正文·小标题 13 / 说明 11；颜色两档 `foreground`（标题与正文同档，靠字号
  分层）> `muted_foreground`（说明）。cpui 控件默认取正文档（本地补丁），说明必须显式
  `.muted()`；标题不比正文更深，不要给某个页面单独发明颜色（vendor 时保留补丁，
  清单见 ADR-0007）。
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
