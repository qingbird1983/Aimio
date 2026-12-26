# 方案：Phase 24 Q-204-C 颜色 token 守卫——界面裸色值收口到 token / 主题 owner

- 状态：实现完成、门禁通过，所有者 2026-12-26 实机验收通过；安装版未重建（所有者要求暂不构建，0.1.0 未升）；自验见 §6
- 日期：2026-12-26
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3.1/§4 · [组件标准 §6/§10](../ui/component-standards.md) · [Q-204-B 方案](phase-24-q204-motion-outlet.md)
- 何时读：接手 Q-204-C（颜色 token 守卫）的实现、验收或后续 Q-204 余项时

## 1. 目标

把界面层剩余三处手写 `Color::hex` 裸色值（图片灯箱遮罩/前景、查找当前命中色）收口到 token / 主题 owner 文件，并加结构守卫禁止页面/控件再手写 `Color::hex` / `Color::rgb` / `Color::rgba`，让组件标准 §6「颜色只经 theme / token」从纸面规则变成可执行门禁。

- 给谁用：Aimio-MD 全部用户（亮暗主题一致、可维护性）与后续协作者（新增控件不再散落裸色）。
- 解决什么问题：组件标准 §6 已规定页面/控件禁止 `Color::hex`，但 `preview/lightbox.rs`（遮罩 `0x000000` α0.78、前景 `0xffffff`）与 `editor/find_replace.rs`（当前命中 `0xfab818`）仍各自定义裸色；§10 的「颜色 token 守卫」一直挂在待补清单，没有执行器。

## 2. 范围

### 做

- **`ui/tokens.rs`**：新增 `lightbox_scrim()`（`0x000000` α0.78）与 `lightbox_fg()`（`0xffffff`），作为图片灯箱遮罩/前景的唯一出口。
- **`preview/lightbox.rs`**：删本地 `MASK` / `MASK_ALPHA` / `OVERLAY_FG` 与 `scrim()` / `overlay_fg()`，改调 `tokens::lightbox_scrim()` / `tokens::lightbox_fg()`；去掉 `Color` import。
- **`preview/document_theme.rs`**：新增 `pub(crate) const FIND_HIGHLIGHT_CURRENT: Color = Color::hex(0xfab818)`（文档内容区查找当前命中实色，亮暗同色，观感对齐原版内置搜索）。
- **`editor/find_replace.rs`**：删 `HIGHLIGHT_CURRENT` 与 `Color` import；`editor/view/paint.rs`、`richtext/find.rs`、`richtext/tests_m1a.rs` 改引 `document_theme::FIND_HIGHLIGHT_CURRENT`。
- **`tests/structure_guard.rs`**：新增 `ui_colors_come_from_tokens`——扫描 `src/**/*.rs`（跳过 `tests*.rs` / `*_tests.rs` 测试文件与注释行），禁止 `Color::hex(` / `Color::rgb(` / `Color::rgba(`；白名单 = `ui/tokens.rs`、`ui/provider_logo.rs`、`preview/document_theme.rs`、`preview/diagram_theme.rs`、前缀 `gallery/card/`（既有定稿装饰例外）。
- **文档同步**：组件标准 §6/§10、动效标准 §3/§6 过期项、roadmap、CHANGELOG、CONTEXT。

### 不做（明确排除）

- 不改任何颜色值/透明度/观感（逐字搬移）；不改亮暗主题行为。
- 不做 SideSheet、`glide` 高亮/光标、组件阶梯评估、截断 tooltip / `aria_label` 守卫（留 backlog）。
- 不把 `Color::hex` 守卫扩到 `gallery/card/*` 与品牌/主题 owner（既有定稿装饰例外，留档）。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 界面色归 token | 灯箱遮罩/前景进 `ui/tokens.rs`（亮暗同色，与 `row_fills` 同处） | 界面控件色唯一出口，页面不再自带裸色 |
| 文档内容色归主题 | 查找当前命中色进 `preview/document_theme.rs`（文档内容区色板 owner） | 查找高亮是文档内容区颜色，与阅读色板同源 |
| 守卫白名单最小 | 只留 token / 主题 / 品牌 / 既有定稿装饰 owner；测试文件跳过 | 与组件标准 §6 白名单逐项对应，不误伤测试断言 |
| 行为保持 | 色值、alpha、使用点不变，仅换引用 | 视觉零变化，风险低 |

## 4. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| Q-204-C | 三处裸色收口到 token/主题 owner + `ui_colors_come_from_tokens` 守卫 | 结构守卫 + 相关单测 + 全量门禁 + 所有者实机目测 | [roadmap §1](../roadmap/00-roadmap.md) |

## 5. 验收方式

- [x] C1 图片灯箱遮罩/关闭图标/缩放条/说明文字观感与改前一致（亮暗）。
- [x] C2 富编辑与源码查找当前命中色与改前一致。
- [x] C3 结构守卫 `ui_colors_come_from_tokens` 通过；页面/控件再写 `Color::hex` 即失败。
- [x] C4 全量门禁（fmt、clippy、test、check-size、check-secrets）通过（数字见 §6）。
- [ ] C5 所有者实机目测通过后重建安装版（0.1.0 未升）——所有者 2026-12-26 要求暂不构建，留待后续统一重建。

## 6. 实现落点与自验

- 测试：`tests/structure_guard.rs` 13 条通过（含新增 `ui_colors_come_from_tokens`）；`preview::lightbox` 4 条、`--lib find` 14 条、`--lib lightbox` 4 条通过。
- 门禁：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过；`cargo test --workspace --locked --offline --no-fail-fast` 首轮全量并行 5 条 layout 失败（full_width / editor_context_menu / outline_panel / outline_trigger / gallery_hover，与 Q-204-B 同类偶发），单跑 `-p aimio-app --test layout` 55 通过；合计 **1247 通过 0 失败 1 ignored**（107 targets）；`scripts/check-size` 通过（既有 briefs/tmp 2 项提醒）；`scripts/check-secrets` 通过（370 文件）。
- 静帧 `shot` 不适用（颜色值逐字搬移，末帧与改前一致）。

## 7. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 守卫误伤测试断言 | 风险 | 跳过 `tests*.rs` / `*_tests.rs`；白名单与组件标准 §6 对齐 |
| 后续新增裸色绕过 | 风险 | 守卫禁止页面/控件 `Color::hex` / `rgb` / `rgba`，新增色必须进 token/主题 owner |
| 全量并行偶发失败 | 已知 | 见 roadmap §3.1 测试债务 |
