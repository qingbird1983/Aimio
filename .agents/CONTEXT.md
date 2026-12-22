# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Q-185 审计 28 修复所有者验收通过 + 重建安装版** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- **Q-185 已验收关闭**：roadmap §1.1 已移入「已完成 / 已验收」表，backlog §3.1「修复审计 28」行
  已移出；CHANGELOG Q-185 条目标题改为「所有者验收通过」并补验收/安装版句。
- 安装版已按授权重建（0.1.0 未升）：`cargo build --release -p aimio --locked` →
  `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（大小见 CHANGELOG）。
- 上一轮修复要点不再复述：明细见 CHANGELOG「审计 28 修复批次」条目与
  [research/28 实施注记](../docs/design/research/28-ponytail-audit-2026-12-22.md)。

## 下一步（按优先级，注明阻塞项）

1. 无阻塞项。backlog 候选见 roadmap §3：Phase-8 剩余（布局精修/键盘无障碍/展开动画/50k 实测/
   阶段报告，待所有者安排）、表格/瀑布流视图、roundtrip 长尾、`thumbnail_image_area…` 偶发失败、
   代码卫生剩余批次（`scene/build.rs` ~500、`blocks_table.rs` ~460 等长函数按「一个函数一提」
   分批 + 宫格快照滚动偏移同批评估）。
2. 图片类编辑另开版：等所有者单独要求再立项。
3. 收尾门禁顺序执行：fmt → clippy → 全量测试 → check-size → check-secrets → selfcheck。
4. 开工先清点债务（backlog + 上轮移交），按双轨判定在看板建 Q 行或认领 Phase 工作单元。

## 已确认口径（红线，不重议）

- **ADR-0016**：UI 层零纯逻辑；纯逻辑归各后端 crate 公开入口，`aimio-app` 只留 UI/适配/编排。
- **ADR-0017**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`。
- **Phase-16 口径**：列表与宫格共用数据/点击/菜单/转场；排序与作用域同时生效；「最近访问」=
  应用内打开记录；每文件夹覆盖完整排序规则；视图模式全局记忆。
- **审计 28 补充口径**：recent/folder_accessed 变更必须失效宫格/行缓存（键不含 recent）；
  导航配置写盘一律走防抖（`gallery_access_dirty_at`，退出路径 save_config 兜底）；列表快照与
  实时行共用 `list::row_content`；子菜单父行键盘激活与普通项同口径；Esc 先收子菜单。
- 编辑事务只能产出 Markdown 可表达结构（P-053）；模式切换滚动按内容锚点（P-054）；
  P-058 回焦滚动纪律照旧。
- 不改 `third_party/cpui`、不加新依赖、不升版本号、不推送；Winc(GPL) 只读不抄；文档中文、代码与
  commit message 英文。密钥与个人路径不入仓库（唯一例外 `local/`）。
- 看板强制限制：严禁路线图总览记流水账（roadmap 顶部规则第 6 条）。

## 关键证据 / 注意

- 本轮纯验收收尾：文档移行（roadmap / CHANGELOG）+ 安装版重建，未改代码；门禁沿用上轮全绿记录
  （fmt / clippy `-D warnings` / 全量测试 975 通过 / check-size / check-secrets）。
- 上一轮已确认口径全部保留：代码卫生剩余批次（长函数拆分 + 宫格快照滚动偏移需 `render_grid`
  支持负偏移原语，同批评估）登记在 backlog §3.1，未新增债务。
- 单文件 600 上限现状：gallery/mod.rs 444、app.rs 448、sequence.rs 316+parts 327、
  breadcrumb.rs ~180；全仓 check-size 绿。
