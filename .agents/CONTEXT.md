# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-235 代码实施（按钮族三态色板 / 悬停变色 / 尺寸收敛 / 自绘收编）+ 审计 41 四条收口** · 分支 `main`
- 下一轮首项：**Q-235 所有者目测验收**（standards/10 交付循环）——重点看顶栏/行尾图标按钮静息浅灰、悬停图标+底色同变、锁按钮底色统一、宫格卡片悬停钮三点与 + 号 13 档墨色三态；深浅两主题。验收通过后按惯例重建安装版（0.1.2 不升号），并评估图标第二步（方案 B，MingCute 智能填充，backlog §3.1）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-235（实现完成，待验收）**：标准（icon-system §1/§2/§3.2/§5/§6，上轮修订）+ 代码（本轮）均已落地：
  - 按钮族（`icon_button`/`toolbar_button`/`lock_button`/`sidebar_toggle_button`/`refresh_button`）
    静息 `muted_foreground`、悬停图标变前景且与 6%/10% 前景底同帧；禁用恒静息半透明。
  - 墨色公式与自绘字形外移 **`ui/button_glyphs.rs`**（新文件；`button_ink` / `hover_button_ink` /
    `paint_more` / `paint_lock` / `paint_sidebar_toggle` / `paint_refresh`），buttons.rs 只留按钮构造
    （458 行）；icon-system §2/§3.2 已同步实现路径。
  - gallery 卡片悬停钮：11px → 13 小档；三点公式合一 `paint_more`；墨色走 `hover_button_ink`
    （图标画布 passive 自身悬停恒假，指针几何判定：画布 rect 外推按钮盒，与容器 hover 同帧）。
  - 审计 41 全部 4 条顺带收口（2 Should + 2 Nice）：`full_scan_done` 移到 `poll_scan` 全量落地分支、
    页面历史封顶 256、侧栏选中行 path 直比（不再每行构造 PaintRow）、工作区色表 `ui.local` 缓存。
- **图标第二步（方案 B，§3.1 backlog 未立项）**：MingCute Icons 双变体「智能填充」——触发条件
  Q-235 验收后评估；替换面约 257 处引用。
- 上轮（Q-231~Q-234、v0.1.2 发布、plinth 许可修正）均已验收封存，见 roadmap §1.1 / CHANGELOG。

## 关键实现事实（下一轮排查/续作用）

- **cpui 机制（本轮源码实证）**：`pointer_events_none` 画布不进 hit-test `hits`（context.rs 只收非
  passive），其 `p.response().hovered()` 恒 false；`Canvas::decoration()` 是 `pub(super)` app 层不可用
  （官方 spinner/slider 内部用）——被动画布要悬停只能指针几何判定（`Response::rect()` +
  `Rect::contains(x,y)`，与容器 `.hover()` 同用上帧几何，同帧同变、无需 track_pointer）。
- 官方自绘悬停模式依据：cpui 打包文档 widgets.md 自定义绘制示例（评分组件）`p.response().hovered()`。
- Harness 悬停测试：`harness.hover(Role::Button, name)` / `move_to((x,y))` 可用；墨色断言取快照
  「非背景像素最暗 RGB」（抗锯齿边缘更浅，最暗即笔画纯色）。
- 测试基线 **1404**（+3：按钮悬停变色 / full_scan_done 落地置位 / 历史上限截断）；既有 layout
  `translation_table_uses_the_reading_column` 单跑即过、全量并行偶发竞争（历史已知模式）。

## 自验（2026-12-29，Q-235 代码轮）

- **passed**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；
  全量 `cargo test --workspace` 1404 passed / 0 failed；`scripts/check-size`（buttons.rs 458 +
  button_glyphs.rs 196，拆分后达标）；`scripts/check-secrets`；`shot` 视觉自查（文档页顶栏静息/
  悬停、设置页、宫格卡片钮、深色主题；拆分前后顶栏区域逐字节一致）。
- **not run**：安装版重建（待所有者验收后按惯例重建）、push。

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
