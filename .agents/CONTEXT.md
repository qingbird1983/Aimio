# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-18（会话主题：**Q-155 首个可安装版本 + `.md` 文件关联 + 外部单文档侧栏语义修复**）

## 当前状态（对照 roadmap 看板）

- 治理级别：T2（标准）· 模板版本：v2.1。Phase-1~7 完成并验收；Phase-8 核心切片已所有者实机验收。
- 2026-12-17 全部关闭的任务：Q-152 / Q-153 / Q-151 / Q-150 / Q-149 / Q-148 / Q-147 / Q-146 /
  Q-145 / Q-142 / Q-154 均已所有者实机验收。
- **Q-154（已验收关行）**：图片按显示尺寸解码 + 本地后台解码 + 缓存预算收敛（16 MiB/16 条），
  lightbox 按需高清；实测内存 76→34 MB（宫格带图 66→23 MB）；证据 [research/19](docs/design/research/19-memory-image-audit-2026-12-17.md)。
- **Q-155（实现/构建完成，待所有者本机安装验收）**：
  - 安装包：`dist/aimio-md-0.1.0-setup.exe`（6.32 MB，Version 0.1.0，Inno Setup 6）。
    脚本 `installer/aimio-md.iss` + `ChineseSimplified.isl`：装到 `{autopf}\Aimio-MD`，
    开始菜单 + 可选桌面快捷方式，附 `LICENSE` / `THIRD-PARTY-NOTICES.md`；注册
    `Aimio-MD.md` ProgID、`.md\OpenWithProgids`、`Applications\aimio-md.exe`、
    `Aimio-MD\Capabilities` + `RegisteredApplications`，`ChangesAssociations=yes`，卸载清理；
    不静默抢默认（Windows 10/11 限制）。
  - 图标：来源 `briefs/aimio-logo-ink.svg` 的**上半图标图形**（已去掉下方 `Aimio` 英文
    词标并裁成方形画布），产物 `crates/aimio-app/assets/brand/aimio-md.{svg,png,ico}`；
    `aimio-md/build.rs` 把 `.ico` 塞进 exe 资源；cpui `Options::icon(png)` + `.app_id("Aimio-MD")`。
  - 行为修复：删除 `App::switch_to` 里无条件收起侧栏；外部入口新增
    `App::open_external_file`（仅 `boot::apply_startup` 的启动文件分支 / 单实例管道转交
    使用）：按配置收起侧栏、不写 `workspaces`（不加入资料库）、只记 `recent`；
    应用内侧栏/宫格/最近打开/文件对话框打开不再收起。
  - 单实例：`single_instance.rs` 加命名管道 `\\.\pipe\Aimio-MD-single-instance`（拒绝远程
    客户端）；主实例后台监听、`poll_incoming` 挂在 `boot::apply_startup` 每帧收割；第二实例
    带已存在路径时绝对化后发送并退出，无路径仍弹提示。
  - 文案：`settings-open-hides-sidebar-desc` 中英文改为“外部打开单个文档（双击/文件关联）自动收起侧栏”。
  - 证据：`cargo fmt`、`clippy --workspace --all-targets -D warnings`、`cargo test --workspace --locked`
    （首次 layout 1 条 flaky 重跑通过后复跑全绿）、Git Bash `check-size` / `check-secrets` 通过；
    release 构建 + ISCC 成功，抽取 exe 图标确认无英文、ProductVersion/FileVersion=0.1.0。
  - 文档：[方案](docs/design/plans/q-155-installer-and-external-open.md)（状态进行中待验收）·
    教训 [P-037](.agents/pitfalls/P-037-external-open-vs-switch-to.md)。
- 最近提交：本轮 Q-155 实现与文档（提交后工作区干净）；上一提交 `1da810c`（Q-154）。

## 下一步（新会话从这里开工）

1. **待所有者 Q-155 本机安装验收**：管理员运行 `dist/aimio-md-0.1.0-setup.exe` →
   - 开始菜单/桌面快捷方式图标（无英文）+ 启动；
   - 任意目录 `.md`：双击（未运行/已运行两种）与右键「打开方式 → Aimio-MD」；
     开了设置「打开文档时收起侧栏」时侧栏收起、资料库不多工作区、主页最近打开有记录；
   - 应用内侧栏/宫格/最近打开文档：侧栏不收起；
   - 卸载：关联注册表项清理。
   通过后 roadmap Q-155 改 ✅，方案状态改已验收，重写本卡并提交 docs。
2. **Phase-8 剩余**（待所有者安排）：布局/页面 UI 精修、50k 性能实测、阶段报告。
3. 悬挂项不变：图片覆盖精修另行开版；Phase-1 §10 卸载式清理阻塞到安装/发布阶段（现已首装，
   卸载清理可随 Q-155 验收一并核对）；Phase-8 只读模式/权限门禁顺延知识库阶段。
