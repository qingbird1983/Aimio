# Phase 5 / W1-W3：i18n 迁移到 Fluent catalog（对齐 Winc/plinth 格式）

- 状态：已实施（2026-12-16；见 [report](report.md)；决策见 [ADR-0008](../../adr/ADR-0008-i18n-crate-aligned-with-winc-plinth.md)）
- 日期：2026-12-15（2026-12-16 修订：由 cpui Fluent 改为自建 crate）
- 关联：[phase-5 合同](../../plans/phase-5-i18n-theme.md) ·
  [research/14](../../research/14-reading-layout-scroll-i18n-theme.md) §2.7 ·
  参考实现 `Winc/crates/winc-i18n`、`plinth/crates/plinth-i18n`（路径见 `local/paths.md`）

## 背景

原状是两套并行机制：

- `aimio-i18n`：自研零依赖穷举 `Text` 枚举 + `tr` / `fill`，界面语言由
  `config.language` 驱动，`app.locale` 传入各渲染函数；
- cpui `Locale`：只用于框架内建文案（对话框、编辑菜单、日历），由 `Options::locale` /
  `ui.set_locale` 切换。

上一轮曾按 ADR-0005 切到 cpui `i18n` feature 的 `Translations`。所有者要求界面文案
按同机参考项目 **Winc / plinth** 的格式组织：独立 i18n crate、按区域拆 `.ftl`、
`t!` 宏返回 `&'static str` / `String`、显式 `Locale` 与 `LocaleChoice`。ADR-0008 取代
ADR-0005。

## 目标

- 独立 `aimio-i18n` crate：Fluent catalog 编译期嵌入，`locales/<tag>/<区域>.ftl`。
- 文案 id 统一 `<区域>-<kebab-case>`；区域文件按 common/menu/workspace/editor/preview/
  settings/commands/errors 划分。
- `t!("id")` 返回 `&'static str`；`t!("id", name = value)` 返回 `String`；
  动态 id（菜单/快捷键/模型商）用 `aimio_i18n::tr(id)`。
- 语言选择 `LocaleChoice { Auto, Fixed(Locale) }`；Auto 跟随系统首选语言。
- 逻辑层不产出界面文案；`aimio-translate` 不依赖 i18n crate。
- 保留中/英两种语言；两语言 id 与变量一致性由 crate 测试守住。

不覆盖：新增语言（流程见 crate README）、RTL 布局镜像、运行时加载外部 `.ftl`。

## 方案

### D1 crate、目录与宏

```text
crates/aimio-i18n/
├─ locales/
│  ├─ zh-CN/{common,menu,workspace,editor,preview,settings,commands,errors}.ftl
│  └─ en-US/（同名文件）
├─ src/lib.rs      bundle / lookup / format / Slot / tr / t!
├─ src/locale.rs   Locale（COUNT/ALL/SOURCE/FALLBACK/tag/native_name/matching/system）
│                  LocaleChoice（ALL/resolve/key/from_key）
├─ src/catalog.rs  FILES + include_str! 各语言文件
├─ src/tests.rs    id 集合/变量一致性、切换行为
└─ build.rs        locales/ 变动时重新编译
```

- 源语言 zh-CN；缺消息回退源语言，再缺返回 id。
- 平台分支 `{ $platform -> [windows] … *[other] … }`（`PLATFORM` 常量）；
  数量文案用 Fluent 复数选择（如 `workspace-gallery-item-count`）。
- `Slot` 按语言缓存无参消息，首次查表后零开销；`tr` 对动态 id 做同样的按语言缓存。

### D2 逻辑层解耦（延续 ADR-0005 的成果）

1. `ProviderError` 只保留结构化变体；`Display` 用英文供日志。UI 用
   `crate::i18n::provider_error` 映射 `errors-*` 文案。
2. `aimio-translate::view` 不产出界面文案：未译提示用
   `UNTRANSLATED_TOKEN` / `TRANSLATE_THIS_TOKEN`，UI 渲染前替换。
3. `FreeSource::display_name()` 固定品牌名。

与参考项目不同：逻辑层不直接引用 `t!`。

### D3 调用点

- 渲染处统一 `aimio_i18n::t!` / `tr`；`App::tr` 与 `Text` 枚举删除。
- 枚举驱动文案（菜单项、快捷键、模型商）改为「枚举 → 静态 id 字符串」再 `tr`。
- 参数用 Fluent 变量（数字直接传，复数按 Fluent 选择）；删除自研 `fill`。

### D4 配置

- `config.language: LocaleChoice`，序列化为 `auto` / `zh-CN` / `en-US`；默认 `auto`。
- 旧配置的 `zh-CN` / `en-US` 原样读入为 `Fixed(..)`；未知值回退 `auto`。
- 切换：`aimio_i18n::set_locale` + 写配置；cpui 框架文案经
  `Options::locale`（启动）/ `ui.set_locale`（运行时）同步。

### D5 测试

- crate 内：两语言 id 集合一致、每条消息变量一致、`t!`/`tr` 与切换。
- app 集成：`tests/i18n.rs` 验证依赖接入与切换。
- 离屏入口固定中文（`offscreen` 的 Config 显式 `Fixed(ZhCn)`），避免随机器语言漂移。

## 数据与接口

```rust
// 启动
let locale = aimio_i18n::LocaleChoice::from_key(&config.language_key).unwrap_or_default().resolve();
aimio_i18n::set_locale(locale);
Options::locale(cpui_locale(locale));

// 任何渲染处
ui.text(t!("settings-language"));
ui.text(t!("commands-translate-progress", done = done, total = total));
ui.menu_item(aimio_i18n::tr(entry.label));
```

## 验收

- A1 两语言 id/变量一致（crate 测试）。
- A2 中/英切换后应用与框架文案同帧一致；重启保持。
- A3 语言列表来自 `LocaleChoice::ALL`（Auto + 各语言原写法）。
- A4 Auto 跟随系统首选语言。
- A7 旧配置 `light`/`dark`、`zh-CN`/`en-US` 读入不丢字段。

## 风险

| 风险 | 缓解 |
|---|---|
| 两语言漏译 | crate 测试比对 id 集合与变量；缺消息回退源语言 |
| `.ftl` 语法错误只在运行时暴露 | crate 测试解析所有文件；`build.rs` 监听目录 |
| 文案 id 改名漏改调用点 | 全仓 grep 旧 id；编译 + 集成测试 |
| 动态 id 缓存泄漏 | 只增不减、数量有限（菜单/快捷键/模型商） |
| cpui 框架文案与自建 catalog 不一致 | 切换时同时 `ui.set_locale`；两边语言集合一致 |
