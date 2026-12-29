# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-236 验收通过封存（含彩标二轮与胶囊误截修复）；安装版重建；Backlog 新增侧栏滚动容器化** · 分支 `main`
- 下一轮首项：**清点债务**（roadmap §3.1）——新登记「侧栏滚动容器化」（所有者点名：资料库列表与详情文件树超长后滚动应在主题容器内，不带动整个侧栏）；另有 17 个 200~299 函数清理等既有项。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-235、Q-236 均验收封存（2026-12-29）**：
  - Q-235 图标三态色板/悬停变色/尺寸收敛/自绘白名单（`ui/button_glyphs.rs`）+ 审计 41 四条收口（`93e5744`）。
  - Q-236 顶栏/侧栏九条微调 + 彩标二轮收敛 + **胶囊压线误截修复**（`d4e2f74` / `01b66cb` / `aa8ab3a`）；安装版已重建（0.1.2 未升）。
  - **MingCute 智能填充（图标方案 B）顺延**：所有者裁决后期实际需要时再评估（roadmap §3.1 ⏳）。
- **Backlog 新增（所有者点名，未立项）**：侧栏滚动容器化——资料库工作区列表与详情页文件树超长后,滚动应发生在当前主题容器内（头部/固定区不动）,而非整个侧栏内容滚动（roadmap §3.1）。
- 测试基线 **1405**（+pill_tests 胶囊宽度行为）。

## 关键实现事实（下一轮排查/续作用）

- **胶囊测量偏差（Q-236 三轮实证）**：`font_system().measure(Font::ui(size), text)` 比实际渲染窄 ~4px（55 字符 350.4 vs 渲染 ~354）——任何「按测量宽给文本盒」的压线场景都要留余量；详情首行胶囊已修（pill = chrome + text_w + 6，文本填剩余空间，`paint.rs` PILL_TEXT_SLACK）。新测试 `sidebar/pill_tests.rs`（长名宽 800 完整 / 窄 240 截断，宽态截图写 `tmp/shots/pill-wide.png`）。
- **Q-236 速查**：nav_icon_slot=18（字号13）；树行图标槽中心 x=31；nav_buttons left=15；彩标 badge=24 左缘=高亮+2=16、行缩进 2；滑动高亮测试采样 x=+42、icon_center 扫描窗从 14 起；集成测试顶栏分界 y<44、窗控采样 y=21/22/23；顶栏动作序列随布局分支变化换菜单 trigger 隐式 id（跨布局菜单自动关，测试需重开「更多」）。
- cpui 机制（源码实证）：passive 画布 `hovered()` 恒 false；`Canvas::decoration()` app 层不可用；被动画布悬停走指针几何判定（`button_glyphs::hover_button_ink`）；Harness 悬停用 `harness.hover(Role::Button, name)`、右键 `secondary_click(_at)`。
- 集成测试（tests/）不能访问 `crate::shell` 私有模块与 `harness.app.config`——按钮名断言用 `common::label(id)`（= `aimio_i18n::tr`）。
- `MenuAction::Rescan(PathBuf)` 现为单根刷新（`refresh_workspace`）；全局 `rescan` 仅剩快速打开按需入口与 poll_scan 补扫。

## 自验（2026-12-29，Q-236 全轮）

- **passed**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace` **1405 passed / 0 failed**；`scripts/check-size` / `scripts/check-secrets`；`shot` 自查（文档/源码/宫格/详情页胶囊，`tmp/shots/q236-*.png`、`pill-wide.png`）。
- **passed**：安装版重建（验收合格后按授权执行；0.1.2 未升号）——release 构建 + ISCC，产物 `dist\aimio-0.1.2-setup.exe`（大小见 CHANGELOG/构建输出）。
- **not run**：push。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将全量 test 的 `TEMP`/`TMP` 指到仓库内
  `target-scratch` 一类目录（勿用仓库 `tmp/`，跑完清理再跑 check-secrets）；`aimio-workspace` 路径别名
  用例须在系统 temp 下单独跑；layout `translation_table` 一例全量并行偶发竞争（单跑即过）。
- 本机完整性标签坑（2026-12-29 实证）：仓库根曾被注入 Low 完整性标签 + Everyone DENY，已修复；若再出现
  写 APPDATA/temp 被拒，先 `icacls <仓库>` 查是否复发，不要先怀疑代码。**不要**自动启动 Aimio GUI 或桌面 bat。
- 发布链路依赖代理 7897 可用；git/gh 直连 github.com 常 reset；访问 GitHub 原始内容 curl 走 `127.0.0.1:7897`。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下
  GitHub API 匿名限流）；cpui 快照补丁累计 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。