4. 审计 18 有意保留：`==` 未配对 O(N²)；API key 明文（DPAPI 产品决策）。

## 未决问题 / 已知边界

- 安装包需要 UAC；本轮未代装，由所有者本机真实安装。ISCC 路径见 `local/paths.md`。
- 不静默改系统默认 `.md` 程序：安装后经右键「打开方式」或「设置 → 默认应用」选 Aimio-MD。
- Windows 11 一级右键菜单不直接列应用（未做稀疏包/MSIX），沿用 OpenWithProgids / Applications /
  Capabilities。
- 外部打开单文档仍会把当前右栏表面切到 `LibraryContent`（为展示文档），但不写 `workspaces`；
  资料库/最近打开数据只看 `config.workspaces` 与 `config.recent`。
- Q-154 已知边界（方案 §3，roadmap §3.1）：远程图/data URL 后台解码、非本地/动图 lightbox
  高清补解码、GIF lightbox 不做高清，后期优化。
- 既有框架限制续：cpui `ui.image` 转场首帧不渲染、目录停靠需窗宽 ≥1660、滚轮滑行手感；
  阅读固定像素不随系统文本缩放。

## 偏差登记（按 standards/04 §5 自毁式流程）

- 豁免：govern verify 残留断言报 .zcode 目录；理由：ZCode 工具本地产物（gitignore 已拦）；
  解除条件：工具目录迁移或 govern 支持偏差登记；复查：2027-01-12。
- 不做：GPUI 特供 FPS HUD；Q-076 旧缓存布局迁移。

## 关键提醒（坑/规范变更/易错点）

- **Q-155**：
  - 启动/外部专属行为不要放通用 `switch_to`；外部单文件入口是 `boot::apply_startup` 文件分支
    与 `single_instance::poll_incoming` 调用的 `App::open_external_file`。
  - `poll_incoming` 由 `boot::apply_startup` 每帧调用；`start_incoming()` 只在 `boot::run`
    主实例 `acquire() -> First` 后调用。
  - `aimio-md.svg` 已是去英文裁剪版；`briefs/aimio-logo-ink.svg` 原件仍含下方 `Aimio` 英文，
    勿直接整张渲染。
  - 重建安装包：`cargo build --release -p aimio --locked`（LTO 约 3 分钟）→
    `ISCC.exe installer\aimio-md.iss`（本机路径见 `local/paths.md`）→ `dist/aimio-md-0.1.0-setup.exe`。
  - 安装脚本版本从 exe 版本资源读取；`.md` 关联注册表在 `installer/aimio-md.iss`。
- **Q-154 图片管线（改图必读）**：
  - `Raster.size` 是原图尺寸（排版/lightbox 适配用），`bitmap.size()` 是存储像素；内存统计用
    `ImageContent::bytes()`；`ImageCache` 键含 `max_px`。
  - 后台 worker 只回传 `DecodedImage`（Send，无 Rc）；单测渲染本地非 SVG 位图须循环
    `harness.frame()` + sleep；并发槽 `MAX_CONCURRENT_DECODES=2` 在 `cache.rs`；
    lightbox 高清只认本地路径；内存排查先算 `w*h*4`（P-036）。
- **历轮坑（仍有效）**：
  - cpui 隐式 ID（P-032）：`local_mut`/滚动/canvas 按隐式 ID 存；条件兄弟元素改后续 ID，
    占位容器/浮层始终声明；换文档 `set_scroll_offset(0)`。
  - `aimio-md` 树深上限 256（折叠为 `Other` 叶子，别给折叠叶子恢复递归）。
  - 宽容枚举统一 `aimio-config/src/lenient.rs`；选区翻译 payload 快照语义；`app.rs` 600 行贴线。
  - 宫格退避 `gallery_idle_rebuilds`；缩略前缀 64 KiB；ThumbStore `MAX_DOCS=128`/12 MiB/空闲 TTL。
  - 离屏截图：`cargo run -q -p aimio-app --example shot -- --page gallery --path ... --size WxH
    --out tmp/shots/x.png --wait-ms 300`；离屏快捷键需 `harness.ctx.set_keymap(aimio_app::default_keymap())`。
  - 配置 v7；改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n`。
  - 源文件 600 行上限；cpui 只在 `aimio-app`；禁 tokio；HTTP 唯一 ureq；原文仅保存写回。
  - 门禁：`cargo fmt --all`、`clippy --workspace --all-targets -- -D warnings`、
    `cargo test --workspace --locked`、Git Bash `bash scripts/check-size` / `check-secrets`。
  - 收尾三件套：重写 CONTEXT + 沉淀 pitfalls + check-size/check-secrets；提交在门禁全连后主动执行，
    推送/发布/改设置须所有者明确要求。
  - 本机启动脚本在桌面 `Start-Aimio-Dev.bat`：会 `cargo build -p aimio` 再启动；
    运行中的 `aimio-md.exe` 会锁住二进制，重启前须先关窗口与脚本窗口。
