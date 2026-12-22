# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Phase-14 后端域下沉 P1 `aimio-workspace` 实现与自测完成，待所有者验收** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送。
- **Phase-14 已实现、AI 自测门禁全过，待所有者验收（A8）**：
  - 新零 UI crate `crates/aimio-workspace`（扫描/路径/侧栏行模型/面包屑/过滤/文档会话规则/文件动作/
    保存写盘与另存规划/链接解析/大纲提取），`lib.rs` 为唯一公开入口；
  - app 对应实现删除或收薄为适配，`trash` 依赖移入 workspace；用户可见行为不变；
  - 结构守卫新增 `workspace_domain_logic_lives_in_aimio_workspace`；文档同步与
    `docs/design/specs/phase-14/report.md` 已出；
  - 按默认**未重建安装版**；验收后如所有者要求再按惯例构建。
- Phase-13 已验收并归档；现有安装版 `dist/aimio-md-0.1.0-setup.exe` 对应 `c50a10e`（0.1.0 未升）。
- 图片类编辑暂全部跳过（所有者口径），另开版按单独要求实现。

## 上一轮完成了什么（3~5 条）

1. 新建 `aimio-workspace` crate 与依赖守卫（零 cpui/零 aimio-app），迁零 UI 骨架
   （扫描/路径/侧栏行模型/面包屑/文件辅助/文档载入）。
2. 混合文件拆缝下沉：filter/links/outline/document/save/files 六子域（含 `WorkspaceFilter`、
   `LinkTarget`、`plan_save_as`、`FileError` 等公开入口）。
3. `aimio-app/tests/structure_guard.rs` 扩展为 6 条；`trash` 从 app 移入 workspace。
4. 文档同步：crate README、架构 02、根 AGENTS 地图、standards/01 §2、03 清单、roadmap、CHANGELOG。
5. 门禁与自检全绿；提交拆分：规划 `ccc5ce5`、M1 `9d1d8b8`、filter `d825844`、links `c1d12d9`、
   outline `765d7fc`、document `214b995`、save `29a11a3`、files `52ca03d`、M3 收尾见 git log 最新。

## 下一步（按优先级，注明阻塞项）

1. **所有者验收 Phase-14**（真实使用路径走查：打开工作区、侧栏展开/过滤、文档切换/保存、文件新建/
   重命名/移动/删除、链接与大纲跳转应与迁移前一致）；验收通过后 roadmap 进行中行改 ✅ 并决定是否重建安装版。
2. **其余候选另排期**：
   - ADR-0016 后续批次：P2 `aimio-editor`、P3 扩展 translate/config/update、P4 `aimio-gallery`/`aimio-platform`
     （roadmap §3.1）；
   - Phase-8 剩余（W4：布局精修/键盘无障碍/展开动画/50k 实测/阶段报告）；
   - roundtrip 长尾 / 1MB 编辑性能 / i18n CI 消费检查等 backlog 单独立项。
3. **图片类编辑另开版**：等所有者给出单独实现要求再立项；不要按旧 Q-178 草案直接开工。
4. 其余 backlog 见 roadmap §3；fuzz 探测器 `cargo test -p aimio-richtext --test fuzz -- --ignored`；
   research 下一份从 `28` 起。
5. 若后续改动需重建安装版：`cargo build --release -p aimio --locked` → ISCC →
   `dist\aimio-md-0.1.0-setup.exe`（ISCC 路径见 `local/paths.md`）；默认不升版本号。

## 已确认口径（红线，不重议）

- **ADR-0016**：UI 层零纯逻辑；`aimio-app` 只留 UI/适配/瞬态状态/编排；工作区/文件/文档域逻辑归
  `aimio-workspace` 公开入口。
- **ADR-0017**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一。
- **编辑事务只能产出 Markdown 可表达的结构**（P-053）；加算子同步扩 fuzz。
- **模式切换滚动按内容锚点**（P-054）；IME 预编辑进基座排版（P-054）。
- **对象锚点/命中口径**：行内对象锚点由 L1 `InlineSource::Anchor` 传到 `Item` 再进 `Scene.hits`；
  编辑页交互只消费 `Scene.hits`/核心 query 与模型事务，不自算几何。
- **三套入口统一命令层**：工具栏/右键/斜杠只经 `richtext/command.rs` 与模型事务。
- **图片类编辑**暂全部跳过、另开版按所有者单独要求实现；不改 `third_party/cpui`、不加新依赖、
  不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- **看板强制限制**：严禁路线图总览记流水账（roadmap 顶部规则第 6 条 + standards/06 §4）。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`、
  `bash scripts/check-secrets`（Git Bash：`C:\Program Files\Git\bin\bash.exe`）；
  `$env:CARGO_NET_OFFLINE='true'; cargo xtask selfcheck --perf --shots`。
- 测试基线：全量 75 个测试二进制全绿（0 失败）；`aimio-workspace` lib 39 + `dependency_guard` 2；
  app lib 331；app `structure_guard` 6。
- 性能（selfcheck --perf）：`wysiwyg_200k` open 144.3ms / steady p95 2.03 / scroll 5.38 / type 8.45ms；
  `wysiwyg_code` type p95 12.69ms；1MB heavy open 2.31s / scroll p95 26.97ms；gallery p95 1.3ms；
  9 页离屏图全 PASS。
- 单文件 600 上限：workspace 最大 `files.rs` 486；app 结构守卫 577 行（未超）。
- 依赖：workspace → `aimio-config` / `aimio-markdown`（parse 公开入口）/ `aimio-translate`（缓存 API）/
  `trash`；经 translate 传递依赖 `aimio-update`/`ureq`（workspace 不使用网络）。
- 真实回收站删除未在自动化测试执行（`delete_with` 注入测试）；A8 走查覆盖真实删除。
- 既有提醒：`briefs/` 由所有者管；`tmp/` 150 个本地产物待按需清理。
- `w5_table_lightbox` 曾与并行自检冲突偶发失败，收尾门禁顺序执行。
