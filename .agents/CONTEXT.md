# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-06（会话主题：**Q-039 内置免费翻译源 + 翻译服务分段配置**）

## 当前状态（对照 roadmap 看板）

- **Q-039 ✅ 2026-12-06**：内置 Microsoft / Google 免费源；翻译页「翻译服务」分段
  （免费源 / 大模型）；免费源带彩色图标下拉 + 测试连接；模型分支 = 模型商 / 模型 /
  测试连接 / 关闭思考模式；「翻译默认模型」从模型页移走；config v5。
- **Q-038 🔄**：模型页四轮切片与打磨已完成；默认模型选择已移到 Q-039 翻译页。
  剩余：目录联动收尾（模型别名、按模型连通性、「从其他工具导入」按需）。
- **Q-037 ✅**：译文原地流式回填、按序、大纲标题同步译文。
- **Q-036 / Q-035（v1，被 Q-038 取代）/ Q-034 / Q-033 / Q-032 / Q-030 ✅**；
  Q-031 待手验；Q-027 待目测。
- 串行翻译基线：DeepSeek flash，6 个短单元 22.3s（2.7–5.2s/段）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-039）

- **config v5**：`translation_engine`（free/model）+ `free_translation`（记住免费源）+
  `default_model`（记住模型），三者独立。v1–v4 迁移：v4 有免费源 → free，否则有模型 →
  model，都空 → free；有模型的老用户行为不变。新装默认 free（开箱即用）。
- **免费源**：`loommd-translate/free/`：
  - `microsoft.rs`：Edge 匿名接口，POST JSON 字符串数组，HTML 转义/实体解码。
  - `google.rs`：`clients5.google.com` 词典协议，GET 每个 `q` 一段，按 UTF-8 字节切分。
  - `markup.rs`：Markdown 结构保护层。保留块前缀（标题 / 列表 / 引用）、表格管道与
    对齐行、行内代码 / URL / 链接目标 / HTML / 转义 / 行内数学；只送自然语言。
    纯标点并入上一段或原样保留；超长段按标点 / 空白切分。还原失败视为协议错误。
- **翻译页**（`settings_translation.rs` 重写）：
  - 第一行「翻译服务」+ segmented（免费源 / 大模型）；
  - 选免费源：只显示「翻译源」下拉（触发器与菜单项均带彩色服务商图标）+「测试连接」；
  - 选大模型：只显示「模型商」+「模型」+「测试连接」+「关闭思考模式」；无模型商时
    显示空态与「去模型页」，不再弹「配置无效」；
  - 测试结果行内显示（成功绿 / 失败红），切换引擎或服务时清空。
- **模型页**：删除「翻译默认模型」卡片；标题下加一行「模型商是翻译服务的基座；
  当前使用哪个在『翻译』页选择」。
- **运行时**：`free_source()` 按引擎返回；缓存 scope 免费 `free/<id>/fmt-v1`、
  模型沿用原 scope；`legacy_scope_model` 只在 model 引擎回退；启动与 `apply_provider`
  都按引擎构建。
- **测试连接**：免费源发 `Hello, world.` 短翻译；模型复用 `GET /models`（模型页的
  `test_provider` 保留，行内结果用 `test_current_model`）。
- **关闭思考模式**：绑定当前默认模型 `params.disable_reasoning`，立即重建 provider；
  默认关（不发送 `thinking` 字段，兼容不支持该字段的服务）。

## 验收证据（分级，不混用）

- **passed（真机，临时配置目录）**：
  - 空配置 → 翻译页默认「免费源」Microsoft（四色图标）；测试连接行内绿色
    「测试通过：你好，世界。」。
  - 切「大模型」无模型：空态 +「去模型页」，无错误弹窗；有模型时四行齐全。
  - 假 key 模型测试：行内红色「连接失败：API key 无效或已过期（HTTP 401）」。
  - 关闭思考模式打开后 `config.json` 写入 `"disable_reasoning": true`。
  - 免费源下拉 Microsoft / Google 均带彩色图标；Google 翻译短文档后标题 / 列表 /
    表格 / 行内代码 / 链接结构保留；缓存 scope `free/google/fmt-v1`。
  - 切模型再切回免费源，`free_translation` 与 `default_model` 都保留。
- **passed（单测）**：结构保护 10 条、Google 字节切分 2 条、Microsoft 实体 3 条、
  config v3/v4 → v5 迁移与往返 4 条。
- **passed（门禁）**：fmt、clippy `-D warnings`、`cargo test --workspace --locked`、
  check-size、check-secrets。
- **not run**：真实模型的翻译（只有假 key，验证到 401）；长文档整篇质量；免费源
  真实限流行为；macOS / Linux。

## 下一步

1. **所有者手验 Q-039**：分段切换手感、免费源翻译、测试连接、关闭思考开关。
2. Q-038 目录联动收尾（模型别名、按模型连通性、「从其他工具导入」按需）。
3. backlog：免费源并发 / 间隔与限流重试、更多免费源（腾讯证书修复后再评估）、
   按文档选择引擎。

## 坑与注意

- **腾讯 TranSmart 证书已过期**（本机 curl 也失败 `SEC_E_CERT_EXPIRED`），首期不内置；
  不要因为 wupage 有实现就照搬。
- **Google 匿名接口是 GET**：URL 长度有限，单段按 UTF-8 字节 ≤1600 切分；响应是
  `[["译文","en"]]`（也兼容纯字符串）。端点是非公开接口，可能随时变化。
- **免费源只能保证块结构**：行内强调（`**` / `*` / `_`）随文本送译，可能丢失；
  标题 / 列表 / 表格 / 代码 / 链接目标由模板保留。
- **segmented 的 `from` 是上一位置**：`seg_engine_from` 在切换前读取旧索引；首次挂载
  `from == to`，不播动画。别在切换后重算。
- **测试结果不能挂在分支末尾**：必须紧跟「测试连接」行，否则会跑到关闭思考开关之后。
- **模型为空时不要弹 `SettingsProviderInvalid`**：`apply_provider` 里 `model_missing`
  时静默清空 provider，页面空态已经说明原因。
- **新增 `DropdownOption` / `Leading`**：设置页下拉统一用它；带图标的下拉项与触发器
  都通过 `Leading::Free` 渲染，别在页面里另画一套。
- **免费源图标**：`microsoft.svg` 四色方块、`google.svg` 四色 G，已在
  `boot.rs::PROVIDER_LOGOS` 注册；`provider_logo.rs` 的 SLUGS / 别名表要同步。
- **自动化点击顶栏**：翻译按钮在 x≈1211（窗口内），不是火焰图标（x≈1175）；点错会
  触发输入法候选。验证 provider 逻辑优先用临时 example 直接调 `translate`，用完即删。
- **tmp 探针**：用完删 `tmp/q0*` 与临时 `APPDATA`。
