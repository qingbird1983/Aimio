# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-237 侧栏滚动容器化 + 树区头部留白 8px 实现完成待验收；调研 42 PDF 评估定稿待裁决** · 分支 `main`
- 下一轮首项：**等所有者验收**——① Q-237 实机验收（超长列表/文件树滚动固定区不动 + 留白观感），验收合格后按授权重建安装版；② 调研 42 裁决（是否立项 PDF 内嵌查看，走 Phase 轨）。未点名新工作时可从 §3.1 取（17 函数清理批次 / cpui B1 样板待目测）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-237 实现完成待验收（2026-12-29，提交 `9078b21` + 文档 `311f86b`）**：
  - 滚动容器化：「资料库」分组头 / 详情页根行拆出固定区不再随列表滚动；行模型拆分纯逻辑
    `aimio-workspace::sidebar::split_sections`（`SidebarSections{fixed,scroll}`，**不改 build_rows 签名**——
    CLI 树输出共用）；单行渲染交互外移 `tree_row.rs::render_one` 固定区/滚动区共用；[方案](docs/design/plans/q-237-sidebar-scroll-container.md)。
  - 树区头部留白：`sidebar::render` 头部后 8px spacer（`SIDEBAR_TOP_GAP`），根视图资料库行与详情根行一并下移（所有者补充确认「详情页也一样」）。
  - layout-standards §3 滚动条复核：树行 pr=8 与滚动条 overlay 极限重叠 4px——**维持已验收 8px 例外**（§6 通则 6「例外不推翻」），旧 Q-108 备注收口。
- **调研 42 定稿待裁决（2026-12-29）**：PDF 渲染推荐 `Windows.Data.Pdf`（零分发/第一方 `windows` crate/渲染线程阻塞 join 与本仓后台管线同构；Winc 实测 110~150ms/页）；PDFium（DLL 分发体积翻倍）/MuPDF(AGPL)/poppler(GPL)/纯 Rust（无成熟渲染器）逐一排除；立项满足 Phase 轨判定（新依赖引入）；[调研 42](docs/design/research/42-pdf-viewing-evaluation.md) §7 列三个待裁决点。
- 测试基线 **1408**（+split_sections 单测、scroll_tests 2 条）。

## 关键实现事实（下一轮排查/续作用）

- **Q-237 选中块坐标系**：固定行 = 坐标第 0 行（恒 row_height），滚动行 i = 坐标 1+i；`prefix[0] = fixed_height`；`ROW_HEIGHTS_KEY` 只存滚动段行高；`heights.len() != scroll.len()` 时整段重置。固定区渲染传相交段 `filter(top < row_height && top+height > 0)`，滚动区 `top: block_top - prefix[index]`（render_row 内部自裁剪）。
- **改行模型时的两个坑**：① 新增/调整侧栏行只改 `aimio-workspace::sidebar` 的 build 函数；固定类行判定只认 `SectionLibrary | WorkspaceDetailRoot` 首行，别往中间插固定行。② `tree.rs` 是编排层（360 行）、`tree_row.rs` 是单行层（269 行）——check-size 600 上限，动 render_one 注意 tree_row 行数。
- pill 位置断言（详情首行胶囊）现在测的是固定区行；`Role::TreeItem` 两视图都挂（固定行先于滚动行声明，无障碍顺序不变）。
- cpui `ui.list(0)` 零行安全（虚拟列表循环零次，源码实证）；`harness.scroll_at((x,y), dx, dy)` 可直接驱动滚动（cpui-test）。
- 调研编号已到 **42**（41 是 Q-235 审计）——下一份调研从 43 起。
- 既有速查（Q-236 轮）仍有效：胶囊测量偏差留 6px 余量、nav_icon_slot=18、集成测试顶栏 y<44、`MenuAction::Rescan(PathBuf)` 单根刷新、集成测试不能访问 crate::shell 私有模块（按钮名断言用 `common::label(id)`）。

## 自验（2026-12-29，Q-237 全轮）

- **passed**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace` **1408 passed / 0 failed**（tree.rs 曾 605 行顶爆 check-size——外移 tree_row.rs 收口后复跑通过）；`scripts/check-size`（1 项提醒：活文档 161>150 软上限，账本不计；tmp 已清至 3 文件）；`scripts/check-secrets`；`shot` 自查（`tmp/shots/q237-library-roots.png` 根视图留白 + `pill-wide.png` 详情视图，两图目测通过）。
- **not run**：安装版重建（待所有者验收后按授权惯例重建）、push。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将全量 test 的 `TEMP`/`TMP` 指到仓库内
  `target-scratch` 一类目录（勿用仓库 `tmp/`，跑完清理再跑 check-secrets）；`aimio-workspace` 路径别名
  用例须在系统 temp 下单独跑；layout `translation_table` 一例全量并行偶发竞争（单跑即过）。
- 本机完整性标签坑（2026-12-29 实证）：仓库根曾被注入 Low 完整性标签 + Everyone DENY，已修复；若再出现
  写 APPDATA/temp 被拒，先 `icacls <仓库>` 查是否复发，不要先怀疑代码。**不要**自动启动 Aimio GUI 或桌面 bat。
- 发布链路依赖代理 7897 可用；git/gh 直连 github.com 常 reset；访问 GitHub 原始内容 curl 走 `127.0.0.1:7897`。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下
  GitHub API 匿名限流）/ **P-075（commit message 语言自检，本轮新增）**；cpui 快照补丁累计 13 文件/两组，
  升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
