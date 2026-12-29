# 会话交接接口

- 更新：2026-12-29 · 会话主题：**Q-237 验收通过封存（滚动容器化 + 树区留白 8px；安装版已重建）；调研 42 PDF 评估定稿、立项顺延** · 分支 `main`
- 下一轮首项：**清点债务**（roadmap §3.1）——当前无进行中任务；可选项：17 个 200~299 函数清理批次（§3.1「一个函数一提」）、cpui 官方语法对齐 B1 侧栏文件树样板（§3.1 待所有者目测）、或等所有者指派。**PDF 内嵌查看立项按所有者安排启动**（调研 42 已备好，Phase 轨）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-237 验收封存（2026-12-29）**：「资料库」分组头 / 详情页根行拆固定区不随列表滚动（`aimio-workspace::sidebar::split_sections` 纯逻辑 + `tree_row.rs::render_one` 单行层共用）；树区头部留白 8px（`SIDEBAR_TOP_GAP`，根视图与详情页一并下移）；layout-standards §3 维持已验收 8px 内边距例外（旧 Q-108 备注收口）；安装版已重建（0.1.2 未升）。[方案](docs/design/plans/q-237-sidebar-scroll-container.md)。
- **调研 42 定稿（2026-12-29，所有者已阅裁决「先记录着，向后缓一缓」）**：PDF 渲染推荐 `Windows.Data.Pdf`（零分发、第一方 `windows` crate、渲染线程阻塞 join 与本仓后台管线同构、Winc 实测 110~150ms/页）；PDFium/MuPDF/poppler/纯 Rust 逐一排除；立项满足 Phase 轨判定。[调研 42](docs/design/research/42-pdf-viewing-evaluation.md)。
- 测试基线 **1408**（+split_sections 单测、scroll_tests 2 条）。

## 关键实现事实（下一轮排查/续作用）

- **Q-237 选中块坐标系**：固定行 = 坐标第 0 行（恒 row_height），滚动行 i = 坐标 1+i；`prefix[0] = fixed_height`；`ROW_HEIGHTS_KEY` 只存滚动段行高；固定区渲染传相交段（render_row 内部自裁剪），滚动区 `top: block_top - prefix[index]`。
- **改行模型注意**：① 侧栏行只改 `aimio-workspace::sidebar` 的 build 函数；固定类行判定只认首行 `SectionLibrary | WorkspaceDetailRoot`。② `tree.rs`（编排层 ~360 行）/ `tree_row.rs`（单行层 ~270 行）分离——check-size 600 上限。
- **ISCC 调用坑（2026-12-29 实证）**：Git Bash 里 `ISCC.exe installer\aimio.iss`（反斜杠相对路径）报「系统找不到指定的文件」exit 2 但 iss 引用文件都在；改**绝对正斜杠路径** `ISCC.exe "E:/…/installer/aimio.iss"` 即成功——下次直接用绝对路径。
- 调研编号已到 **42**（41 是 Q-235 审计）——下一份调研从 43 起。
- 既有速查仍有效：胶囊测量偏差留 6px 余量（Q-236）、nav_icon_slot=18、集成测试顶栏 y<44、`MenuAction::Rescan(PathBuf)` 单根刷新、集成测试不能访问 crate::shell 私有模块（用 `common::label(id)`）、cpui `ui.list(0)` 零行安全、`harness.scroll_at` 可驱动滚动。

## 自验（2026-12-29，Q-237 封存轮）

- **passed**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace` **1408 passed / 0 failed**；`scripts/check-size`（1 项提醒：活文档 161>150 软上限；tmp 已清）；`scripts/check-secrets`；`shot` 自查（`tmp/shots/q237-library-roots.png` + `pill-wide.png`）；安装版重建 release 构建 → ISCC（4.9s）→ `dist\aimio-0.1.2-setup.exe` 8,533,779 B（0.1.2 未升）。
- **not run**：push。

## 风险 / 待留意

- 测试环境：跑 `cargo test` 若遇 temp `PermissionDenied`，将全量 test 的 `TEMP`/`TMP` 指到仓库内
  `target-scratch` 一类目录（勿用仓库 `tmp/`，跑完清理再跑 check-secrets）；`aimio-workspace` 路径别名
  用例须在系统 temp 下单独跑；layout `translation_table` 一例全量并行偶发竞争（单跑即过）。
- 本机完整性标签坑（2026-12-29 实证）：仓库根曾被注入 Low 完整性标签 + Everyone DENY，已修复；若再出现
  写 APPDATA/temp 被拒，先 `icacls <仓库>` 查是否复发，不要先怀疑代码。**不要**自动启动 Aimio GUI 或桌面 bat。
- 发布链路依赖代理 7897 可用；git/gh 直连 github.com 常 reset；访问 GitHub 原始内容 curl 走 `127.0.0.1:7897`。
- 既有教训：P-072 / P-073（Windows 8.3 短名）/ P-010/P-049（剪贴板）/ P-070（唯一活文档）/ P-074（代理下
  GitHub API 匿名限流）/ P-075（commit message 语言自检）；cpui 快照补丁累计 13 文件/两组，升级按
  `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。
- typeset `z()` 是装饰常量唯一基准；`ImageThumbs` 预算常量在 `gallery/thumb/image.rs`；EXIF 5/7 不支持留档。
- 安装版构建后清理仓库 `target/` 构建缓存（下次构建重新编译；roadmap §3.5）。
