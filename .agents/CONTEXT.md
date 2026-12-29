# 会话交接接口

- 更新：2026-12-29 · 会话主题：**图标体系调研与 Q-235 立项（第一步方案 A，标准先行）；plinth 许可边界修正（GPL）** · 分支 `main`
- 下一轮首项：**Q-235 代码实施**——按修订后的 [icon-system](../docs/design/ui/icon-system.md) 修执行
  （三态色板 / 按钮族悬停图标变色 / 尺寸收敛 / 自绘收编），实现要点见下「Q-235 实现备忘」。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-235（进行中，2026-12-29 立项）**：图标体系统一·第一步（方案 A，cpui 官方图标修执行）。
  范围 = 三态色板全量对齐（静息 muted / 悬停 foreground+底 / 激活 accent）、按钮族悬停图标变色
  统一进 `ui/buttons.rs`、尺寸收敛（砍 11px）、6 处自绘收编白名单、入口契约对齐。**标准已修订**
  （icon-system.md §1/§2/§3.2/§5/§6）；代码实施待下一轮。
- **图标第二步（方案 B，§3.1 backlog 未立项）**：MingCute Icons 双变体「智能填充」——打包
  MingCute（Apache-2.0，2263 图标 × regular/filled，24 网格）+ 应用层 SVG→路径渲染（cpui
  `fill_path`/`stroke_path` 已确认可行）+ 图标入口变体参数；机制口径参考 plinth `IconStyle::Smart`
  （常态线性 + `with_emphasized` 激活态切 filled + 状态标识恒填充；**非悬停触发、是激活/选中态保持**）。
  触发：Q-235 验收后评估；替换面约 257 处引用。
- **plinth 许可边界（2026-12-29 修正）**：本机 `E:\Warehouse\Github\plinth`（原 F 盘旧路径已废）新版
  **GPL-3.0-or-later**（v0.0.8 后换证；本身是 Winc 衍生）——参考边界与 Winc 同级只读禁抄；已复制的
  2026-12-15 快照（syntax/math/mermaid）仍按 Apache-2.0 保留（`THIRD-PARTY-NOTICES.md` 已加注）；
  其打包的 **MingCute Icons v1.60 图标资产独立 Apache-2.0 可用**（保留声明），plinth 自创 22 图标不可取。
  AGENTS.md（索引表/红线 4/一轮工作）、aimio-app/AGENTS.md、`local/paths.md`、`THIRD-PARTY-NOTICES.md`
  均已同步；ADR-0001/0011/0012 与 pitfalls P-043 为历史记录未改。
- 上轮（Q-231~Q-234 四轮）已验收封存，细节见 roadmap §1.1 / CHANGELOG。

## Q-235 实现备忘（下一轮直接用）

- **漂移点清单**（盘点实证，2026-12-29）：
  - `ui/buttons.rs:253-306` `icon_button_in`：图标色恒 `theme.foreground`（违反标准静息 muted），
    悬停只有前景 6% 底（`:268`）——本 Q 改为 muted → hover foreground + 底色同时变化；
    图标色不外露参数，在按钮族内部用 `Painter::response().hovered()` 分支。
  - `ui/buttons.rs:152` `lock_button` 悬停底用 `theme.muted`，与其余按钮的 6% 前景不一致——统一。
  - `gallery/card/mod.rs:268`（图标 11px，全仓唯一值）与 `:286-295`（第二份三点公式）——归 13 小档、
    三点合一进 `buttons.rs::paint_more`。
  - 顶栏导航/文档/宫格按钮组全走 `toolbar_button`（`shell/nav_buttons.rs`、`shell/title_bar.rs`），
    修按钮族即修顶栏悬停反馈；窗口控制 `title_bar.rs:506-545`（14px、danger 变色）为唯一例外不动。
  - 已有正确实现可对照：侧栏树行（`workspace/sidebar/paint.rs:362-366`）、`nav_row`
    （`components.rs:268-272`）、菜单行（`menu_row.rs:76-87`）。
- **框架约束**：cpui 容器 `.hover()` 只能改 Style 背景边框、改不了图标色；图标变色必须
  `p.response().hovered()` 手绘分支（`components.rs:31-32` 注释），Q-235 后该分支只允许存在于
  `ui/buttons.rs` 与既有的行绘制处，调用点禁止散写。
- **范围边界**：官方组件内部图标（约 70 处 `Item::new().icon` / `ui.button().icon`，cpui 默认色/尺寸）
  第一步不动（与标准 §1「官方控件内部图标保持官方默认」一致）；只动 app 层自绘/封装路径
  （`icons::icon` 14 处 / `icons::paint` 12 处 / 直调 `p.icon` 4 处 / buttons.rs 全族）。
- 测试按 standards/07 §6-§7：按钮悬停变色行为补 Harness 断言（hover 前后像素/色差），视觉跑 `shot` 自查。

## 自验（2026-12-29，本轮纯文档 + 立项）

- **passed**：文档自查（icon-system.md 与 roadmap 增改后通读核对；plinth 许可四处现行文件同步核对）；
  `scripts/check-size` 与 `scripts/check-secrets`（见收尾记录）。
- **not run**：cargo 测试 / fmt / clippy（本轮零 Rust 代码改动）；`shot`（无视觉产物）。
- 证据分级按 standards/08：本轮无行为交付，Q-235 代码轮补全部门禁。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将全量 test 的 `TEMP`/`TMP` 指到仓库内
  `target-scratch` 一类目录（勿用仓库 `tmp/`，跑完清理再跑 check-secrets）；`aimio-workspace` 路径别名
  用例须在系统 temp 下单独跑。
- 本机完整性标签坑（2026-12-29 实证）：仓库根曾被注入 Low 完整性标签 + Everyone DENY，已修复；若再出现
  写 APPDATA/temp 被拒，先 `icacls <仓库>` 查是否复发，不要先怀疑代码。**不要**自动启动 Aimio GUI 或桌面 bat。
- 发布链路依赖代理 7897 可用；git/gh 直连 github.com 常 reset；访问 GitHub 原始内容 curl 走 `127.0.0.1:7897`。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下
  GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。
