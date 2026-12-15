# Phase 5 / W1-W3：i18n 迁移到 cpui Fluent

- 状态：已实施（2026-12-16；见 [report](report.md)）
- 日期：2026-12-15
- 关联：[phase-5 合同](../../plans/phase-5-i18n-theme.md) ·
  [research/14](../../research/14-reading-layout-scroll-i18n-theme.md) §2.7 ·
  cpui `i18n.md`（路径见 `local/paths.md`）

## 背景

现状是两套并行机制：

- `aimio-i18n`：自研零依赖穷举 `Text` 枚举 + `tr` / `fill`，界面语言由
  `config.language` 驱动，`app.locale` 传入各渲染函数；
- cpui `Locale`：只用于框架内建文案（对话框、编辑菜单、日历），由 `Options::locale` /
  `ui.set_locale` 切换。

未使用 cpui `i18n` feature 的 Fluent 机制。后果：语言列表写死中/英；没有变量/复数/属性/
回退；语言切换要同时改 `config.language`、`app.locale`、`ui.set_locale`；逻辑层
（`aimio-translate`）直接依赖界面文案表，无法独立本地化。

## 目标

- 启用 cpui `i18n` feature，界面与框架文案统一由 `Translations` + `t!` 提供。
- 设置页语言列表来自 `cpui::i18n::languages()`，切换只调用 `ui.set_language(tag)`。
- 逻辑层不产出界面文案；`aimio-translate` 不再依赖 `aimio-i18n`（或只保留错误键）。
- 保留中/英两种语言，文案完整性由 `Translations::check()` 在测试中守住。

不覆盖：新增语言、RTL 布局镜像、运行时加载外部 `.ftl`（嵌入编译期文件）。

## 方案

### D1 文件与安装

目录（`aimio-app` crate 根，`include_str!` 相对源文件）：

```text
crates/aimio-app/locales/
├─ zh-CN/
│  ├─ app.ftl        # 顶栏/菜单/空态/状态栏/快捷键等
│  ├─ settings.ftl   # 设置页
│  ├─ document.ftl   # 阅读/目录/翻译视图/代码块/图片/表格提示
│  └─ errors.ftl     # provider/文件/配置错误
└─ en-US/
   └─（同文件集）
```

`app/i18n.rs`（薄封装）：

```rust
pub(crate) fn translations() -> cpui::i18n::Translations {
    cpui::i18n::Translations::new()
        .add("zh-CN", include_str!("../../locales/zh-CN/app.ftl"))
        // … settings/document/errors
        .add("en-US", include_str!("../../locales/en-US/app.ftl"))
        // …
}
```

- **源语言 = zh-CN**（产品主语言；缺失文案回退中文），`en-US` 第二。
- `boot::run()` 在 `cpui::run` 之前调用 `translations().install()`；`install` 会按用户
  首选语言选择已安装语言，并让框架文案跟随。
- 删除 `Options::locale(...)` 手动设置（安装后由 `Translations` 统一管理）；`ui.set_locale`
  不再在设置页调用。
- 配置里的语言只保存 tag（`String` 或枚举映射），启动时不直接 `set_locale`；若用户配置
  的语言与安装协商结果不同，在首帧调用 `ui.set_language(&config.language)`。

### D2 逻辑层解耦

三处耦合，按顺序拆：

1. **`ProviderError::message(locale)`**：删除 `message` 与 `aimio-i18n` 依赖；保留结构化
   `ProviderError`（`Cancelled` / `NotConfigured { detail }` / `Status { code, reason }` /
   `Http` / `Protocol` / `Unsupported`）。`Display` 用英文或错误码（日志用）。UI 层用
   `t!` 映射，例如 `t!("errors.provider.status401")`，`detail` 作为变量。
2. **`aimio-translate::view` 的占位文案**：`render_blocks` 目前把 `Untranslated` /
   `TranslateThis` 文案写进 Markdown。改为返回结构化行（例如 `ViewRow { source, translated:
   Option<String>, pending: bool }`），或保留 Markdown 但用固定占位 token，由 UI 层替换为
   `t!` 文案后再解析。推荐前者：逻辑层只负责内容，不产出界面文案。
