# 会话交接接口

- 更新：2026-12-24 · 会话主题：**Q-197 基础层语法对齐收口（仅语法对齐、不改视觉）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- Q-196 图片渲染修复已验收（`20370b3` → `1096a9d`）：扁平无阴影 + resvg 完整 SVG + 缩略图性能；安装版已重建记录见 CHANGELOG。
- Q-195 目录栏已验收（`7c6b1d5` → `7d2e2c0`）。
- **Q-197 基础层语法对齐已收口（2026-12-24，仅语法对齐、不改视觉）**：
  - 口径：首要 = 对齐官方基础层语法（界面画法/容器/布局/主题/状态动效/键盘无障碍/IME）；组件官方替换非首要；官方会改视觉的保留自研并记录理由。
  - 已完成（详见 [Q-197](plans/q-197-cpui-syntax-compliance.md) 表格状态）：
    - A1 按钮/图标（More/侧栏开关/锁保留自绘按 §5）、A2 分段、A4 悬停/按下（面包屑文本变色保留 `hover_shown`）；
    - A6/B8 窗口按钮键盘/aria、标题栏 `.drag_window()` 内置右键系统菜单、拖宽官方响应 + `set_cursor`；
    - A12 折叠/提示（`ui.tooltip` 已用、折叠 `fold_vertical` 由 `animate_with` 驱动）；
    - A13 主题 token（裸字号/圆角收敛；lightbox 遮罩/前景色集中 `scrim()/overlay_fg()`；剩余 `Color::hex` 仅在造型阴影/品牌色/主题定义/搜索高亮常量；手写阴影保留理由已记录）；
    - 状态/动效：`Presence` 已删；侧栏/设置导航/目录折叠、quick_open 淡入、目录滚动跟随、正文/译文跳转全部官方 `animate_with`（0→1 归一化，像素值不直接喂）；`docs/architecture/{02,03}` 已同步；
    - 键盘/无障碍：主页行、窗口按钮、目录条目、文档/宫格面包屑、`icon_select`/`provider_select` 触发与选项、下拉画布触发器键盘打开、列表行、图片命中、lightbox 覆盖按钮、设置页 provider 身份块/选择卡片、编辑页 `blocks` 操作按钮；
    - B1 侧栏文件树样板、B3 目录面板、B5 lightbox、B10 编辑输入 IME、B11 阅读区命中层、B12 首页行；
    - 运行期专项：修 `gallery/data.rs` 宫格快照窗口下溢（`grid_window` 钳制 + 回归测试）；复核非测试 panic 源/字符串切片/下标/除零；补 lightbox 滚轮不穿透背后正文的回归测试。
  - 保留自研（官方会改视觉/行为，已在 Q-197 记录）：自研菜单、卡片纸张软阴影与目录 popover 阴影、quick_open 自绘行、编辑浮层非聚焦 canvas（保持编辑器焦点与选区）、自绘截断、快捷键文本、卡片弹簧（官方 spring 无冲量）、lightbox 遮罩/拖动平移、页面转场。
  - 待所有者确认（C，保留现状）：文件对话框（rfd vs 官方 `FileDialog`）、转场（快照+`ui.image` vs 淡入淡出）、面包屑（自研+官方语法 vs 官方 `ui.breadcrumb`）。
- 已修 bug（2026-12-24）：卡片「⋯」点击中心无反应（内层画布缺 `pointer_events_none`）；锁按钮两态图标大小不一（自绘锁体/锁梁）；锁按钮解锁态锁梁在右上 315° 提前收尾、缺口更大更明显（所有者验收通过，缺口大小定稿不能再大）。
- 安装版：锁按钮验收后已重建 `dist\aimio-md-0.1.0-setup.exe`（8,053,486 B，2026-12-24 02:08，0.1.0 未升）；**本轮语法对齐收口待所有者验收后重建**。

## 证据 / 门禁

- 本轮收尾：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`、Git Bash 版 `scripts/check-size` / `scripts/check-secrets` 全通过（check-size 仅既有 briefs/tmp 两提醒）。
- 已知并行偶发：`tests/layout.rs::translation_refills_translated_text` 偶发 5s 超时、`w5_table_lightbox` 偶发文档未落地；单跑均通过（已登记 roadmap 3.1 类似项）。

## 下一步

- 等所有者验收本轮语法对齐收口；验收后按流程重建安装版（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`，0.1.0 不升）。
- C 三项待所有者拍板；未拍板前保留现状。
- 后续按 roadmap §3 backlog 排期；遗留运行期可选项：卡片弹簧、页面转场时钟、lightbox 拖动/pinch（改官方会改行为）。

## 风险 / 待留意

- `resvg 0.49` 带第二套 `harfrust/skrifa` 与约 60 包闭包（安装包约 8.05MB），已登记依赖与许可。
- 遗留边界（ADR-0021）：SVG 按显示宽度/2× 光栅（lightbox 3× 可能略糊）、`@media` 按亮色、CSS `@font-face` 不加载（未知字体回退无衬线 UI 字体）。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；本仓 plinth 适配仅旧 Apache 快照。
- 图片不要再加 cpui 元素 `shadow`（圆角方角残影）或自绘实心阴影层（透明图透底）；缩略图路径不要在 UI 线程跑重 SVG 光栅，保持按显示宽度 + 共享缓存 + 预取预热。
- 注：本机 `bash` 是 WSL 占位，须用 `C:\Program Files\Git\bin\bash.exe` 跑脚本。
