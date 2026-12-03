# P-005-配置主题多语言与-bench-实测

- 日期：2026-12-04（Q-008 轮）
- 环境：gpui-kit 0.12 / `loommd-config` / `loommd-i18n` / `xtask bench` / Windows / release 真机

## 坑 1：主题切换是全局的，入口 `Theme::change`

- 事实：`gpui_kit::component::Theme::change(mode, None, cx)`（`crates/component/src/theme/mod.rs:419`）
  第二个 `window` 参数被忽略——它内部 `cx.refresh_windows()` 刷新所有窗口，组件在 render 里读
  `cx.theme()` 即自动变色，**不需要手动 notify**。
- `gpui_kit::init(cx)` 默认硬编码亮色（`theme/mod.rs:36-42`），不跟随系统；要跟随得自己用
  `ThemeMode::from(WindowAppearance)`（已记 backlog）。
- `Context<'a, T>` 实现了 `DerefMut<Target = App>`（`gpui-pre-0.3.15/src/app/context.rs:33`），
  所以在按钮回调里可以直接把 `cx` 传给要 `&mut App` 的函数。
- 坑：不要用 `Theme::global_mut` 编辑（不同步 tokens、不刷新窗口），要用 `Theme::update` / `change`。

## 坑 2：主题 token 驱动，硬编码色值切换后必残留

- gpui-kit 文档明令禁止在应用代码里写死 hex / rgb（`website/docs/coding-guides.md:439-441`）。
- 本项目全部走 `cx.theme().*`，实测明暗切换无裸色残留。
- 预防：新写 UI 一律读 token，不引入字面色。

## 坑 3：`Language` 命名冲突

- 现象：`gpui_kit::component::highlighter::Language`（编辑器语法）与 `loommd_config::Language`
  （界面语言）同名，同一模块导入报 E0252。
- 修复：配置侧改名导入 `Language as UiLanguage`（保留 gpui-kit 的语义不动）。

## 坑 4：check-size 的 600 行上限会阻断收尾

- 现象：i18n 接入后 `app.rs` 到 634 行，`scripts/check-size` 报 FAIL 阻断提交。
- 修复：把启动与配置（参数解析 / 配置读取 / provider 构建 / 文档载入 / 窗口标题）拆到 `boot.rs`
  （165 行），`app.rs` 降到 490 行。
- 预防：改动前先看 `wc -l`；单文件接近 600 行时按职责拆模块，不要等门禁拦。

## 坑 5：bench 必须跑 release，预算不能为了通过而改

- 现象：`cargo xtask` alias 原本是 `run -p xtask --`（debug）；bench 的预算按 release 设定，
  debug 数字会慢一个数量级，判定毫无意义。→ alias 固定为 `run --release -p xtask --`。
- **bench 实测暴露的真实缺陷**：10 万字文档 `parse` 约 138ms，而解析库原始调用 `to_mdast`
  单独就要约 144ms——瓶颈在 `markdown` 1.0.0 本身，自有 AST 构建几乎零额外成本。
  按一帧 16ms 预算判定为 FAIL。
- 结论：**bench 报 FAIL 不是判定 bug，是它该做的事**。不要为了让门禁变绿把预算改成实测值；
  正确处理是记 backlog + 风险，让 bench 持续作为回归信号。