3. **`FreeSource::label(locale)`**：品牌名（Microsoft/Google）本不需要翻译；改为
   `display_name()` 固定品牌名，设置页直接显示；若需要本地化说明，由 UI 层 `t!`。

完成后删除 `aimio-i18n` crate 及其依赖（`aimio-translate` 的 `Cargo.toml`、根 workspace
成员、架构文档与 standards/01 表同步）。若第 2 步超出本次预算，允许临时保留
`aimio-i18n` 仅作为逻辑层占位字符串常量，并在 report 登记删除待办；界面文案仍不得使用它。

### D3 调用点迁移

- `app.tr(Text::X)` → `t!("area.key")`；需要 `String` 的地方 `.to_string()`；需要参数用
  Fluent 变量（`t!("errors.read", path = display)`），删除 `fill(template, args)`。
- 枚举驱动文案（菜单、快捷键、设置分区）改为「枚举 → 静态 id」的 `match`，再 `t!`；
  不再保留两份文案表。
- 复数/数量文案用 Fluent `{ $count -> [one] … *[other] … }`（例如字数/行数、翻译进度）。
- 工具提示、无障碍名（`.aria_label`）、图片 alt 一并迁移（官方 `i18n.md` §3 注意事项）。
- 机械迁移按文件分批提交：shell → settings → workspace → preview/translate → 其他。

### D4 配置迁移（schema v7）

- `Language` 枚举保留并映射 tag（`ZhCn ↔ "zh-CN"`、`EnUs ↔ "en-US"`），避免对外 schema
  大改；新增语言时再加变体。旧配置值不变。
- 若选择直接存 `String` tag，需 v7 迁移把旧枚举值转 tag，并处理未知 tag（回退系统语言）。
- 语言切换只写 `config.language` + `ui.set_language(tag)` + `save_config`；不再写
  `app.locale`。

### D5 测试

- `translations_are_complete`：`assert_eq!(translations().check(), Vec::<String>::new())`。
- 语言切换：一个测试函数内依次 `install` → `set_language("en-US")` → 断言关键文案 →
  `set_language("zh-CN")` → 断言；避免并行测试共享全局 catalog 互相覆盖。
- 结构化解耦：`aimio-translate` 测试改为断言错误变体/字段，不再断言本地化字符串。
- 迁移后全仓 grep `aimio_i18n` 应为 0（或仅剩明确登记的临时逻辑层常量）。

## 数据与接口

```rust
// boot.rs
cpui::i18n::Translations::new().add(...).install();
// 首帧
ui.set_language(config.language.tag());

// 任何渲染处
ui.text(t!("settings.language"));
ui.text(t!("errors.provider.status", code = 429));
```

- 语言列表：`cpui::i18n::languages()`；显示名映射：
  `"zh-CN" → "简体中文"`、`"en-US" → "English"`（各语言自身名称，不翻译）。
- `app.locale` 字段删除；文档内容语言/译文目标语言不受影响（`aimio-translate` 的
  `target_language` 配置仍独立）。

## 验收

- A1：`check()` 为空。
- A2：中/英切换后应用与框架文案同帧一致；重启保持。
- A3：语言列表来自官方 `languages()`。
- A7：旧配置读入不丢字段。
- 回归：`cargo test --workspace --locked` 全绿；`aimio-translate` 测试不再依赖本地化文案。

## 风险

| 风险 | 缓解 |
|---|---|
| Fluent 全局 catalog 在并行测试中互相影响 | 语言相关测试集中在一个函数；不并发切语言 |
| 文案调用点数量大、易漏 | 分批迁移 + 全仓 grep `aimio_i18n` + `check()` |
| Fluent 语法错误只在运行时暴露 | `Translations::check()` 纳入门禁测试；`.ftl` 文件小步提交 |
| `view.rs` 重构影响译文行数据 | 先改结构化行，再改 phase-4 的译文渲染；两阶段顺序保证 |
| 删除 crate 影响根 workspace/文档 | 用 `rg aimio-i18n` 全仓清单逐项清理，最后提交独立 commit |
