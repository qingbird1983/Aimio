# 会话交接接口

- 更新：2026-12-24 · 会话主题：**全仓健康审计 33（ponytail-audit）已落盘——Must 3 / Should 5 / Nice 2，待建 Q 行修复** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- Q-197 已验收封存（见上一轮交接与 roadmap §1），C 三项确认保留现状；本会话未改任何产品代码。
- **审计 33 已落盘（2026-12-24，`004b9b3` 基线，只读审查）**：
  [调研 33](docs/design/research/33-ponytail-audit-2026-12-24.md)。范围 = 上轮基线 `50e12b0` 后
  66 提交（Q-194 焦点 / Q-195 目录栏 / Q-196 图片 / Q-197 语法对齐 / aimio-cli 新 crate / config 拆分）
  + 代码卫生 backlog 全仓重扫。
  - **Must 3**：① `remove_workspace` 字符串前缀误删兄弟工作区（如 `D:\data` 与 `D:\database`）的
    排序覆盖/访问记录——**Q-185 修复审计 28·3 时引入的回归**；② 注入式远程图片缓存无预算无释放，
    会话内存无界且「变宽升级」链路死路；③ 上一代图片缓存复用判定用逻辑宽度而非位图宽度，
    拉宽后本地/SVG 图永久糊。
  - Should 5：失败图 `image_error` 不走缓存反复解码；GIF 帧矩形无画布钳制越行写；
    根视图 Exit 锚点排序 lookup 与渲染不一致（「最近访问」下错位）；正文跳转 target 无上界钳制
    尾段硬着陆；长函数批次（非测试 200+ 行 28 个、4 文件贴 600 顶）。
  - Nice 2 + 未编号 5 项（含 roadmap §3.1 已登记的远程图 UI 线程解码，不重复编号）。
  - **backlog §3.1 已勘误**：`layout_table` 实为 265 行（原 ~460 记录作废）；宫格快照滚动偏移
    已随 Q-197 修复销项；代码卫生行已更新为调研 33 实数。
- 上轮遗留复核结论：审计 28 发现 5（快照滚动）列表/宫格均完整修复；发现 10 孤儿副本已删、
  全仓零重复文件；发现 13 部分函数已缩。

## 证据 / 门禁

- 本轮实跑全绿：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked
  --offline -- -D warnings`、`cargo test --workspace --locked --offline`（992 通过 0 失败）、
  Git Bash 版 `scripts/check-size`（既有 briefs/tmp 两提醒）、`scripts/check-secrets`（332 文件）。
- 发现均为代码推导，Must/关键 Should 经独立第二读者逐行交叉核实；未运行复现、未实机 UI。

## 下一步

- **按调研 33 建修复 Q 行认领**：优先 Must 1（组件级前缀 + 失败即红测试，小改）→ Must 2/3
  （同在 `aimio-markdown/src/media/image/cache.rs`，可一个 Q 批收 + 回归测试）；Should 4~7 随批，
  发现 8 长函数按既定「一个函数一提」节奏（与 backlog §3.1 同批）。
- 修复完成后按惯例重建安装版（所有者验收后）。

## 风险 / 待留意

- Must 1 是 Q-185 引入的回归：修复时务必补「移除 `D:\data` 不影响 `D:\database`」测试，
  防再次回归。
- Must 2/3 的复用判定修正后，拉宽窗口会触发更多重解码——与发现 4（错误负缓存）同批做可摊平成本。
- 图片不要在 UI 线程加重 SVG 光栅、缩略图保持共享缓存 + 预取预热（Q-196 既有口径不变）。
- 本机 plinth 当前仓库 GPL-3.0-or-later，只读思路禁止复制；`bash` 用 Git Bash 路径。
- 注：check-size 的 briefs（82>30）/tmp（224>20）为既有限制提醒，待沉淀清理，不入审计发现。
