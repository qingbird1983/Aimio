# Phase-5 阶段进度报告

- 日期：2026-12-16
- 本阶段目标（一句话）：把界面/框架文案统一到 cpui Fluent，把主题切换统一到官方 themes/Appearance。

## 完成了什么

### i18n：自研枚举 → cpui Fluent

- **文案唯一真源**：`crates/aimio-app/locales/{zh-CN,en-US}/app.ftl`（源语言 zh-CN，
  390 条），由原 `aimio-i18n` 表一次性生成后删除旧表；代码统一 `cpui::t!("Id", name = value)`。
- **安装与切换**：`boot::run` 与离屏入口都调用 `i18n::translations().install()`；
  首帧 `ui.set_language(config.language.tag())`；设置页语言列表来自
  `cpui::i18n::languages()`，切换只调 `ui.set_language(tag)` + 保存配置。
- **逻辑层解耦**：
  - `ProviderError` 删除 `message(locale)`，只保留结构化变体；`Display` 用英文供日志，
    UI 用 `i18n::provider_error` 映射 `.ftl`。
  - `aimio-translate::view` 不再产出界面文案：未译提示改为 `UNTRANSLATED_TOKEN` /
    `TRANSLATE_THIS_TOKEN`，UI 在渲染前替换（流式更新同样经过 `localize_row`）。
  - `FreeSource::label(locale)` → `display_name()` 固定品牌名。
- **crate 删除**：删除 `crates/aimio-i18n` 与全部 Cargo 依赖；`aimio-translate`、
  `xtask`、`aimio-app` 不再引用；根 `AGENTS.md`、standards/01、架构文档同步。
- **测试守住**：
  - `translations_are_complete`：`Translations::check()` 为空。
  - `tests/i18n.rs`（独立进程）：`languages()` 顺序、en-US/zh-CN 切换后关键文案。

### 主题：官方 themes + Appearance

- 启动 `Options::themes(light, dark)` + `Options::appearance(config.theme)`；
  `config.theme` 增加 `system`（新用户/缺字段默认），设置页三档，运行时 `ui.set_appearance`。
- `reduce_motion` 同时重建亮/暗两套主题；阅读区明暗统一取 `ui.theme().is_dark()`。
- 旧配置 `light` / `dark` 原样读入，行为不变。

## 未完成

- **实机验收**：语言切换、系统亮暗跟随、150% 文本缩放下的表格/固定间距走查。
- 文案仍集中在一个 `app.ftl`（约 390 行）；后续若继续增长再按区域拆文件。
- `app.locale` 仍保留：宫格卡片缓存的「语言变化 → 重建」键，不再参与取文案。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 `check()` 为空 | passed | `translations_are_complete` |
| A2 中/英切换同帧一致、重启保持 | 单测 passed / 实机 not run | `tests/i18n.rs`；`ui.set_language` 同步框架文案 |
| A3 语言列表来自官方 `languages()` | passed | 设置页按 `Language::from_tag` 映射 |
| A4 系统外观跟随 | 代码完成 / 实机 not run | 需切 Windows 亮暗目测 |
| A5 文本缩放 | 部分 passed | 字号/行高随 cpui 缩放；固定间距与表格需目测 |
| A6 减少动效 | 单测 passed / 实机 not run | 两套主题 `motion=0` |
| A7 迁移兼容 | passed | 旧 light/dark 不变；system 字面量测试 |
| A8 `aimio-translate` 不依赖文案 | passed | crate 删除后全 workspace 编译 |
| A9 全量回归 | passed | `cargo test --workspace --locked` 全绿 |

## 体量核对

- 删除：`crates/aimio-i18n`（lib/zh/en，约 1,300 行）、`ProviderError::message`、全仓 `fill` 文案调用。
- 新增：`crates/aimio-app/src/i18n.rs`（安装 + 错误映射 + `check` 测试）、
  `locales/{zh-CN,en-US}/app.ftl`、`tests/i18n.rs`。
- 修改：全部 `app.tr(Text::X)` → `t!("X")`；若干渲染 helper 的 `label: &str` → `impl Display`。
- 门禁：`cargo test --workspace --locked`、fmt、clippy `-D warnings`、check-size、check-secrets 全绿。

## 已知问题与风险

- **后台线程取文案的时点**：设置页探测在后台线程调用 `provider_error`，文案按错误产生时的
  语言生成；错误显示时若语言已切换，仍是旧语言。概率极低，登记为已知限制。
- **`.ftl` 语法错误只在运行时暴露**：已用 `check()` 纳入门禁；改文案后必须跑测试。
- **离屏截图与测试**依赖 `install()`：`boot::offscreen` 已安装，后续新增离屏入口不要绕过。
- 150% 文本缩放下的阅读固定像素（页边距、表格行高）尚未逐项核对。

## 下一步

1. 所有者实机验收 A2/A4/A5/A6（语言切换、系统外观、150% 缩放、减少动效）。
2. 视觉走查设置页语言/主题三档的长英文文案是否截断。
3. Phase-5 收尾后更新 roadmap 为已验收。
