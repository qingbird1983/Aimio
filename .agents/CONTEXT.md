# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-235 验收通过（MingCute 第二步顺延）；Q-236 顶栏/侧栏九条微调实现完成** · 分支 `main`
- 下一轮首项：**Q-236 所有者目测验收**——九条逐项核对（开关 16×16 / 锁放大 / 无锁后分隔线 / 详情页无 + / 源码页无锁与翻译 / 顶栏 44 / 彩标放大 / 按钮组右移 / 右键归一+刷新单根）；验收通过后**重建安装版**（0.1.2 不升号）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-235 已验收封存（2026-12-29）**：所有者认可调浅后观感；**MingCute 智能填充（方案 B）顺延**——所有者裁决后期实际需要时再评估（roadmap §3.1 ⏳）。
- **Q-236 实现完成待验收（九条，提交见 git log）**：
  - 视觉：开关字形 16×16（`button_glyphs::paint_sidebar_toggle`）、锁放大到工具条档（`lock_button` icon_size=nav_icon_slot）、锁后分隔线取消、详情页顶栏无 +（`gallery_actions` 判 `workspace_detail`）、源码页隐藏锁+翻译组（`title_bar::bar` 源码分支只留更多）、顶栏 `BAR_HEIGHT` 48→**44**（窗控盒随 44×44）、详情首行彩标放大到行高−4（`paint.rs` badge_size/slot_w，胶囊公式同步）、左上按钮组右移对齐树行图标槽中心（`nav_buttons.rs` left=NAV_ICON_LEFT+槽/2−16，设置页同函数）。
  - 行为：详情首行右键菜单隐藏（tree.rs target 排除 WorkspaceDetailRoot）；三点菜单归一六项（刷新/新建文件/新建文件夹/复制路径/资源管理器/移除工作区〔danger〕）；**修复工作区刷新原为全局重扫**——`MenuAction::Rescan(PathBuf)` 改走 `refresh_workspace(root)` 单根（列表页右键刷新同样受益）；全局 `rescan` 仅剩快速打开按需入口。
  - 标准：layout-standards 顶栏 44；icon-system 窗控 44×44、开关 16×16（顺带修正「框 18 格」既有失真）。
- 测试基线 **1404**（Q-236 断言更新：源码页无锁/翻译、三点六项、详情无 +、右键无菜单、顶栏 44 分界、彩标中心偏移、开关方形；净数不变）。

## 关键实现事实（下一轮排查/续作用）

- **胶囊测量偏差（Q-236 三轮实证）**：`font_system().measure(Font::ui(size), text)` 比实际渲染窄 ~4px（55 字符 350.4 vs 渲染 ~354）——任何「按测量宽给文本盒」的压线场景都要留余量；详情首行胶囊已修（pill = chrome + text_w + 6，文本填剩余空间，`paint.rs` PILL_TEXT_SLACK）。新测试 `sidebar/pill_tests.rs`（长名宽 800 完整 / 窄 240 截断，宽态截图写 `tmp/shots/pill-wide.png`）。

- **测试顶栏分界**：集成测试（layout.rs / title_bar_actions.rs / gallery_list_view.rs / workspace_switcher.rs）以 `y < 44` 分界顶栏；窗控像素采样 y=21/22/23 三行容差（44 高中心 22）。
- `nav_icon_slot` = 字号+5 = **18**（字号 13）；树行图标槽中心 x = NAV_ICON_LEFT(22)+9 = **31**；nav_buttons left = 15（盒 32 中心 31 对齐）。详情彩标 badge=24（高亮28−4）左缘=高亮+2=16、行缩进 2、槽中心 28；滑动高亮测试采样 x=+42（避开彩标 16..40）、icon_center 扫描窗从 14 起。
- 菜单 trigger 隐式 id：顶栏动作序列随布局分支变化（源码分支无锁/翻译），跨布局切换菜单自动关闭（more_menu 测试里重新点「更多」再断言）。
- cpui 机制（上轮实证仍有效）：passive 画布 `hovered()` 恒 false；`Canvas::decoration()` app 层不可用；被动画布悬停走指针几何判定（`button_glyphs::hover_button_ink`）。
- 集成测试（tests/）不能访问 `crate::shell` 私有模块与 `harness.app.config`——按钮名断言用 `common::label(id)`（= `aimio_i18n::tr`）文本匹配。

## 自验（2026-12-29，Q-236 轮）

- **passed**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace` **1404 passed / 0 failed**；`scripts/check-size` / `scripts/check-secrets`；`shot` 自查（文档页顶栏 44/锁放大/无分隔/按钮组右移/开关方形；源码页锁与翻译隐藏；宫格非详情 + 保留；`tmp/shots/q236-*.png` 三张留查）。
- **not run**：安装版重建（待 Q-236 验收后重建）、push。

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
